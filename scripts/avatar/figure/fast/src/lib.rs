//! The slow inner loops of sdf.py: locks of hair, tubes, folds. Plain f32 arithmetic, no threads' results depend on their number.
use std::slice::from_raw_parts as s;
use std::slice::from_raw_parts_mut as sm;
const T: usize = 2;

fn par(n: usize, out: &mut [f32], f: impl Fn(usize, &mut [f32]) + Sync) {
    let c = n.div_ceil(T).max(1);
    std::thread::scope(|t| { for (k, o) in out.chunks_mut(c).enumerate() { let f = &f; t.spawn(move || f(k * c, o)); } });
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 { return a.min(b); }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn boxd(p: &[f32], b: &[f32]) -> f32 {
    let mut q = 0.0;
    for k in 0..3 { let e = (b[k] - p[k]).max(p[k] - b[k + 3]).max(0.0); q += e * e; }
    q.sqrt()
}

/// tubes along polylines: out = min(out, distance). seg: ax ay az ra  bx by bz rb; box per tube: lo hi (radius included)
#[no_mangle]
pub unsafe extern "C" fn tubes(n: usize, p: *const f32, out: *mut f32, nt: usize, off: *const u32, seg: *const f32, bx: *const f32) {
    let (p, off) = (s(p, n * 3), s(off, nt + 1));
    let (seg, bx) = (s(seg, off[nt] as usize * 8), s(bx, nt * 6));
    par(n, sm(out, n), |a, o| for (i, d) in o.iter_mut().enumerate() {
        let q = &p[(a + i) * 3..(a + i) * 3 + 3];
        for t in 0..nt {
            if boxd(q, &bx[t * 6..t * 6 + 6]) >= *d { continue; }
            for e in off[t] as usize..off[t + 1] as usize {
                let g = &seg[e * 8..e * 8 + 8];
                let (b, w) = ([g[4] - g[0], g[5] - g[1], g[6] - g[2]], [q[0] - g[0], q[1] - g[1], q[2] - g[2]]);
                let l = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).max(1e-12);
                let h = ((w[0] * b[0] + w[1] * b[1] + w[2] * b[2]) / l).clamp(0.0, 1.0);
                let r = [w[0] - b[0] * h, w[1] - b[1] * h, w[2] - b[2] * h];
                *d = d.min((r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt() - (g[3] + (g[7] - g[3]) * h));
            }
        }
    });
}

/// locks of hair: out = smin(out, distance, k). seg as above; par per lock: flat, ridges, ridge depth, biggest radius; `up` = middle of the head
#[no_mangle]
pub unsafe extern "C" fn strands(n: usize, p: *const f32, out: *mut f32, nt: usize, off: *const u32, seg: *const f32, bx: *const f32, pr: *const f32, up: *const f32, k: f32) {
    let (p, off, up) = (s(p, n * 3), s(off, nt + 1), s(up, 3));
    let (seg, bx, pr) = (s(seg, off[nt] as usize * 8), s(bx, nt * 6), s(pr, nt * 4));
    // the frame of every segment: direction, thin direction, across
    let fr: Vec<[f32; 9]> = seg.chunks_exact(8).map(|g| {
        let b = [g[4] - g[0], g[5] - g[1], g[6] - g[2]];
        let l = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt().max(1e-9);
        let d = [b[0] / l, b[1] / l, b[2] / l];
        let m = [(g[0] + g[4]) / 2.0 - up[0], (g[1] + g[5]) / 2.0 - up[1], (g[2] + g[6]) / 2.0 - up[2]];
        let c = m[0] * d[0] + m[1] * d[1] + m[2] * d[2];
        let e = [m[0] - d[0] * c, m[1] - d[1] * c, m[2] - d[2] * c];
        let le = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt().max(1e-9);
        let e = [e[0] / le, e[1] / le, e[2] / le];
        [d[0], d[1], d[2], e[0], e[1], e[2], d[1] * e[2] - d[2] * e[1], d[2] * e[0] - d[0] * e[2], d[0] * e[1] - d[1] * e[0]]
    }).collect();
    par(n, sm(out, n), |a, o| for (i, d) in o.iter_mut().enumerate() {
        let q = &p[(a + i) * 3..(a + i) * 3 + 3];
        for t in 0..nt {
            let (flat, rn, rd, rm) = (pr[t * 4], pr[t * 4 + 1], pr[t * 4 + 2], pr[t * 4 + 3]);
            if boxd(q, &bx[t * 6..t * 6 + 6]) / flat.max(1.0) >= *d + k { continue; }
            let mut best = f32::MAX;
            for e in off[t] as usize..off[t + 1] as usize {
                let g = &seg[e * 8..e * 8 + 8];
                let (b, w) = ([g[4] - g[0], g[5] - g[1], g[6] - g[2]], [q[0] - g[0], q[1] - g[1], q[2] - g[2]]);
                let l = b[0] * b[0] + b[1] * b[1] + b[2] * b[2];
                if l < 1e-12 { continue; }
                let h = ((w[0] * b[0] + w[1] * b[1] + w[2] * b[2]) / l).clamp(0.0, 1.0);
                let v = [w[0] - b[0] * h, w[1] - b[1] * h, w[2] - b[2] * h];
                let r = g[3] + (g[7] - g[3]) * h;
                let f = &fr[e];
                let c = v[0] * f[3] + v[1] * f[4] + v[2] * f[5];
                let oo = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
                let mut x = ((oo - c * c).max(0.0) + c * flat * c * flat).sqrt();
                if rd > 0.0 {
                    let y = v[0] * f[6] + v[1] * f[7] + v[2] * f[8];
                    x += rd * (0.5 + 0.5 * (y / r.max(1e-4) * std::f32::consts::PI * rn).cos()) * step(0.3, 0.9, r / rm.max(1e-6));
                }
                best = best.min((x - r) / (1.0 + (flat - 1.0) * c.abs() / oo.sqrt().max(1e-6)));
            }
            *d = smin(*d, best, k);
        }
    });
}

/// folds of cloth: out += how far the surface moves out. seg: ax ay az ta  bx by bz tb; par per fold: amp, width, e0, e1, lips, -
#[no_mangle]
pub unsafe extern "C" fn folds(n: usize, p: *const f32, out: *mut f32, nt: usize, off: *const u32, seg: *const f32, bx: *const f32, pr: *const f32) {
    let (p, off) = (s(p, n * 3), s(off, nt + 1));
    let (seg, bx, pr) = (s(seg, off[nt] as usize * 8), s(bx, nt * 6), s(pr, nt * 6));
    par(n, sm(out, n), |a, o| for (i, d) in o.iter_mut().enumerate() {
        let q = &p[(a + i) * 3..(a + i) * 3 + 3];
        for t in 0..nt {
            let (amp, wd, e0, e1, lips) = (pr[t * 6], pr[t * 6 + 1], pr[t * 6 + 2], pr[t * 6 + 3], pr[t * 6 + 4]);
            if boxd(q, &bx[t * 6..t * 6 + 6]) >= 2.7 * wd { continue; }
            let (mut best, mut at) = (f32::MAX, 0.0);
            for e in off[t] as usize..off[t + 1] as usize {
                let g = &seg[e * 8..e * 8 + 8];
                let (b, w) = ([g[4] - g[0], g[5] - g[1], g[6] - g[2]], [q[0] - g[0], q[1] - g[1], q[2] - g[2]]);
                let l = b[0] * b[0] + b[1] * b[1] + b[2] * b[2];
                if l < 1e-12 { continue; }
                let h = ((w[0] * b[0] + w[1] * b[1] + w[2] * b[2]) / l).clamp(0.0, 1.0);
                let v = [w[0] - b[0] * h, w[1] - b[1] * h, w[2] - b[2] * h];
                let x = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
                if x < best { best = x; at = g[3] + (g[7] - g[3]) * h; }
            }
            let u = best / (wd * wd);
            if u > 7.3 { continue; }
            let env = (if e0 > 0.0 { step(0.0, e0, at) } else { 1.0 }) * step(1.0, e1, at);
            *d += amp * (1.0 - lips * u) * (-u).exp() * env;
        }
    });
}
