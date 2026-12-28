//! Media: the guaranteed tile. A game never has an empty `tile`: when there is no art Rust makes
//! a deterministic generated one (gradient from the game key), so every theme can draw it
//! without a fallback branch.

use super::mirror::MediaSet;
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};

/// Size of a generated tile (about 2:3; the art is cropped to the tile anyway).
pub const TILE_W: u32 = 160;
/// Height of a generated tile.
pub const TILE_H: u32 = 240;
/// Number of distinct generated tiles. A tile is shared between all games that hash to the same
/// variant, so 5000 art-less games cost 192 small images, not 5000.
pub const VARIANTS: u32 = 192;

/// FNV-1a: stable across runs and platforms (unlike `DefaultHasher`).
fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    ]
}

/// The accent colour derived from a key (used for the generated tile and glow).
pub fn accent_of(key: &str) -> Color {
    let h = hash(key);
    let [r, g, b] = hsv((h % 360) as f32, 0.55, 0.95);
    Color::from_rgb_u8(r, g, b)
}

/// Which of the [`VARIANTS`] a key maps to.
pub fn variant_of(key: &str) -> u32 {
    (hash(key) % u64::from(VARIANTS)) as u32
}

/// Raw RGBA bytes of the generated tile for a key (a diagonal two-colour gradient with a soft frame).
#[cfg(any(test, feature = "test-support"))]
pub fn generated_tile_pixels(key: &str) -> SharedPixelBuffer<Rgba8Pixel> {
    variant_pixels(variant_of(key))
}

fn variant_pixels(variant: u32) -> SharedPixelBuffer<Rgba8Pixel> {
    let hue = (variant % 48) as f32 * 7.5;
    let a = hsv(hue, 0.55, 0.62);
    let b = hsv(hue + 40.0 + (variant / 48) as f32 * 13.0, 0.6, 0.28);
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(TILE_W, TILE_H);
    let px = buf.make_mut_slice();
    for y in 0..TILE_H {
        for x in 0..TILE_W {
            let t = ((x as f32 / TILE_W as f32) * 0.35 + (y as f32 / TILE_H as f32) * 0.65)
                .clamp(0.0, 1.0);
            let mut c = [0u8; 3];
            for i in 0..3 {
                c[i] = (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8;
            }
            // a lighter 3 px frame, so a tile is visible against a dark background
            let edge = x < 3 || y < 3 || x >= TILE_W - 3 || y >= TILE_H - 3;
            if edge {
                for v in &mut c {
                    *v = v.saturating_add(40);
                }
            }
            px[(y * TILE_W + x) as usize] = Rgba8Pixel {
                r: c[0],
                g: c[1],
                b: c[2],
                a: 255,
            };
        }
    }
    buf
}

thread_local! {
    static TILES: std::cell::RefCell<Vec<Option<Image>>> = std::cell::RefCell::new(vec![None; VARIANTS as usize]);
}

/// The generated tile as a Slint image, shared between keys of the same variant.
pub fn generated_tile(key: &str) -> Image {
    let v = variant_of(key) as usize;
    TILES.with(|t| {
        t.borrow_mut()[v]
            .get_or_insert_with(|| Image::from_rgba8(variant_pixels(v as u32)))
            .clone()
    })
}

/// Art with a side shorter than this is a placeholder (a 1x1 pixel from a store, a broken
/// download) and counts as not given: stretched to a tile it would be a smear, not art.
pub const MIN_SIDE: u32 = 16;
/// Art with a side longer than this is scaled down (keeping its aspect) before it is kept, so a
/// 8K hero costs the memory of a 2K one.
pub const MAX_SIDE: u32 = 2048;
/// Longest side of the pre-blurred hero copy.
pub const BLUR_SIDE: u32 = 48;

/// Is this art usable (not empty, not a placeholder smaller than [`MIN_SIDE`])?
pub fn usable(img: &Image) -> bool {
    let s = img.size();
    s.width >= MIN_SIDE && s.height >= MIN_SIDE
}

/// Scale an image down so its longer side is at most `max_side` (box average). An image already
/// small enough, or one whose pixels cannot be read (a GPU texture), comes back as it is.
pub fn downscale(img: &Image, max_side: u32) -> Image {
    let s = img.size();
    let longest = s.width.max(s.height);
    if longest <= max_side || max_side == 0 {
        return img.clone();
    }
    let Some(src) = img.to_rgba8() else {
        return img.clone();
    };
    let k = f64::from(max_side) / f64::from(longest);
    let (w, h) = (
        ((f64::from(s.width) * k).round() as u32).max(1),
        ((f64::from(s.height) * k).round() as u32).max(1),
    );
    Image::from_rgba8(box_scale(&src, w, h))
}

pub fn box_scale(
    src: &SharedPixelBuffer<Rgba8Pixel>,
    w: u32,
    h: u32,
) -> SharedPixelBuffer<Rgba8Pixel> {
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let sp = src.as_slice();
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let op = out.make_mut_slice();
    for y in 0..h as usize {
        let (y0, y1) = (
            y * sh / h as usize,
            ((y + 1) * sh / h as usize).max(y * sh / h as usize + 1),
        );
        for x in 0..w as usize {
            let (x0, x1) = (
                x * sw / w as usize,
                ((x + 1) * sw / w as usize).max(x * sw / w as usize + 1),
            );
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for yy in y0..y1.min(sh) {
                for xx in x0..x1.min(sw) {
                    let p = sp[yy * sw + xx];
                    acc[0] += u32::from(p.r);
                    acc[1] += u32::from(p.g);
                    acc[2] += u32::from(p.b);
                    acc[3] += u32::from(p.a);
                    n += 1;
                }
            }
            let n = n.max(1);
            op[y * w as usize + x] = Rgba8Pixel {
                r: (acc[0] / n) as u8,
                g: (acc[1] / n) as u8,
                b: (acc[2] / n) as u8,
                a: (acc[3] / n) as u8,
            };
        }
    }
    out
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    /// How many times `blurred` ran on this thread (tests only).
    pub static BLUR_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A small blurred copy of an image (Slint has no backdrop blur): scaled down to
/// [`BLUR_SIDE`], then two box-blur passes. `None` when the pixels cannot be read.
pub fn blurred(img: &Image) -> Option<Image> {
    #[cfg(any(test, feature = "test-support"))]
    BLUR_RUNS.with(|c| c.set(c.get() + 1));
    let src = img.to_rgba8()?;
    let s = img.size();
    let k = (f64::from(BLUR_SIDE) / f64::from(s.width.max(s.height))).min(1.0);
    let (w, h) = (
        ((f64::from(s.width) * k).round() as u32).max(1),
        ((f64::from(s.height) * k).round() as u32).max(1),
    );
    let mut buf = box_scale(&src, w, h);
    for _ in 0..2 {
        let copy = buf.clone();
        let (cw, ch) = (w as i64, h as i64);
        let px = buf.make_mut_slice();
        for y in 0..ch {
            for x in 0..cw {
                let mut acc = [0u32; 4];
                let mut n = 0u32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (xx, yy) = (x + dx, y + dy);
                        if xx >= 0 && yy >= 0 && xx < cw && yy < ch {
                            let p = copy.as_slice()[(yy * cw + xx) as usize];
                            acc[0] += u32::from(p.r);
                            acc[1] += u32::from(p.g);
                            acc[2] += u32::from(p.b);
                            acc[3] += u32::from(p.a);
                            n += 1;
                        }
                    }
                }
                px[(y * cw + x) as usize] = Rgba8Pixel {
                    r: (acc[0] / n) as u8,
                    g: (acc[1] / n) as u8,
                    b: (acc[2] / n) as u8,
                    a: (acc[3] / n) as u8,
                };
            }
        }
    }
    Some(Image::from_rgba8(buf))
}

/// Does the image have pixels? (An empty `Image::default()` has size 0x0.)
pub fn is_empty(img: &Image) -> bool {
    let s = img.size();
    s.width == 0 || s.height == 0
}

/// Collects the art a game has and produces a `MediaSet` whose `tile` is never empty. The tile
/// choice is: given tile, else cover, else hero, else banner, else the generated one. Art
/// smaller than [`MIN_SIDE`] counts as not given; art larger than [`MAX_SIDE`] is scaled down.
/// A hero (else a cover) without a given blurred copy gets one made here.
#[derive(Default, Clone)]
pub struct MediaBuilder {
    /// explicit tile art
    pub tile: Option<Image>,
    /// box art
    pub cover: Option<Image>,
    /// clear logo
    pub logo: Option<Image>,
    /// 16:9 background
    pub hero: Option<Image>,
    /// pre-blurred hero
    pub hero_blur: Option<Image>,
    /// banner
    pub banner: Option<Image>,
    /// square icon
    pub icon: Option<Image>,
    /// a video snap or trailer exists
    pub has_video: bool,
    /// attribution line
    pub credit: String,
    /// dominant colour of the art, when known
    pub accent: Option<Color>,
}

impl MediaBuilder {
    /// Build the set for `key`. `has-*` flags follow what was really given (an empty image
    /// counts as not given).
    pub fn build(self, key: &str) -> MediaSet {
        self.build_with(key, true)
    }

    /// The same set without the made blurred copy: for list rows, which never draw it and are
    /// rebuilt for every game on each library rebuild. A blurred copy that was given stays.
    pub fn build_row(self, key: &str) -> MediaSet {
        self.build_with(key, false)
    }

    fn build_with(self, key: &str, make_blur: bool) -> MediaSet {
        let real = |o: &Option<Image>| {
            o.as_ref()
                .filter(|i| usable(i))
                .map(|i| downscale(i, MAX_SIDE))
        };
        let (tile, cover, logo, hero, hero_blur, banner, icon) = (
            real(&self.tile),
            real(&self.cover),
            real(&self.logo),
            real(&self.hero),
            self.hero_blur.as_ref().filter(|i| !is_empty(i)).cloned(),
            real(&self.banner),
            real(&self.icon),
        );
        let chosen = tile
            .or_else(|| cover.clone())
            .or_else(|| hero.clone())
            .or_else(|| banner.clone());
        let tile_generated = chosen.is_none();
        let tile_img = chosen.unwrap_or_else(|| generated_tile(key));
        let hero_blur = hero_blur.or_else(|| {
            if make_blur {
                hero.as_ref().or(cover.as_ref()).and_then(blurred)
            } else {
                None
            }
        });
        let cover_aspect = cover
            .as_ref()
            .map(|c| {
                let s = c.size();
                s.width as f32 / s.height as f32
            })
            .unwrap_or(0.0);
        MediaSet {
            tile: tile_img,
            has_cover: cover.is_some(),
            has_logo: logo.is_some(),
            has_hero: hero.is_some(),
            has_banner: banner.is_some(),
            has_icon: icon.is_some(),
            has_hero_blur: hero_blur.is_some(),
            tile_generated,
            cover: cover.unwrap_or_default(),
            logo: logo.unwrap_or_default(),
            hero: hero.unwrap_or_default(),
            hero_blur: hero_blur.unwrap_or_default(),
            banner: banner.unwrap_or_default(),
            icon: icon.unwrap_or_default(),
            cover_aspect,
            accent: self.accent.unwrap_or_default(),
            has_accent: self.accent.is_some(),
            has_video: self.has_video,
            credit: self.credit,
            extra: vec![],
        }
    }
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
