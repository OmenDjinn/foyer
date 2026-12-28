//! A picture and its smaller copies, averaged with alpha taken into account so that see-through
//! edges do not darken.
use crate::look::{dec, enc8};
use std::sync::OnceLock;

pub type Level = (u32, u32, Vec<u8>);

pub fn linear() -> &'static [f32; 256] {
    static T: OnceLock<[f32; 256]> = OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|i| dec(i as f32 / 255.0)))
}

/// the next smaller level
pub fn half(w: u32, h: u32, px: &[u8]) -> Level {
    let lin = linear();
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity(nw as usize * nh as usize * 4);
    for y in 0..nh {
        for x in 0..nw {
            let mut s = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = ((y * 2 + dy).min(h - 1) as usize * w as usize
                    + (x * 2 + dx).min(w - 1) as usize)
                    * 4;
                let a = px[i + 3] as f32 / 255.0;
                for k in 0..3 {
                    s[k] += lin[px[i + k] as usize] * a * 0.25;
                }
                s[3] += a * 0.25;
            }
            let a = s[3].max(1e-6);
            out.extend([
                enc8(s[0] / a),
                enc8(s[1] / a),
                enc8(s[2] / a),
                (s[3] * 255.0 + 0.5) as u8,
            ]);
        }
    }
    (nw, nh, out)
}

/// all levels below the picture itself, down to one pixel
pub fn chain(w: u32, h: u32, px: &[u8]) -> Vec<Level> {
    let mut out: Vec<Level> = vec![];
    let (mut cw, mut ch) = (w, h);
    while cw > 1 || ch > 1 {
        let next = half(cw, ch, out.last().map(|l| &l.2[..]).unwrap_or(px));
        (cw, ch) = (next.0, next.1);
        out.push(next);
    }
    out
}
