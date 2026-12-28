//! What is put together from the pictures of a category's games: the deck of covers on its tile and the wall behind the horizon.
//! Nothing here knows the window; it runs on a thread of its own. The same games give the same picture.
//! SPDX-License-Identifier: GPL-3.0-only
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

pub type Pic = SharedPixelBuffer<Rgba8Pixel>;

/// A wall is as large as the widest picture of a game is kept, in the shape of what is above the horizon.
pub const WALL: (u32, u32) = (2560, 844);
/// No wall is made of more games.
pub const WALL_GAMES: usize = 32;
/// No deck has more cards.
pub const DECK_GAMES: usize = 7;
/// Lutris' own banners are 184 pixels wide: such a one is not blown up while there is a cover to cut from.
const SMALL: u32 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deck {
    Hand,
    Shelf,
    Ribbon,
    Pocket,
}

impl Deck {
    pub fn of(id: &str) -> Option<Deck> {
        Some(match id {
            "hand" => Deck::Hand,
            "shelf" => Deck::Shelf,
            "ribbon" => Deck::Ribbon,
            "pocket" => Deck::Pocket,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    Posters,
    Gallery,
    Curved,
    Pinned,
}

impl Wall {
    pub fn of(id: &str) -> Option<Wall> {
        Some(match id {
            "posters" => Wall::Posters,
            "gallery" => Wall::Gallery,
            "curved" => Wall::Curved,
            "pinned" => Wall::Pinned,
            _ => return None,
        })
    }
}

/// A game as a wall wants it.
#[derive(Clone)]
pub struct Game {
    pub cover: Option<Pic>,
    /// its wide cover, or Lutris' banner
    pub wide: Option<PathBuf>,
}

/// One card, in units of the tile (420 x 320). While the deck is closed it stands `dx`, `dy` away and turned `dturn` less.
pub struct Card {
    pub pic: Pic,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// degrees, about a point that is given from the card's own corner
    pub turn: f32,
    pub px: f32,
    pub py: f32,
    pub dx: f32,
    pub dy: f32,
    pub dturn: f32,
}

pub struct DeckArt {
    /// the hindmost first
    pub cards: Vec<Card>,
    /// lies over them, and is not cut off with them
    pub lip: Option<Pic>,
}

// ---- the hazard, which is the same each time
pub struct Dice(u64);

impl Dice {
    pub fn new(word: &str, salt: u64) -> Dice {
        Dice(word.bytes().fold(0xcbf2_9ce4_8422_2325 ^ salt, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
        }))
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 up to 1
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn shuffle<T>(&mut self, l: &mut [T]) {
        for i in (1..l.len()).rev() {
            let j = self.below(i + 1);
            l.swap(i, j);
        }
    }
}

/// Which of `n` games a wall is made of: some from the whole list, not its beginning.
pub fn pick(word: &str, n: usize) -> Vec<usize> {
    let mut l: Vec<usize> = (0..n).collect();
    if n > WALL_GAMES {
        Dice::new(word, 1).shuffle(&mut l);
        l.truncate(WALL_GAMES);
        l.sort_unstable();
    }
    l
}

// ---- pictures
/// A picture in the size it is drawn with.
struct Tex {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

impl Tex {
    /// the middle of `p` in the shape of w x h; `up`: of what is too tall more is cut off below
    fn cut(p: &Pic, w: u32, h: u32, up: bool) -> Tex {
        let (w, h) = (w.max(1), h.max(1));
        let (sw, sh) = (p.width().max(1), p.height().max(1));
        let k = (sw as f32 / w as f32).min(sh as f32 / h as f32);
        let (cw, ch) = (
            ((w as f32 * k).round() as u32).clamp(1, sw),
            ((h as f32 * k).round() as u32).clamp(1, sh),
        );
        let y = ((sh - ch) as f32 * if up { 0.35 } else { 0.5 }) as u32;
        let (x, all) = ((sw - cw) / 2, p.as_slice());
        let part = image::RgbaImage::from_fn(cw, ch, |i, j| {
            let c = all[((y + j) * sw + x + i) as usize];
            image::Rgba([c.r, c.g, c.b, c.a])
        });
        let px = image::imageops::resize(&part, w, h, image::imageops::FilterType::CatmullRom)
            .pixels()
            .map(|c| {
                let a = c.0[3] as f32 / 255.0 / 255.0;
                [c.0[0] as f32 * a, c.0[1] as f32 * a, c.0[2] as f32 * a]
            })
            .collect();
        Tex {
            w: w as usize,
            h: h as usize,
            px,
        }
    }
    /// between its points; (0, 0) is the corner of the first one
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let x = (x - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        std::array::from_fn(|i| {
            (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
        })
    }
    /// a fraction of its width and height
    fn of(&self, u: f32, v: f32) -> [f32; 3] {
        self.at(u * self.w as f32, v * self.h as f32)
    }
}

fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let p = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    (1.0 - p * (-x * x).exp()).copysign(x)
}

/// how much of a blurred edge-to-edge strip from a to b lies at x
fn soft(x: f32, a: f32, b: f32, sigma: f32) -> f32 {
    let k = sigma.max(0.01) * std::f32::consts::SQRT_2;
    0.5 * (erf((x - a) / k) - erf((x - b) / k))
}

fn over(d: &mut [f32; 4], c: [f32; 3], a: f32) {
    for (d, c) in d.iter_mut().zip([c[0], c[1], c[2], 1.0]) {
        *d = c * a + *d * (1.0 - a);
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// Some rows of a picture that is being painted; colours are weighed by their opacity.
struct Band<'a> {
    w: usize,
    y0: usize,
    px: &'a mut [[f32; 4]],
}

/// A picture that lies somewhere, maybe turned.
struct Stamp {
    tex: Arc<Tex>,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    /// radians, clockwise
    angle: f32,
    radius: f32,
    /// a frame around the picture, inside of its size
    border: f32,
    border_color: [f32; 3],
    /// a line along the edge
    line: f32,
    line_color: [f32; 3],
    line_a: f32,
    /// of its shadow: how soft, how dark, how far away
    shadow: (f32, f32, f32, f32),
}

fn round_box(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

impl Stamp {
    fn new(tex: Arc<Tex>, cx: f32, cy: f32, w: f32, h: f32) -> Stamp {
        Stamp {
            tex,
            cx,
            cy,
            w,
            h,
            angle: 0.0,
            radius: 0.0,
            border: 0.0,
            border_color: [0.0; 3],
            line: 0.0,
            line_color: [1.0; 3],
            line_a: 0.0,
            shadow: (0.0, 0.0, 0.0, 0.0),
        }
    }
    /// half of the room it takes, its shadow included
    fn reach(&self) -> (f32, f32) {
        let (s, c) = (self.angle.sin().abs(), self.angle.cos().abs());
        let (sigma, a, dx, dy) = self.shadow;
        let more = if a > 0.0 {
            3.0 * sigma + dx.abs().max(dy.abs())
        } else {
            0.0
        };
        (
            (self.w * c + self.h * s) / 2.0 + more + 1.0,
            (self.w * s + self.h * c) / 2.0 + more + 1.0,
        )
    }
    fn draw(&self, b: &mut Band) {
        let (rx, ry) = self.reach();
        let rows = b.px.len() / b.w;
        let y0 = ((self.cy - ry).floor().max(b.y0 as f32)) as usize;
        let y1 = (self.cy + ry).ceil().min((b.y0 + rows) as f32).max(0.0) as usize;
        let x0 = (self.cx - rx).floor().max(0.0) as usize;
        let x1 = (self.cx + rx).ceil().min(b.w as f32).max(0.0) as usize;
        let (s, c) = self.angle.sin_cos();
        let (hw, hh) = (self.w / 2.0, self.h / 2.0);
        let (sigma, a, sx, sy) = self.shadow;
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - self.cx, y as f32 + 0.5 - self.cy);
                let (u, v) = (dx * c + dy * s, dy * c - dx * s);
                let d = &mut b.px[(y - b.y0) * b.w + x];
                let edge = round_box(u, v, hw, hh, self.radius);
                let cover = (0.5 - edge).clamp(0.0, 1.0);
                if a > 0.0 && cover < 1.0 {
                    let (ox, oy) = (dx - sx, dy - sy);
                    let (ou, ov) = (ox * c + oy * s, oy * c - ox * s);
                    over(
                        d,
                        [0.0; 3],
                        a * soft(ou, -hw, hw, sigma) * soft(ov, -hh, hh, sigma),
                    );
                }
                if cover <= 0.0 {
                    continue;
                }
                let (iw, ih) = (hw - self.border, hh - self.border);
                let mut p = self.tex.of((u + iw) / (2.0 * iw), (v + ih) / (2.0 * ih));
                if self.border > 0.0 {
                    let out = (0.5 + round_box(u, v, iw, ih, 0.0)).clamp(0.0, 1.0);
                    p = mix(p, self.border_color, out);
                }
                if self.line > 0.0 {
                    let on = (0.5 + edge + self.line).clamp(0.0, 1.0);
                    p = mix(p, self.line_color, on * self.line_a);
                }
                over(d, p, cover);
            }
        }
    }
}

fn workers() -> usize {
    std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8))
}

/// Each on one of some threads, in the same order.
fn each<T: Sync, R: Send>(l: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let per = l.len().div_ceil(workers()).max(1);
    std::thread::scope(|s| {
        let f = &f;
        let threads: Vec<_> = l
            .chunks(per)
            .map(|c| s.spawn(move || c.iter().map(f).collect::<Vec<R>>()))
            .collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_default())
            .collect()
    })
}

/// A wall is bright in places no picture of a game is: where the profile stands, at the top right, it is dimmer.
fn corner(x: f32, y: f32) -> f32 {
    let (dx, dy) = ((x - 0.80 * W) / (0.19 * W), (y - 0.24 * H) / (0.30 * H));
    1.0 - 0.5 * (-(dx * dx + dy * dy)).exp()
}

/// A picture, painted by some threads at once: what lies behind, what is drawn onto it, and what the colours are multiplied with.
fn paint(
    w: u32,
    h: u32,
    base: impl Fn(f32, f32) -> [f32; 4] + Sync,
    draw: impl Fn(&mut Band) + Sync,
    light: impl Fn(f32, f32) -> f32 + Sync,
) -> Pic {
    let mut out = Pic::new(w, h);
    let rows = (h as usize).div_ceil(workers()).max(1);
    let wide = w as usize;
    std::thread::scope(|s| {
        for (i, part) in out.make_mut_slice().chunks_mut(rows * wide).enumerate() {
            let (base, draw, light) = (&base, &draw, &light);
            s.spawn(move || {
                let y0 = i * rows;
                let at = |j: usize| ((j % wide) as f32 + 0.5, (y0 + j / wide) as f32 + 0.5);
                let mut px: Vec<[f32; 4]> = (0..part.len())
                    .map(|j| {
                        let (x, y) = at(j);
                        base(x, y)
                    })
                    .collect();
                draw(&mut Band {
                    w: wide,
                    y0,
                    px: &mut px,
                });
                for (j, (o, p)) in part.iter_mut().zip(&px).enumerate() {
                    let (x, y) = at(j);
                    let k = light(x, y) * if (w, h) == WALL { corner(x, y) } else { 1.0 };
                    let b = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
                    *o = Rgba8Pixel {
                        r: b(p[0] * k),
                        g: b(p[1] * k),
                        b: b(p[2] * k),
                        a: b(p[3]),
                    };
                }
            });
        }
    });
    out
}

// ---- walls
/// Where a picture hangs, in cells, and whose it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    game: usize,
}

/// Covers and wide ones, small and large, and how often each is taken.
const KINDS: [(usize, usize, usize); 4] = [(2, 3, 5), (4, 2, 5), (4, 6, 1), (6, 3, 2)];

/// Fills a grid with covers and wide covers of `n` games. Nothing is left over (at the right and at the bottom they reach out of it), and neighbours
/// differ where there are games enough.
fn pack(cols: usize, rows: usize, n: usize, dice: &mut Dice) -> Vec<Place> {
    let mut grid: Vec<Option<usize>> = vec![None; cols * rows];
    let mut used: BTreeMap<(usize, (usize, usize)), usize> = BTreeMap::new();
    let mut out = vec![];
    for y in 0..rows {
        for x in 0..cols {
            if grid[y * cols + x].is_some() {
                continue;
            }
            let free = (x..cols)
                .take_while(|x| grid[y * cols + x].is_none())
                .count();
            let edge = x + free == cols;
            let fits: Vec<_> = KINDS.iter().filter(|k| edge || k.0 <= free).collect();
            // a slit of one cell is not left beside it
            let good: Vec<_> = fits
                .iter()
                .filter(|k| edge || free - k.0 != 1)
                .copied()
                .collect();
            let from = if good.is_empty() { fits } else { good };
            let mut at = dice.below(from.iter().map(|k| k.2).sum());
            let mut chosen = (free.max(1), 3);
            for k in from {
                if at < k.2 {
                    chosen = (k.0, k.1);
                    break;
                }
                at -= k.2;
            }
            let (w, h) = chosen;
            let mut near = BTreeSet::new();
            for yy in y.saturating_sub(2)..(y + h + 2).min(rows) {
                for xx in x.saturating_sub(2)..(x + w + 2).min(cols) {
                    near.extend(grid[yy * cols + xx]);
                }
            }
            let mut best = (true, usize::MAX, u64::MAX, 0);
            for g in 0..n {
                let k = (
                    near.contains(&g),
                    used.get(&(g, chosen)).copied().unwrap_or(0),
                    dice.next(),
                    g,
                );
                best = best.min(k);
            }
            let game = best.3;
            *used.entry((game, chosen)).or_default() += 1;
            for yy in y..(y + h).min(rows) {
                for xx in x..(x + w).min(cols) {
                    grid[yy * cols + xx] = Some(game);
                }
            }
            out.push(Place { x, y, w, h, game });
        }
    }
    out
}

/// What a wall is made of: both pictures of every game.
struct Both {
    cover: Pic,
    wide: Pic,
}

fn both(g: &Game) -> Option<Both> {
    let wide = g
        .wide
        .as_ref()
        .and_then(|p| image::open(p).ok())
        .map(|i| i.to_rgba8())
        .filter(|i| i.width() >= SMALL || (g.cover.is_none() && i.width() > 0))
        .map(|i| Pic::clone_from_slice(i.as_raw(), i.width(), i.height()));
    Some(match (g.cover.clone(), wide) {
        (Some(cover), Some(wide)) => Both { cover, wide },
        (Some(one), None) | (None, Some(one)) => Both {
            cover: one.clone(),
            wide: one,
        },
        (None, None) => return None,
    })
}

/// every size of every game once: (game, width, height) -> the picture
type Sizes = BTreeMap<(usize, u32, u32), Arc<Tex>>;
fn sizes(games: &[Both], want: impl Iterator<Item = (usize, u32, u32)>) -> Sizes {
    let want: Vec<_> = want.collect::<BTreeSet<_>>().into_iter().collect();
    let made = each(&want, |(g, w, h)| {
        let b = &games[*g];
        Arc::new(Tex::cut(
            if w > h { &b.wide } else { &b.cover },
            *w,
            *h,
            true,
        ))
    });
    want.into_iter().zip(made).collect()
}

/// A grid of pictures without anything behind it, flat.
fn flat(
    games: &[Both],
    cols: usize,
    rows: usize,
    cell: u32,
    gap: u32,
    radius: f32,
    dice: &mut Dice,
) -> Pic {
    let l = pack(cols, rows, games.len(), dice);
    let size = |p: &Place| (p.game, p.w as u32 * cell - gap, p.h as u32 * cell - gap);
    let tex = sizes(games, l.iter().map(size));
    let stamps: Vec<Stamp> = l
        .iter()
        .map(|p| {
            let k = size(p);
            let mut s = Stamp::new(
                tex[&k].clone(),
                p.x as f32 * cell as f32 + (gap / 2) as f32 + k.1 as f32 / 2.0,
                p.y as f32 * cell as f32 + (gap / 2) as f32 + k.2 as f32 / 2.0,
                k.1 as f32,
                k.2 as f32,
            );
            s.radius = radius;
            (s.line, s.line_a) = (2.0, if gap > 0 { 0.15 } else { 0.0 });
            s
        })
        .collect();
    paint(
        cols as u32 * cell,
        rows as u32 * cell,
        |_, _| [10.0 / 255.0, 12.0 / 255.0, 14.0 / 255.0, 1.0],
        |b| stamps.iter().for_each(|s| s.draw(b)),
        |_, _| 1.0,
    )
}

/// The wall of a category. None: there is no picture to make it of.
pub fn wall(style: Wall, name: &str, games: &[Game]) -> Option<Pic> {
    let games: Vec<Both> = each(games, both).into_iter().flatten().collect();
    if games.is_empty() {
        return None;
    }
    Some(match style {
        Wall::Posters => posters(&games, name),
        Wall::Gallery => gallery(&games, name),
        Wall::Curved => curved(&games, name),
        Wall::Pinned => pinned(&games, name),
    })
}

const W: f32 = WALL.0 as f32;
const H: f32 = WALL.1 as f32;

/// edge to edge, tilted
fn posters(games: &[Both], name: &str) -> Pic {
    const CELL: f32 = 76.0;
    const GAP: f32 = 12.0;
    let (cols, rows) = (64, 42);
    let angle = -9f32.to_radians();
    let (s, c) = angle.sin_cos();
    let mut stamps = vec![];
    let seen: Vec<_> = pack(cols, rows, games.len(), &mut Dice::new(name, 5))
        .into_iter()
        .filter_map(|p| {
            let (w, h) = (p.w as f32 * CELL - GAP, p.h as f32 * CELL - GAP);
            let x = (p.x as f32 - cols as f32 / 2.0) * CELL + GAP / 2.0 + w / 2.0;
            let y = (p.y as f32 - rows as f32 / 2.0) * CELL + GAP / 2.0 + h / 2.0;
            let (cx, cy) = (W / 2.0 - 120.0 + x * c - y * s, H / 2.0 + x * s + y * c);
            let r = w.hypot(h) / 2.0;
            (cx + r > 0.0 && cx - r < W && cy + r > 0.0 && cy - r < H)
                .then_some((p.game, w, h, cx, cy))
        })
        .collect();
    let tex = sizes(games, seen.iter().map(|p| (p.0, p.1 as u32, p.2 as u32)));
    for (g, w, h, cx, cy) in seen {
        let mut t = Stamp::new(tex[&(g, w as u32, h as u32)].clone(), cx, cy, w, h);
        (t.angle, t.radius, t.line, t.line_a) = (angle, 8.0, 2.0, 0.15);
        stamps.push(t);
    }
    paint(
        WALL.0,
        WALL.1,
        |_, _| [10.0 / 255.0, 12.0 / 255.0, 14.0 / 255.0, 1.0],
        |b| stamps.iter().for_each(|s| s.draw(b)),
        |_, y| 0.80 - 0.18 * y / H,
    )
}

/// framed, on a wall with a light on it
fn gallery(games: &[Both], name: &str) -> Pic {
    const CELL: f32 = 84.0;
    const GAP: f32 = 26.0;
    let l = pack(34, 13, games.len(), &mut Dice::new(name, 11));
    let size = |p: &Place| (p.w as f32 * CELL - GAP, p.h as f32 * CELL - GAP);
    let key = |p: &Place| {
        let (w, h) = size(p);
        (
            p.game,
            (w - 16.0).max(1.0) as u32,
            (h - 16.0).max(1.0) as u32,
        )
    };
    let tex = sizes(games, l.iter().map(key));
    let stamps: Vec<Stamp> = l
        .iter()
        .map(|p| {
            let (w, h) = size(p);
            let (x, y) = (p.x as f32 * CELL - 40.0, p.y as f32 * CELL - 46.0);
            let mut t = Stamp::new(tex[&key(p)].clone(), x + w / 2.0, y + h / 2.0, w, h);
            (t.border, t.border_color) = (8.0, rgb(12, 13, 15));
            (t.line, t.line_color, t.line_a) = (2.0, rgb(120, 130, 138), 1.0);
            t.shadow = (14.0, 190.0 / 255.0, 0.0, 10.0);
            t
        })
        .collect();
    paint(
        WALL.0,
        WALL.1,
        |x, y| {
            let v = 1.0 - ((x / W - 0.6) * 1.1).hypot(y / H - 0.25) * 0.9;
            let p = |c: f32| (c * v).clamp(8.0, 90.0) / 255.0;
            [p(64.0), p(74.0), p(82.0), 1.0]
        },
        |b| stamps.iter().for_each(|s| s.draw(b)),
        |_, y| 0.92 - 0.15 * y / H,
    )
}

/// the inside of a round wall
fn curved(games: &[Both], name: &str) -> Pic {
    let f = flat(games, 52, 14, 76, 10, 6.0, &mut Dice::new(name, 8));
    let (fw, fh) = (f.width() as f32, f.height() as f32);
    let px = f.as_slice();
    let at = |x: f32, y: f32| -> [f32; 3] {
        let x = x.clamp(0.0, fw - 2.0);
        let y = y.clamp(0.0, fh - 2.0);
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let p = |i: usize, j: usize| {
            let c = px[j * fw as usize + i];
            rgb(c.r, c.g, c.b)
        };
        mix(
            mix(p(i, j), p(i + 1, j), u),
            mix(p(i, j + 1), p(i + 1, j + 1), u),
            v,
        )
    };
    paint(
        WALL.0,
        WALL.1,
        |x, y| {
            let mut sum = [0.0; 4];
            // it is shown smaller at the sides
            for (ox, oy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                let (x, y) = ((x + ox) / W, (y + oy) / H);
                let u = (x - 0.62) * 2.0;
                let k = 1.0 / (1.0 + 0.55 * u * u);
                let c = at(
                    fw / 2.0 + (u / 1.28).clamp(-1.5, 1.5).sin() * fw * 0.46,
                    fh * 0.40 + (y - 0.40) * H * k * 1.12,
                );
                for (s, c) in sum.iter_mut().zip([c[0], c[1], c[2], 1.0]) {
                    *s += c / 4.0;
                }
            }
            sum
        },
        |_| {},
        |x, y| {
            let u = ((x / W - 0.62) * 2.0).abs().min(1.0);
            0.90 - 0.30 * u.powf(1.5) - 0.12 * y / H
        },
    )
}

/// photos, one over the other
fn pinned(games: &[Both], name: &str) -> Pic {
    const BORDER: f32 = 9.0;
    let f = flat(games, 40, 14, 19, 0, 0.0, &mut Dice::new(name, 3));
    let (fw, fh) = (f.width(), f.height());
    let blurred = image::RgbaImage::from_raw(fw, fh, f.as_bytes().to_vec())
        .map(|i| image::imageops::fast_blur(&i, 9.0))
        .unwrap_or_else(|| image::RgbaImage::new(fw, fh));
    let back = Tex {
        w: fw as usize,
        h: fh as usize,
        px: blurred
            .pixels()
            .map(|p| rgb(p.0[0], p.0[1], p.0[2]))
            .collect(),
    };
    let mut dice = Dice::new(name, 7);
    let (gx, gy) = (9, 4);
    let mut at = vec![];
    for a in 0..gy {
        for b in 0..gx {
            at.push((
                (b as f32 + 0.5 + (a % 2) as f32 * 0.5 - 0.25) * W / gx as f32
                    + dice.between(-50.0, 50.0),
                (a as f32 + 0.45) * H / gy as f32 * 1.02 + dice.between(-30.0, 30.0),
            ));
        }
    }
    dice.shuffle(&mut at);
    let mut used = vec![0usize; games.len()];
    let mut done: Vec<(f32, f32, usize)> = vec![];
    let mut cards = vec![];
    for (j, (x, y)) in at.into_iter().enumerate() {
        let (mut w, mut h) = (dice.between(170.0, 225.0), 0.0);
        if j % 5 % 2 == 0 {
            w = dice.between(350.0, 440.0);
            h = w * 0.467;
        }
        if h == 0.0 {
            h = w * 1.5;
        }
        let turn = dice.between(-13.0, 13.0).to_radians();
        let best = (0..games.len()).min_by_key(|g| {
            let near = done
                .iter()
                .any(|d| d.2 == *g && (d.0 - x).hypot(d.1 - y) < 520.0);
            (near, used[*g], dice.next())
        });
        let g = best.unwrap_or(0);
        used[g] += 1;
        done.push((x, y, g));
        cards.push((g, w.round(), h.round(), x, y, turn));
    }
    let tex = sizes(games, cards.iter().map(|c| (c.0, c.1 as u32, c.2 as u32)));
    let stamps: Vec<Stamp> = cards
        .iter()
        .map(|(g, w, h, x, y, turn)| {
            let t = tex[&(*g, *w as u32, *h as u32)].clone();
            let mut t = Stamp::new(t, *x, *y, w + 2.0 * BORDER, h + 2.0 * BORDER);
            (t.angle, t.border, t.border_color) = (*turn, BORDER, rgb(238, 240, 236));
            t.shadow = (11.0, 0.62, 8.0, 14.0);
            t
        })
        .collect();
    paint(
        WALL.0,
        WALL.1,
        |x, y| {
            let c = back.of(x / W, y / H);
            [c[0] * 0.35, c[1] * 0.35, c[2] * 0.35, 1.0]
        },
        |b| stamps.iter().for_each(|s| s.draw(b)),
        |_, y| 0.86 - 0.12 * y / H,
    )
}

// ---- decks
/// The line on which the covers stand: the top of a circle below the tile's middle.
const R: f32 = 546.0;
const CX: f32 = 210.0;
const TOP: f32 = 186.0;
/// what there is above the tile
const UP: f32 = 80.0;
const TILE: (f32, f32) = (420.0, 400.0);
/// room for a card's shadow
const ROOM: f32 = 16.0;

fn arc(x: f32) -> f32 {
    TOP + R - (R * R - (x - CX) * (x - CX)).max(0.0).sqrt()
}

/// The first game stands in the middle, the others by turns right and left of it.
fn turn_of(i: usize, mid: usize) -> usize {
    if i > mid {
        2 * (i - mid) - 1
    } else {
        2 * (mid - i)
    }
}

/// The deck of a category: `covers` are its games' in their order, `k` pixels are a unit.
pub fn deck(style: Deck, k: f32, covers: &[Pic]) -> Option<DeckArt> {
    if covers.is_empty() {
        return None;
    }
    Some(match style {
        Deck::Hand => hand(k, covers),
        Deck::Shelf => shelf(k, covers),
        Deck::Ribbon => DeckArt {
            cards: vec![whole(ribbon(k, covers))],
            lip: None,
        },
        Deck::Pocket => pocket(k, covers),
    })
}

/// as large as the tile and what is above it
fn whole(pic: Pic) -> Card {
    Card {
        pic,
        x: 0.0,
        y: -UP,
        w: TILE.0,
        h: TILE.1,
        turn: 0.0,
        px: 0.0,
        py: 0.0,
        dx: 0.0,
        dy: 0.0,
        dturn: 0.0,
    }
}

fn none(_: f32, _: f32) -> [f32; 4] {
    [0.0; 4]
}

/// A cover with round corners and a light edge, upright, and its shadow around it.
fn cover(p: &Pic, k: f32, w: f32, h: f32, shade: f32) -> Pic {
    let (pw, ph) = ((w * k).round(), (h * k).round());
    let tex = Arc::new(Tex::cut(p, pw as u32, ph as u32, false));
    let (fw, fh) = (
        ((w + 2.0 * ROOM) * k).round(),
        ((h + 2.0 * ROOM) * k).round(),
    );
    let mut s = Stamp::new(tex, fw / 2.0, fh / 2.0, pw, ph);
    s.radius = 4.0 * k;
    (s.line, s.line_a) = ((0.5 * k).max(1.0), 0.35);
    s.shadow = (4.0 * k, shade, 0.0, 3.0 * k);
    paint(fw as u32, fh as u32, none, |b| s.draw(b), |_, _| 1.0)
}

/// a fan, held from below
fn hand(k: f32, covers: &[Pic]) -> DeckArt {
    let n = covers.len().min(DECK_GAMES);
    let (w, h) = (104.0, 156.0);
    let step = if n > 4 { 5.7 } else { 9.0 };
    let mid = (n - 1) / 2;
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|i| (std::cmp::Reverse(i.abs_diff(mid)), std::cmp::Reverse(*i)));
    let pics = each(&order, |i| cover(&covers[turn_of(*i, mid)], k, w, h, 0.65));
    let cards = order.iter().zip(pics).map(|(i, pic)| {
        let turn = (*i as f32 - (n - 1) as f32 / 2.0) * step;
        let up = if *i == mid { 4.0 } else { 0.0 };
        let y = TOP + R + 6.0 - (R + h / 2.0 + up) - h / 2.0 - ROOM;
        Card {
            pic,
            x: CX - w / 2.0 - ROOM,
            y,
            w: w + 2.0 * ROOM,
            h: h + 2.0 * ROOM,
            turn,
            px: w / 2.0 + ROOM,
            py: TOP + R + 6.0 - y,
            dx: 0.0,
            dy: 0.0,
            dturn: 0.45 * turn,
        }
    });
    DeckArt {
        cards: cards.collect(),
        lip: None,
    }
}

/// How a picture has to be read so that its four corners lie at `q` (from the upper left one, clockwise): x and y as parts of its size.
fn unproject(q: [(f32, f32); 4]) -> impl Fn(f32, f32) -> (f32, f32) {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = q.map(|p| (p.0 as f64, p.1 as f64));
    let (dx1, dx2, sx) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
    let (dy1, dy2, sy) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
    let d = dx1 * dy2 - dx2 * dy1;
    let g = (sx * dy2 - dx2 * sy) / d;
    let h = (dx1 * sy - sx * dy1) / d;
    let (a, b, c) = (x1 - x0 + g * x1, x3 - x0 + h * x3, x0);
    let (e, f, i) = (y1 - y0 + g * y1, y3 - y0 + h * y3, y0);
    // the inverse of [a b c; e f i; g h 1]
    let m = [
        [f - i * h, c * h - b, b * i - c * f],
        [i * g - e, a - c * g, c * e - a * i],
        [e * h - f * g, b * g - a * h, a * f - b * e],
    ];
    move |x, y| {
        let (x, y) = (x as f64, y as f64);
        let p = |r: [f64; 3]| r[0] * x + r[1] * y + r[2];
        let z = p(m[2]);
        ((p(m[0]) / z) as f32, (p(m[1]) / z) as f32)
    }
}

/// turned away from the middle, as on a shelf that bends around
fn shelf(k: f32, covers: &[Pic]) -> DeckArt {
    let n = covers.len().min(DECK_GAMES);
    // (offset, turn, width, height, brightness, whose)
    let one = |s: i32, j: usize| {
        let a = s.unsigned_abs() as usize;
        (
            [0.0, 84.0, 138.0, 180.0][a] * s.signum() as f32,
            [0.0, 42.0, 50.0, 56.0][a],
            [100.0, 88.0, 80.0, 73.0][a],
            [150.0, 132.0, 120.0, 110.0][a],
            [1.0, 0.85, 0.72, 0.62][a],
            j,
        )
    };
    let mut l: Vec<(f32, f32, f32, f32, f32, usize)> = if n == 2 {
        (0..2)
            .map(|j| (112.0 * j as f32 - 56.0, 24.0, 97.0, 146.0, 1.0, j))
            .collect()
    } else {
        let n = if n % 2 == 1 { n } else { n - 1 };
        (0..n)
            .map(|j| {
                let a = j.div_ceil(2) as i32;
                one(if j % 2 == 1 { a } else { -a }, j)
            })
            .collect()
    };
    l.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let pics = each(&l, |(off, turn, w, h, light, j)| {
        let t = turn.to_radians();
        let (hw, f) = (w / 2.0 * t.cos(), 0.24 * t.sin());
        // the inner edge stands further away, the outer one nearer
        let (hl, hr) = if *off == 0.0 {
            (*h, *h)
        } else if *off > 0.0 {
            (h * (1.0 - f), *h)
        } else {
            (*h, h * (1.0 - f))
        };
        let x = CX + off;
        let (bl, br) = (arc(x - hw), arc(x + hw));
        let (x0, y0) = (x - hw - ROOM, (bl - hl).min(br - hr) - ROOM);
        let (cw, ch) = (
            2.0 * (hw + ROOM),
            bl.max(br) - (bl - hl).min(br - hr) + 2.0 * ROOM,
        );
        let q = [
            (x - hw, bl - hl),
            (x + hw, br - hr),
            (x + hw, br),
            (x - hw, bl),
        ]
        .map(|p| ((p.0 - x0) * k, (p.1 - y0) * k));
        let tex = Tex::cut(&covers[*j], (w * k) as u32, (h * k) as u32, false);
        let read = unproject(q);
        let (tw, th) = (*w, *h);
        let shadow = |px: f32, py: f32| {
            let (x, y) = (px / k, py / k - 3.0);
            let u = ((x - ROOM) / (2.0 * hw)).clamp(0.0, 1.0);
            let top = bl - hl + (br - hr - bl + hl) * u - y0;
            let low = bl + (br - bl) * u - y0;
            soft(x, ROOM, ROOM + 2.0 * hw, 4.0) * soft(y, top, low, 4.0)
        };
        let pic = paint(
            (cw * k).round() as u32,
            (ch * k).round() as u32,
            |x, y| {
                let mut p = [0.0; 4];
                over(&mut p, [0.0; 3], 0.55 * shadow(x, y));
                let mut sum = [0.0; 4];
                for (ox, oy) in [
                    (-0.375, -0.125),
                    (0.125, -0.375),
                    (0.375, 0.125),
                    (-0.125, 0.375),
                ] {
                    let (u, v) = read(x + ox, y + oy);
                    let d = round_box((u - 0.5) * tw, (v - 0.5) * th, tw / 2.0, th / 2.0, 2.5);
                    if d > 0.0 {
                        continue;
                    }
                    let mut c = tex.of(u, v);
                    if d > -0.6 {
                        c = mix(c, [1.0; 3], 0.35);
                    }
                    let c = [c[0] * light, c[1] * light, c[2] * light, 1.0];
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s += c / 4.0;
                    }
                }
                for i in 0..4 {
                    p[i] = sum[i] + p[i] * (1.0 - sum[3]);
                }
                p
            },
            |_| {},
            |_, _| 1.0,
        );
        (pic, x0, y0, cw, ch)
    });
    let mut cards = vec![whole(board(k))];
    for ((off, ..), (pic, x, y, w, h)) in l.iter().zip(pics) {
        cards.push(Card {
            pic,
            x,
            y,
            w,
            h,
            turn: 0.0,
            px: w / 2.0,
            py: h / 2.0,
            dx: -0.35 * off,
            dy: arc(CX + 0.65 * off) - arc(CX + off),
            dturn: 0.0,
        });
    }
    DeckArt { cards, lip: None }
}

/// the board of the shelf: a light edge and what is dark below it
fn board(k: f32) -> Pic {
    paint(
        (TILE.0 * k).round() as u32,
        (TILE.1 * k).round() as u32,
        |x, y| {
            let (x, y) = (x / k, y / k - UP);
            let a = arc(x) + 2.0;
            let mut p = [0.0; 4];
            // its light
            over(&mut p, [1.0; 3], 0.75 * soft(y, a - 1.0, a + 1.0, 5.0));
            let dark =
                ((y - a) * k + 0.5).clamp(0.0, 1.0) * ((a + 9.0 - y) * k + 0.5).clamp(0.0, 1.0);
            over(&mut p, rgb(20, 45, 4), 110.0 / 255.0 * dark);
            let line = ((1.0 - (y - a).abs()) * k + 0.5).clamp(0.0, 1.0);
            over(&mut p, [1.0; 3], 210.0 / 255.0 * line);
            p
        },
        |_| {},
        |_, _| 1.0,
    )
}

/// covers side by side on a band that bends away at both ends
fn ribbon(k: f32, covers: &[Pic]) -> Pic {
    const CELL: f32 = 104.0;
    const ROUND: f32 = 235.0;
    const TALL: f32 = 152.0;
    let n = covers.len().min(DECK_GAMES);
    let tex = each(&covers[..n], |p| {
        Tex::cut(p, (100.0 * k) as u32, (TALL * k) as u32, false)
    });
    paint(
        (TILE.0 * k).round() as u32,
        (TILE.1 * k).round() as u32,
        |px, py| {
            let (x, y) = (px / k, py / k - UP);
            let sag = arc(x) - TOP;
            let (top, low) = (TOP - TALL + sag, TOP + sag);
            let mut p = [0.0; 4];
            over(&mut p, [0.0; 3], 0.7 * soft(y - 5.0, top, low, 6.0));
            let inside =
                ((y - top) * k + 0.5).clamp(0.0, 1.0) * ((low - y) * k + 0.5).clamp(0.0, 1.0);
            if inside > 0.0 {
                let mut sum = [0.0; 3];
                // at its ends a point of the screen is several of a cover
                for o in [-0.375, -0.125, 0.125, 0.375] {
                    let th = (((px + o) / k - CX) / ROUND).clamp(-1.0, 1.0).asin();
                    let u = th * ROUND + CELL * 3.5;
                    let cell = (u / CELL).floor();
                    let at = u - cell * CELL - 2.0;
                    let j = (cell as i32 - 3).rem_euclid(n as i32) as usize;
                    let c = if (0.0..100.0).contains(&at) {
                        tex[j].of(at / 100.0, (y - top) / TALL)
                    } else {
                        rgb(8, 16, 2)
                    };
                    let light = 0.45 + 0.55 * th.cos().powf(0.8);
                    for i in 0..3 {
                        sum[i] += c[i] * light / 4.0;
                    }
                }
                over(&mut p, sum, inside);
            }
            for e in [top, low] {
                let on = ((1.0 - (y - e).abs()) * k + 0.5).clamp(0.0, 1.0);
                over(&mut p, rgb(235, 255, 200), 0.92 * on);
            }
            p
        },
        |_| {},
        |_, _| 1.0,
    )
}

/// in a pocket of the tile, out of which they stand
fn pocket(k: f32, covers: &[Pic]) -> DeckArt {
    let n = covers.len().min(6);
    let (w, h) = (138.0, 207.0);
    let mid = (n - 1) / 2;
    let gap = if n > 1 {
        (250.0 / (n - 1) as f32).min(60.0)
    } else {
        0.0
    };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|i| (std::cmp::Reverse(i.abs_diff(mid)), *i));
    let pics = each(&order, |i| cover(&covers[turn_of(*i, mid)], k, w, h, 0.6));
    let mut cards: Vec<Card> = order
        .iter()
        .zip(pics)
        .map(|(i, pic)| {
            let off = (*i as f32 - (n - 1) as f32 / 2.0) * gap;
            let turn = (*i as f32 - (n - 1) as f32 / 2.0) * 5.0;
            let y = arc(CX + off) - h + if *i == mid { 6.0 } else { 18.0 };
            Card {
                pic,
                x: CX + off - w / 2.0 - ROOM,
                y: y - ROOM,
                w: w + 2.0 * ROOM,
                h: h + 2.0 * ROOM,
                turn,
                px: w / 2.0 + ROOM,
                py: h / 2.0 + ROOM,
                dx: -0.45 * off,
                dy: 14.0,
                dturn: 0.45 * turn,
            }
        })
        .collect();
    let line = |f: &(dyn Fn(f32) -> [f32; 4] + Sync)| {
        paint(
            (TILE.0 * k).round() as u32,
            (TILE.1 * k).round() as u32,
            |x, y| f(y / k - UP - arc(x / k)),
            |_| {},
            |_, _| 1.0,
        )
    };
    // it is dark where they go in, ...
    cards.push(whole(line(&|d| {
        let mut p = [0.0; 4];
        over(&mut p, [0.0; 3], 0.9 * soft(d + 1.0, -4.5, 4.5, 5.0));
        p
    })));
    // ... and its edge is light
    let lip = line(&|d| {
        let mut p = [0.0; 4];
        let c = rgb(246, 255, 214);
        over(&mut p, c, 0.92 * soft(d, -0.8, 0.8, 2.0));
        let on = ((0.8 - d.abs()) * k + 0.5).clamp(0.0, 1.0);
        over(&mut p, c, 0.92 * on);
        p
    });
    DeckArt {
        cards,
        lip: Some(lip),
    }
}

#[cfg(test)]
#[path = "collage_tests.rs"]
mod tests;
