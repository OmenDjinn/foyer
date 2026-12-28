//! avatar-render: proof of the avatar's drawing half. No window, no Slint.
//!   info  <model>                         what is in a file
//!   batch <list>                          one picture per line of key=value pairs (see `Job`)
//!   anim  key=value ...  fps=30 sec=4     numbered PNG frames (out=dir), with cross-fades (play=idle:3,wave,idle:2)
//!   bench key=value ...                   costs; mode=gpu|cpuskin|soft, pace=0|30|60, read=0|1, sec=5
mod gpu;
mod import;
mod look;
mod pose;
mod soft;
use glam::{Mat4, Vec2, Vec3};
use gpu::*;
use import::*;
use look::*;
use pose::*;
use std::collections::HashMap;
use std::time::{Duration, Instant};

type Args = HashMap<String, String>;
fn parse(s: impl Iterator<Item = String>) -> Args {
    s.filter_map(|x| x.split_once('=').map(|(a, b)| (a.to_string(), b.to_string()))).collect()
}
fn num(a: &Args, k: &str, d: f32) -> f32 {
    a.get(k).map(|v| v.parse().unwrap_or_else(|_| panic!("{k}={v}"))).unwrap_or(d)
}
fn hex(s: &str) -> [f32; 3] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).expect("colour");
    [16, 8, 0].map(|b| dec(((v >> b) & 255) as f32 / 255.0))
}

struct Figure {
    m: Model,
    rig: Rig,
    a: Pose,
    b: Pose,
    rest: Pose,
    height: f32,
    foreign: Vec<Clip>,
}

impl Figure {
    fn open(path: &str, clips: Option<&String>) -> Result<Figure, String> {
        let m = load(path)?;
        let mut rig = Rig::new(&m);
        let rest = Pose::rest(&m);
        rig.palette(&m, &rest, Mat4::IDENTITY, 1.0);
        let foreign = match clips {
            Some(p) => retarget(&load(p)?, &m),
            None => vec![],
        };
        let mut f = Figure { rig, a: rest.clone(), b: rest.clone(), rest, height: 1.7, foreign, m };
        // the height in the first frame of the first clip, or at rest
        if f.foreign.is_empty() && !f.m.clips.is_empty() {
            sample(&f.m.clips[0], 0.0, &mut f.a);
        }
        let a = f.a.clone();
        f.rig.palette(&f.m, &a, Mat4::IDENTITY, 1.0);
        let mut sk = vec![];
        skin_cpu(&f.m, &f.rig.pal, &vec![None; f.m.prims.len()], &mut sk);
        f.height = sk.iter().flatten().map(|v| v.0.y).fold(0.1, f32::max);
        if let Some(h) = f.m.sets.get("height").and_then(|v| v.as_f64()) {
            f.height = h as f32;
        }
        Ok(f)
    }
    fn clip(&self, name: &str) -> Option<&Clip> {
        self.foreign.iter().chain(&self.m.clips).find(|c| c.name == name)
    }
    /// clip=idle@1.2  mix=wave@0.8*0.5
    fn pose(&mut self, a: &Args) {
        let get = |s: &str| {
            let (n, r) = s.split_once('@').unwrap_or((s, "0"));
            let (t, k) = r.split_once('*').unwrap_or((r, "1"));
            (n.to_string(), t.parse::<f32>().unwrap(), k.parse::<f32>().unwrap())
        };
        self.a.copy_from(&self.rest);
        if let Some(c) = a.get("clip") {
            let (n, t, _) = get(c);
            match self.foreign.iter().chain(&self.m.clips).find(|c| c.name == n) {
                Some(c) => sample(c, if t > c.len { t % c.len } else { t }, &mut self.a),
                None => eprintln!("no clip {n}"),
            }
        }
        if let Some(c) = a.get("mix") {
            let (n, t, k) = get(c);
            self.b.copy_from(&self.rest);
            if let Some(c) = self.foreign.iter().chain(&self.m.clips).find(|c| c.name == n) {
                sample(c, t % c.len.max(1e-3), &mut self.b);
            }
            self.a.blend(&self.b, k);
        }
        let look = a.get("look").map(|v| { let (x, y) = v.split_once(',').unwrap(); (x.parse().unwrap(), y.parse().unwrap()) }).unwrap_or((0.0, 0.0));
        let mut p = std::mem::replace(&mut self.a, self.b.clone());
        self.rig.layers(&mut p, Layers { breath: num(a, "breath", 0.0), look }, num(a, "t", 0.0));
        // shape=face-shape:square,nose:broad  -> bones that only carry the shape of the face, scaled and moved (rows of LCO_avatar with `bones`)
        for (row, id) in a.get("shape").into_iter().flat_map(|s| s.split(',')).filter_map(|s| s.split_once(':')) {
            for c in self.m.sets["rows"][row]["choices"].as_array().into_iter().flatten().filter(|c| c["id"] == id) {
                for (bone, v) in c["bones"].as_object().into_iter().flatten() {
                    let Some(i) = self.m.nodes.iter().position(|n| n.name == *bone) else { continue };
                    let three = |k: &str, d: f32| Vec3::from_array(std::array::from_fn(|j| v[k][j].as_f64().map(|x| x as f32).unwrap_or(d)));
                    p.s[i] *= three("scale", 1.0);
                    p.t[i] += three("move", 0.0);
                }
            }
        }
        // tall, wide, head: the sizes of the editor's rows, as the crate puts them on
        let wide = num(a, "wide", 1.0);
        let root = self.root(num(a, "yaw", 0.0)) * Mat4::from_scale(Vec3::new(wide, num(a, "tall", 1.0), wide));
        self.rig.palette(&self.m, &p, root, num(a, "head", 1.0));
        self.a = p;
    }
    fn root(&self, yaw: f32) -> Mat4 {
        Mat4::from_rotation_y((yaw + if self.m.faces_back { 180.0 } else { 0.0 }).to_radians())
    }
    /// which meshes are on: outfit=hair:tuft,top:tee,... ; without it the file's own default set; without one, everything
    fn hidden(&self, a: &Args) -> Vec<bool> {
        let parts = &self.m.sets["parts"];
        let default = self.m.sets["default"].as_str().unwrap_or("").to_string();
        let outfit: Vec<String> = a.get("outfit").cloned().unwrap_or(default).split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        let mut hides: Vec<String> = a.get("hide").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
        if !outfit.is_empty() {
            for o in &outfit {
                for z in parts[o]["hides"].as_array().into_iter().flatten().filter_map(|z| z.as_str()) {
                    hides.push(z.into());
                }
            }
        }
        self.m.prims.iter().map(|p| {
            if let Some(only) = a.get("only") {
                return !only.split(',').any(|o| p.name.starts_with(o));
            }
            // "shoes:boots/shaft" is a piece of "shoes:boots" that other parts may hide by "shoes/shaft"
            let (item, piece) = p.name.split_once('/').unwrap_or((&p.name, ""));
            if hides.contains(&p.name) || !piece.is_empty() && hides.contains(&format!("{}/{piece}", item.split(':').next().unwrap())) {
                return true;
            }
            !outfit.is_empty() && parts.get(item).is_some() && !outfit.iter().any(|o| o == item)
        }).collect()
    }
    fn shot(&self, a: &Args, w: u32, h: u32) -> Shot {
        let mut c = Cam { fill: num(a, "fill", 0.74), feet: num(a, "feet", 0.17), eye: num(a, "eye", 0.63), dist: num(a, "dist", 2.53), cx: num(a, "cx", 0.5), zoom: None };
        if let Some(z) = a.get("zoom") {
            let v: Vec<f32> = z.split(',').map(|x| x.parse().unwrap()).collect();
            c.zoom = Some((Vec3::new(v[0], v[1], v[2]), v[3]));
        }
        let (vp, eye) = c.matrix(self.height, w, h);
        let mut light = Light::default();
        light.shadow = num(a, "shadow", light.shadow);
        if let Some(k) = a.get("key") {
            let k: f32 = k.parse().unwrap();
            light.key *= k;
        }
        light.rim *= num(a, "rim", 1.0);
        let light_vp = light_vp(&light, self.height);
        let floor = a.get("clip").and_then(|c| self.clip(c.split('@').next().unwrap())).is_none_or(|c| c.floor);
        Shot { vp, light_vp, eye, blobs: blobs(&self.m, &self.rig, self.height, num(a, "floor", if floor { 1.0 } else { 0.0 })), mirror: num(a, "mirror", 0.0), mirror_len: self.height * num(a, "mirrorlen", 0.30), double: self.m.mats.iter().map(|m| m.double).collect(), light }
    }
    fn face(&self, a: &Args) -> (HashMap<usize, (Vec2, Vec2)>, HashMap<(usize, usize), f32>) {
        // faces=1: what the clip says about the face at this time, on top of the resting expression
        let mut a = a.clone();
        if num(&a, "faces", 0.0) > 0.0 {
            let (n, t) = a.get("clip").and_then(|c| c.split_once('@')).map(|(n, t)| (n.to_string(), t.parse::<f32>().unwrap_or(0.0))).unwrap_or_default();
            if let Some(c) = self.clip(&n) {
                let on: Vec<&str> = c.faces.iter().filter(|f| t >= f.0 && t < f.0 + f.2).map(|f| f.1.as_str()).collect();
                let all = a.get("expr").map(|e| e.as_str()).into_iter().chain(on).collect::<Vec<_>>().join("+");
                a.insert("expr".into(), all);
            }
        }
        let a = &a;
        let w: Vec<(String, f32)> = a.get("expr").map(|s| s.split('+').map(|e| { let (n, w) = e.split_once(':').unwrap_or((e, "1")); (n.to_string(), w.parse().unwrap()) }).collect()).unwrap_or_default();
        face(&self.m, &w)
    }
    fn colors(&self, a: &Args) -> HashMap<String, [f32; 3]> {
        // flat=#hex: the whole figure in one colour (the outline)
        a.iter().filter_map(|(k, v)| if k == "flat" { Some(("*".to_string(), hex(v))) } else { k.strip_prefix("color.").map(|s| (s.to_string(), hex(v))) }).collect()
    }
}

fn size(a: &Args) -> (u32, u32) {
    let s = a.get("size").cloned().unwrap_or("400x700".into());
    let (w, h) = s.split_once('x').expect("size=WxH");
    (w.parse().unwrap(), h.parse().unwrap())
}
fn save(path: &str, w: u32, h: u32, px: &[u8]) {
    if let Some(d) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(d).ok();
    }
    image::save_buffer(path, px, w, h, image::ExtendedColorType::Rgba8).unwrap();
}
fn cpu_time() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 + t.tv_nsec as f64 * 1e-9
}
fn rss() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap();
    s.split(' ').nth(1).unwrap().parse::<f64>().unwrap() * 4096.0 / 1048576.0
}
/// what the driver says this process holds on the card, in MiB
fn vram() -> String {
    let o = std::process::Command::new("nvidia-smi").output();
    let me = std::process::id().to_string();
    match o {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().find(|l| l.split_whitespace().any(|w| w == me)).and_then(|l| l.split_whitespace().find(|w| w.ends_with("MiB")).map(|w| w.to_string())).unwrap_or("not listed".into()),
        Err(_) => "no nvidia-smi".into(),
    }
}
fn stat(v: &mut Vec<f32>) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let p = |q: usize| v[(v.len() * q / 100).min(v.len() - 1)];
    format!("{:.1} / {:.1} / {:.1}", p(50), p(95), p(99))
}

fn info(path: &str) {
    let t = Instant::now();
    match Figure::open(path, None) {
        Err(e) => println!("refused: {e}"),
        Ok(f) => {
            let m = &f.m;
            println!("{path}: {} bytes, read in {:.1} ms", m.bytes, t.elapsed().as_secs_f32() * 1e3);
            println!("  {} nodes, {} palette entries in {} skins, {} primitives, {} vertices, {} triangles, {} materials, {} pictures, height {:.3}", m.nodes.len(), m.palette.len(), m.skins.len(), m.prims.len(), m.verts(), m.tris(), m.mats.len(), m.images.len(), f.height);
            println!("  humanoid bones {}, expressions {}, credit '{}'", m.human.len(), m.exprs.len(), m.credit);
            for c in &m.clips { println!("  clip {} {:.2} s, {} channels", c.name, c.len, c.channels.len()); }
            for p in &m.prims { println!("  {:30} {:6} tris  {:24} {:?} slot '{}' kind '{}'", p.name, p.idx.len() / 3, m.mats[p.mat].name, m.mats[p.mat].alpha, m.mats[p.mat].slot, m.mats[p.mat].kind); }
        }
    }
}

struct Stage {
    gpu: Option<Gpu>,
    figs: HashMap<String, (Figure, Option<Scene>, soft::Soft)>,
    targets: HashMap<(u32, u32, u32), Targets>,
}
impl Stage {
    fn fig(&mut self, a: &Args) -> String {
        let path = a.get("model").expect("model=").clone();
        let clips = a.get("clips").cloned();
        let key = format!("{path}|{}", clips.clone().unwrap_or_default());
        if !self.figs.contains_key(&key) {
            let f = Figure::open(&path, clips.as_ref()).unwrap_or_else(|e| panic!("{path}: {e}"));
            let s = self.gpu.as_ref().map(|g| g.upload(&f.m));
            let so = soft::Soft::new(&f.m);
            self.figs.insert(key.clone(), (f, s, so));
        }
        key
    }
    fn picture(&mut self, a: &Args) -> (u32, u32, Vec<u8>) {
        let k = self.fig(a);
        let (w, h) = size(a);
        let ss = num(a, "ss", 1.0) as u32;
        let (f, sc, so) = self.figs.get_mut(&k).unwrap();
        f.pose(a);
        let shot = f.shot(a, w, h);
        let (uv, mo) = f.face(a);
        let colors = f.colors(a);
        let morphed = morph(&f.m, &mo);
        let mut px = vec![];
        if num(a, "soft", 0.0) > 0.0 {
            let mut sk = vec![];
            skin_cpu(&f.m, &f.rig.pal, &morphed, &mut sk);
            so.threads = num(a, "soft", 1.0) as usize;
            px = so.draw(&f.m, &f.hidden(a), &sk, &shot, w, h, &uv, &colors);
        } else {
            let g = self.gpu.as_ref().expect("no GPU");
            let t = self.targets.entry((w, h, ss)).or_insert_with(|| g.targets(w, h, ss));
            let s = sc.as_mut().unwrap();
            s.hidden = f.hidden(a);
            g.materials(&f.m, s, &uv, &colors);
            g.morphs(&f.m, s, &morphed);
            g.frame(s, t, &shot, &f.rig.pal, false);
            let rb = g.read_buffer(t);
            g.read(t, &rb, &mut px);
        }
        (w, h, px)
    }
}

fn anim(a: &Args, st: &mut Stage) {
    // play=idle:3,wave,idle:2  -> clips one after the other with a cross-fade
    let fps = num(a, "fps", 30.0);
    let fade = num(a, "fade", 0.35);
    let out = a.get("out").expect("out=");
    let k = st.fig(a);
    let list: Vec<(String, f32)> = a.get("play").expect("play=").split(',').map(|s| {
        let (n, d) = s.split_once(':').unwrap_or((s, ""));
        let len = st.figs[&k].0.clip(n).unwrap_or_else(|| panic!("no clip {n}")).len;
        (n.to_string(), d.parse().unwrap_or(len))
    }).collect();
    let total: f32 = list.iter().map(|x| x.1).sum();
    let n = (total * fps) as usize;
    let t0 = Instant::now();
    for i in 0..n {
        let t = i as f32 / fps;
        let (mut s, mut j) = (0.0, 0);
        while j + 1 < list.len() && t >= s + list[j].1 { s += list[j].1; j += 1; }
        let mut x = a.clone();
        x.insert("clip".into(), format!("{}@{}", list[j].0, t - s));
        if j > 0 && t - s < fade {
            let k = 1.0 - (t - s) / fade;
            x.insert("mix".into(), format!("{}@{}*{}", list[j - 1].0, list[j - 1].1 + t - s, k * k * (3.0 - 2.0 * k)));
        }
        let b = (t * 0.27 + 0.13).fract() / 0.27;
        if b < 0.11 { let e = x.get("expr").map(|e| format!("{e}+blink")).unwrap_or("blink".into()); x.insert("expr".into(), e); }
        x.insert("t".into(), t.to_string());
        x.entry("breath".into()).or_insert("1".into());
        let (w, h, px) = st.picture(&x);
        save(&format!("{out}/{i:04}.png"), w, h, &px);
    }
    println!("{n} frames in {:.2} s", t0.elapsed().as_secs_f32());
}

fn bench(a: &Args) {
    let r0 = rss();
    let mode = a.get("mode").cloned().unwrap_or("gpu".into());
    let (w, h) = size(a);
    let pace = num(a, "pace", 0.0);
    let sec = num(a, "sec", 5.0);
    let read = num(a, "read", 0.0) > 0.0;
    let timed = num(a, "ts", 1.0) > 0.0;
    let mut f = Figure::open(a.get("model").expect("model="), a.get("clips")).unwrap();
    let r1 = rss();
    let name = a.get("clip").cloned().or(f.m.clips.first().map(|c| c.name.clone())).unwrap_or_default();
    let name2 = a.get("mix").cloned();
    let (uv, mo) = f.face(a);
    let colors = f.colors(a);
    let morphed = morph(&f.m, &mo);
    let (mut pose_us, mut skin_us, mut rec_us, mut read_us, mut all_us) = (vec![], vec![], vec![], vec![], vec![]);
    let mut gt: [Vec<f32>; 4] = Default::default();
    let step = |f: &mut Figure, t: f32| {
        let x = Instant::now();
        f.a.copy_from(&f.rest);
        let c = |n: &str, f: &Figure| f.foreign.iter().position(|c| c.name == n).map(|i| (true, i)).or(f.m.clips.iter().position(|c| c.name == n).map(|i| (false, i)));
        for (k, n) in [Some(&name), name2.as_ref()].into_iter().enumerate() {
            let Some((fo, i)) = n.and_then(|n| c(n, f)) else { continue };
            let cl = if fo { &f.foreign[i] } else { &f.m.clips[i] };
            if k == 0 { sample(cl, t % cl.len.max(1e-3), &mut f.a); } else {
                f.b.copy_from(&f.rest);
                sample(cl, t % cl.len.max(1e-3), &mut f.b);
                let (a, b) = (&mut f.a, &f.b);
                a.blend(b, 0.5);
            }
        }
        f.rig.layers(&mut f.a, Layers { breath: 1.0, look: (4.0, 2.0) }, t);
        let root = f.root(0.0);
        f.rig.palette(&f.m, &f.a, root, 1.0);
        x.elapsed().as_secs_f32() * 1e6
    };
    let n = if pace > 0.0 { (sec * pace) as usize } else { num(a, "n", 600.0) as usize };
    let mut px = vec![];
    let mut sk = vec![];
    let hidden = f.hidden(a);
    let drawn: usize = f.m.prims.iter().zip(&hidden).filter(|(_, h)| !**h).map(|(p, _)| p.idx.len() / 3).sum();
    let (mut label, mut vr, mut own, mut up, mut pipe) = (String::new(), String::new(), 0u64, 0.0, 0.0);
    let (cpu, wall);
    if mode == "soft" {
        let mut so = soft::Soft::new(&f.m);
        so.threads = num(a, "threads", 1.0) as usize;
        for i in 0..3 { step(&mut f, i as f32); }
        let (c0, t0) = (cpu_time(), Instant::now());
        for i in 0..n {
            let t = Instant::now();
            pose_us.push(step(&mut f, i as f32 / pace.max(60.0)));
            let x = Instant::now();
            skin_cpu(&f.m, &f.rig.pal, &morphed, &mut sk);
            skin_us.push(x.elapsed().as_secs_f32() * 1e6);
            let shot = f.shot(a, w, h);
            let x = Instant::now();
            std::hint::black_box(so.draw(&f.m, &hidden, &sk, &shot, w, h, &uv, &colors));
            rec_us.push(x.elapsed().as_secs_f32() * 1e6);
            all_us.push(t.elapsed().as_secs_f32() * 1e6);
            if pace > 0.0 { let next = t0 + Duration::from_secs_f32((i + 1) as f32 / pace); std::thread::sleep(next.saturating_duration_since(Instant::now())); }
        }
        cpu = cpu_time() - c0;
        wall = t0.elapsed().as_secs_f64();
    } else {
        let x = Instant::now();
        let ctx = context().unwrap();
        label = ctx.name.clone();
        let g = Gpu::new(ctx);
        pipe = x.elapsed().as_secs_f32() * 1e3;
        let x = Instant::now();
        let mut s = g.upload(&f.m);
        s.hidden = hidden.clone();
        let t = g.targets(w, h, num(a, "ss", 1.0) as u32);
        g.materials(&f.m, &s, &uv, &colors);
        g.morphs(&f.m, &mut s, &morphed);
        g.wait();
        up = x.elapsed().as_secs_f32() * 1e3;
        own = t.bytes + s.bytes + g.shadow_bytes;
        let rb = g.read_buffer(&t);
        let mut tmp = vec![];
        let ident = vec![[1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]; 1];
        for i in 0..20 { step(&mut f, i as f32); let shot = f.shot(a, w, h); g.frame(&s, &t, &shot, &f.rig.pal, false); g.wait(); }
        vr = vram();
        let (c0, t0) = (cpu_time(), Instant::now());
        for i in 0..n {
            let b = Instant::now();
            pose_us.push(step(&mut f, i as f32 / pace.max(60.0)));
            let shot = f.shot(a, w, h);
            let x = Instant::now();
            if mode == "cpuskin" {
                skin_cpu(&f.m, &f.rig.pal, &morphed, &mut sk);
                g.upload_skinned(&f.m, &s, &sk, &mut tmp);
                skin_us.push(x.elapsed().as_secs_f32() * 1e6);
            }
            let x = Instant::now();
            g.frame(&s, &t, &shot, if mode == "cpuskin" { &ident } else { &f.rig.pal }, timed);
            rec_us.push(x.elapsed().as_secs_f32() * 1e6);
            if read { let x = Instant::now(); g.read(&t, &rb, &mut px); read_us.push(x.elapsed().as_secs_f32() * 1e6); }
            if timed { for (v, x) in gt.iter_mut().zip(g.times(&shot)) { v.push(x); } } else if !read && pace == 0.0 { g.wait(); }
            all_us.push(b.elapsed().as_secs_f32() * 1e6);
            if pace > 0.0 { let next = t0 + Duration::from_secs_f32((i + 1) as f32 / pace); std::thread::sleep(next.saturating_duration_since(Instant::now())); }
        }
        g.wait();
        cpu = cpu_time() - c0;
        wall = t0.elapsed().as_secs_f64();
        let rep = g.ctx.dev.generate_allocator_report();
        if let Some(r) = rep { vr += &format!(", wgpu allocator {:.1} MiB used of {:.1} MiB reserved", r.total_allocated_bytes as f64 / 1048576.0, r.total_reserved_bytes as f64 / 1048576.0); }
    }
    println!("## {} {} {}x{} ss{} pace {} {} | {} tris drawn of {}, {} palette, clip {}{} | {}", a["model"].rsplit('/').next().unwrap(), mode, w, h, num(a, "ss", 1.0), pace, if read { "readback" } else { "" }, drawn, f.m.tris(), f.m.palette.len(), name, name2.map(|n| format!(" + {n}")).unwrap_or_default(), label);
    println!("   {} frames in {:.2} s; process CPU {:.2} ms per frame = {:.2} % of one core", n, wall, cpu * 1e3 / n as f64, cpu / wall * 100.0);
    println!("   CPU us median/95/99: pose+palette {} | skinning {} | {} {} | read-back {} | whole frame {}", stat(&mut pose_us), stat(&mut skin_us), if mode == "soft" { "draw" } else { "record+submit" }, stat(&mut rec_us), stat(&mut read_us), stat(&mut all_us));
    println!("   GPU us: shadow map {} | figure {} | mirror {} | last pass {}", stat(&mut gt[0]), stat(&mut gt[1]), stat(&mut gt[2]), stat(&mut gt[3]));
    println!("   memory: RSS start {:.1}, model loaded {:.1}, end {:.1} MiB; our buffers and targets {:.1} MiB; card: {}; device+pipelines {:.0} ms, upload {:.1} ms", r0, r1, rss(), own as f64 / 1048576.0, vr, pipe, up);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let kv = parse(args.iter().skip(2).cloned());
    match args.get(1).map(|s| s.as_str()) {
        Some("info") => info(&args[2]),
        Some("bench") => bench(&kv),
        Some("anim") => {
            let g = if num(&kv, "soft", 0.0) > 0.0 { None } else { Some(Gpu::new(context().unwrap())) };
            anim(&kv, &mut Stage { gpu: g, figs: HashMap::new(), targets: HashMap::new() });
        }
        Some("batch") => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let jobs: Vec<Args> = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| { let mut a = kv.clone(); a.extend(parse(l.split_whitespace().map(String::from))); a }).collect();
            let gpu = if jobs.iter().any(|a| num(a, "soft", 0.0) == 0.0) { Some(Gpu::new(context().unwrap())) } else { None };
            let mut st = Stage { gpu, figs: HashMap::new(), targets: HashMap::new() };
            let t = Instant::now();
            for a in &jobs {
                let (w, h, px) = st.picture(a);
                save(a.get("out").expect("out="), w, h, &px);
            }
            println!("{} pictures in {:.2} s", jobs.len(), t.elapsed().as_secs_f32());
        }
        _ => println!("info <model> | batch <list> | anim key=value ... | bench key=value ..."),
    }
}
