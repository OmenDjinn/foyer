//! The two colours a game's cover is known by: the fan tee of the avatar is made of them.
//! SPDX-License-Identifier: GPL-3.0-only

/// A colour, 0..255 each.
pub type Rgb = [u8; 3];

/// about this many pixels are looked at, whatever the picture's size
const LOOKED_AT: usize = 4096;
/// the colour circle in parts of 30 degrees; part 0 is red, from -15 to 15
const PARTS: usize = 12;
/// under this a pixel is a grey: it has no part
const GREY: f32 = 0.18;
/// a second colour stands at least this many parts away from the first (60 degrees)
const APART: usize = 2;
/// and it is seen on the first: this far from it, red, green and blue from 0 to 1
const SEEN_APART: f32 = 0.35;

/// The main colour of the picture and one that goes against it, as colours a cloth can have (never black, never
/// white, not glaring). `rgba` is `w * h` pixels of four bytes. `None` for a picture with nothing in it.
///
/// The main colour is the colourful one that covers most, not the average: a cover of blue night with a red coat is
/// blue, not purple. The second is the next colour far enough from it, else a light or a dark of the main one.
pub fn cover_colours(rgba: &[u8], w: usize, h: usize) -> Option<[Rgb; 2]> {
    if w == 0 || h == 0 || rgba.len() < w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    // a grid with the same step both ways, so every part of the picture counts the same
    let step = ((w * h / LOOKED_AT) as f32).sqrt().floor().max(1.0) as usize;
    let mut part = [(0.0f32, [0.0f32; 3]); PARTS];
    let (mut seen, mut plain) = (0.0f32, [0.0f32; 3]);
    for y in (0..h).step_by(step) {
        for x in (0..w).step_by(step) {
            let p = &rgba[(y * w + x) * 4..][..4];
            if p[3] < 128 {
                continue;
            }
            let c = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0);
            seen += 1.0;
            add(&mut plain, c, 1.0);
            let (hue, sat, val) = hsv(c);
            if sat >= GREY && val >= GREY {
                let weight = sat * val;
                let at = ((hue + 15.0) / 30.0) as usize % PARTS;
                part[at].0 += weight;
                add(&mut part[at].1, c, weight);
            }
        }
    }
    if seen == 0.0 {
        return None;
    }
    let most = |far: Option<usize>| {
        (0..PARTS)
            .filter(|&i| {
                far.is_none_or(|f| {
                    let d = i.abs_diff(f);
                    d.min(PARTS - d) >= APART
                })
            })
            .max_by(|&a, &b| part[a].0.total_cmp(&part[b].0))
            .filter(|&i| part[i].0 > 0.0)
    };
    let mean = |i: usize| part[i].1.map(|v| v / part[i].0);
    let Some(first) = most(None).filter(|&i| part[i].0 >= seen * 0.01) else {
        // black and white, or nearly: its grey
        let c = cloth(plain.map(|v| v / seen));
        return Some([bytes(c), bytes(against(c))]);
    };
    let c = cloth(mean(first));
    let second = most(Some(first)).filter(|&i| part[i].0 >= part[first].0 * 0.15);
    // two dull or two dark colours can be far apart on the circle and still look the same on a tee
    let second = second
        .map(|i| cloth(mean(i)))
        .filter(|&s| far(c, s) >= SEEN_APART);
    Some([bytes(c), bytes(second.unwrap_or_else(|| against(c)))])
}

/// The two colours of a tee when there is no picture, only one colour the game is known by.
pub fn from_one(c: Rgb) -> [Rgb; 2] {
    let c = cloth(c.map(|v| f32::from(v) / 255.0));
    [bytes(c), bytes(against(c))]
}

fn add(to: &mut [f32; 3], c: [f32; 3], weight: f32) {
    for i in 0..3 {
        to[i] += c[i] * weight;
    }
}

/// a colour as a cloth has it: seen in the shadow, not glaring in the light
fn cloth(c: [f32; 3]) -> [f32; 3] {
    let (h, s, v) = hsv(c);
    rgb(h, s.min(0.85), v.clamp(0.32, 0.88))
}

/// a light on a dark colour, a dark on a light one, with a little of its hue
fn against(c: [f32; 3]) -> [f32; 3] {
    let (h, s, _) = hsv(c);
    let light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    if light < 0.5 {
        rgb(h, s * 0.12, 0.93)
    } else {
        rgb(h, s * 0.5, 0.24)
    }
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn bytes(c: [f32; 3]) -> Rgb {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// hue 0..360, saturation and value 0..1
fn hsv([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let v = r.max(g).max(b);
    let d = v - r.min(g).min(b);
    if d <= 0.0 {
        return (0.0, 0.0, v);
    }
    let h = if v == r {
        (g - b) / d
    } else if v == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).rem_euclid(360.0), d / v, v)
}

fn rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let c = v * s;
    let h = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|p| p + v - c)
}

#[cfg(test)]
#[path = "cover_colours_tests.rs"]
mod tests;
