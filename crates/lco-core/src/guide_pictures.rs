//! The pictures of the guide, each exactly as large as the theme draws it (Theme API 1.49, the table `[overlay.pictures]` of its
//! theme.toml).
//!
//! The overlay over a game draws without the graphics card, and its renderer copies pixels without a filter: a picture that is drawn at
//! another size than its own gets steps along every edge. So a theme says how large it draws each kind, and the hosts make them so:
//! once, on a worker, kept as files ([`Store`]). The console makes them ahead of time, and the overlay what is missing then (its screen
//! may be another one). Both find the same file for the same picture and size.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use image::imageops::{self, FilterType};
use image::{DynamicImage, RgbImage, RgbaImage};

use crate::{captures, guide};

/// Width and height in pixels.
pub type Size = (u32, u32);

/// `[overlay] round_notice` (1.60): the renderer over a game cuts no circles, so such a picture comes as one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Round {
    /// as they are
    #[default]
    No,
    /// "people": of those about a friend
    People,
    /// "all"
    All,
}

impl Round {
    fn named(word: Option<&str>) -> Round {
        match word {
            Some("people") => Round::People,
            Some("all") => Round::All,
            _ => Round::No,
        }
    }

    /// Is the picture of a notice of this kind (`ToastItem.kind`) a circle?
    pub fn is(self, kind: &str) -> bool {
        use crate::friend_notes::{FRIEND, MESSAGE};
        self == Round::All || (self == Round::People && matches!(kind, FRIEND | MESSAGE))
    }
}

/// How large a theme's guide draws its pictures. A kind the theme does not name comes in the size the host has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sizes {
    /// `card`: `GuideCard.picture`.
    pub card: Option<Size>,
    /// `wide`: `GuideCard.wide`.
    pub wide: Option<Size>,
    /// `tile`: the games of the lists and the one that runs (`Game.tile`, `RunningInfo.tile`).
    pub tile: Option<Size>,
    /// `cover`: the games of the lists once more, for large tiles (`Game.cover`). Without it that is the small one, or the upright cover
    /// as it is: see [`Sizes::upright`].
    pub cover: Option<Size>,
    /// `capture`: `CaptureItem.thumb`.
    pub capture: Option<Size>,
    /// `ask`: the game's picture beside the question whether to quit it.
    pub ask: Option<Size>,
    /// `notice`: `ToastItem.picture`.
    pub notice: Option<Size>,
    /// 1.53, `foot`: `GuideMenu.foot`: its wide picture; the square one is as high.
    pub foot: Option<Size>,
    /// 1.60, `face`: the picture of a friend (`Friend.picture`).
    pub face: Option<Size>,
    /// 1.60, `[friends] round`: it comes as a circle, for a theme that draws people so (the renderer over a game cuts no circles).
    pub round_faces: bool,
    /// 1.60, `[overlay] round_notice`: which notices over a game have a round picture.
    pub round_notices: Round,
    /// 1.50: the covers of the games are squares in this theme (`[covers] shape`), here as on its pages: see [`Sizes::game`].
    pub squares: bool,
}

/// The theme wants the covers of the games as squares (1.50, `[covers] shape = "square"` in its theme.toml).
pub fn square_covers(theme: &toml::Table) -> bool {
    let shape = theme.get("covers").and_then(|v| v.get("shape"));
    shape.and_then(|v| v.as_str()) == Some("square")
}

impl Sizes {
    /// From the `[overlay]` table of a theme.toml, in pixels of the theme's design. What is no size there counts as not named.
    pub fn of(overlay: &toml::Table) -> Sizes {
        let l = overlay.get("pictures").and_then(|v| v.as_table());
        let size = |k: &str| size_of(l?.get(k)?);
        Sizes {
            card: size("card"),
            wide: size("wide"),
            tile: size("tile"),
            cover: size("cover"),
            capture: size("capture"),
            ask: size("ask"),
            notice: size("notice"),
            foot: size("foot"),
            face: size("face"),
            round_faces: false,
            round_notices: Round::named(overlay.get("round_notice").and_then(|v| v.as_str())),
            squares: false,
        }
    }

    /// From a whole theme.toml.
    pub fn of_theme(theme: &toml::Table) -> Sizes {
        let none = toml::Table::new();
        let overlay = theme.get("overlay").and_then(|v| v.as_table());
        Sizes {
            squares: square_covers(theme),
            round_faces: theme
                .get("friends")
                .and_then(|v| v.get("round"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            ..Sizes::of(overlay.unwrap_or(&none))
        }
    }

    /// What is made of a game's cover (or of the picture of a notice, which may be one) for a place of this size.
    pub fn game(&self, (w, h): Size) -> Shape {
        if self.squares {
            Shape::Whole(w, h)
        } else {
            Shape::Fill(w, h)
        }
    }

    /// `Game.cover` is the upright cover over a game as it is on the theme's pages: it shows no squares there, and does not ask for one
    /// here (a `cover` that is hardly higher than wide is made of the square cover).
    pub fn upright(&self) -> bool {
        !self.squares
            && self
                .cover
                .is_none_or(|(w, h)| f64::from(w) < TALLER * f64::from(h))
    }

    /// In pixels of a window where one pixel of the design is `px` large.
    pub fn at(self, px: f32) -> Sizes {
        let size = |s: Option<Size>| s.map(|s| size_at(s, px));
        Sizes {
            card: size(self.card),
            wide: size(self.wide),
            tile: size(self.tile),
            cover: size(self.cover),
            capture: size(self.capture),
            ask: size(self.ask),
            notice: size(self.notice),
            foot: size(self.foot),
            face: size(self.face),
            round_faces: self.round_faces,
            round_notices: self.round_notices,
            squares: self.squares,
        }
    }
}

/// `[width, height]` of a theme.toml, in pixels of its design; `None` for what is no size.
pub fn size_of(v: &toml::Value) -> Option<Size> {
    let a = v.as_array()?;
    let n = |i: usize| {
        let n = a.get(i)?.as_integer()?;
        (8..=4096).contains(&n).then_some(n as u32)
    };
    (a.len() == 2).then_some((n(0)?, n(1)?))
}

/// A size of the design in a window where one pixel of the design is `px` large.
pub fn size_at((w, h): Size, px: f32) -> Size {
    let one = |n: u32| ((n as f32 * px).round() as u32).clamp(1, 8192);
    (one(w), one(h))
}

/// The longest side of a card's picture for a theme that does not say how large it draws it.
const MOST: u32 = 512;

/// What is made of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Exactly so large: what does not fit is cut off.
    Fill(u32, u32),
    /// All of it, at most so large; never larger than it is.
    Fit(u32, u32),
    /// Exactly so large. Of a picture that is taller than that nothing is cut off: it stands on itself, out of focus and darker. Any
    /// other one is as with `Fill`.
    Whole(u32, u32),
}

impl Shape {
    /// The shape of a card's picture: the size the theme draws it at, else a small copy of all of it.
    pub fn of(size: Option<Size>) -> Shape {
        size.map_or(Shape::Fit(MOST, MOST), |(w, h)| Shape::Fill(w, h))
    }
}

/// How much of what is cut off a tall picture is cut off its top: a cover has its subject above its middle.
const FROM_TOP: u32 = 5;
/// A picture that is hardly taller than its place is cut after all: beside it there would only be two thin lines.
const TALLER: f64 = 0.92;
/// How bright the picture under a [`Shape::Whole`] is, of 100.
const UNDER: u16 = 50;
/// The most the made pictures may take on the disk (the folder is in memory); then the oldest go.
const ROOM: u64 = 16 * 1024 * 1024;

/// The folder of the made pictures.
#[derive(Debug, Clone)]
pub struct Store(PathBuf);

impl Default for Store {
    /// The one both hosts of the guide use.
    fn default() -> Self {
        Store(guide::thumbs_dir().join("made"))
    }
}

impl Store {
    /// In this folder (it is made when it is needed).
    pub fn new(dir: PathBuf) -> Store {
        Store(dir)
    }

    /// Where the made picture of a source is, or will be. The name goes by the source as it is now: one that was changed is made anew.
    pub fn place(&self, src: &Path, shape: Shape) -> Option<PathBuf> {
        let m = std::fs::metadata(src).ok().filter(|m| m.is_file())?;
        let mut h = DefaultHasher::new();
        (src, m.len(), m.modified().ok(), shape).hash(&mut h);
        Some(self.0.join(format!("{:016x}.jpg", h.finish())))
    }

    /// The made picture, when it is there.
    pub fn there(&self, src: &Path, shape: Shape) -> Option<PathBuf> {
        self.place(src, shape).filter(|p| p.is_file())
    }

    /// The made picture; it is made when it is not there. For a worker: a large source takes a tenth of a second, a clip longer.
    pub fn make(&self, src: &Path, shape: Shape) -> Option<PathBuf> {
        self.make_from(src, src, shape)
    }

    /// The made picture that stands for the file `of`, drawn from another file, `src`: where `of` is a small copy of it.
    pub fn make_from(&self, of: &Path, src: &Path, shape: Shape) -> Option<PathBuf> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let out = self.place(of, shape)?;
        if out.is_file() {
            return Some(out);
        }
        std::fs::create_dir_all(&self.0).ok()?;
        // two workers may make the same one: each writes its own file, the last one stays
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let part = self.0.join(format!("{}-{n}.part", std::process::id()));
        let made = write(src, shape, &part)
            .and_then(|()| std::fs::rename(&part, &out).map_err(|e| e.to_string()));
        if let Err(e) = made {
            tracing::debug!("no picture of {}: {e}", src.display());
            let _ = std::fs::remove_file(&part);
            return None;
        }
        Some(out)
    }

    /// Where the small copy of a logo is, or will be: a png, a jpeg has no holes.
    pub fn logo_place(&self, src: &Path, (w, h): Size) -> Option<PathBuf> {
        let p = self.place(src, Shape::Fit(w, h))?;
        Some(p.with_extension("png"))
    }

    /// The small copy of a logo, made when it is not there. `draw` gives the logo of `src` with its colours weighed by
    /// their opacity. For a worker.
    pub fn make_logo(
        &self,
        src: &Path,
        size: Size,
        draw: impl FnOnce() -> Result<RgbaImage, String>,
    ) -> Option<PathBuf> {
        let out = self.logo_place(src, size)?;
        if out.is_file() {
            return Some(out);
        }
        std::fs::create_dir_all(&self.0).ok()?;
        let part = self.0.join(format!("{}-logo.part", std::process::id()));
        let made = draw().and_then(|img| {
            small_logo(img, size)
                .save_with_format(&part, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            std::fs::rename(&part, &out).map_err(|e| e.to_string())
        });
        if let Err(e) = made {
            tracing::debug!("no logo of {}: {e}", src.display());
            let _ = std::fs::remove_file(&part);
            return None;
        }
        self.tidy();
        Some(out)
    }

    /// The oldest go when they take too much room. They are made again when somebody wants them.
    pub fn tidy(&self) {
        self.tidy_to(ROOM);
    }

    fn tidy_to(&self, room: u64) {
        let Ok(l) = std::fs::read_dir(&self.0) else {
            return;
        };
        let mut l: Vec<_> = l
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok().filter(|m| m.is_file())?;
                Some((m.modified().ok()?, m.len(), e.path()))
            })
            .collect();
        let mut all: u64 = l.iter().map(|f| f.1).sum();
        if all <= room {
            return;
        }
        l.sort();
        for (_, len, p) in l {
            if all <= room / 2 {
                break;
            }
            if std::fs::remove_file(p).is_ok() {
                all -= len;
            }
        }
    }
}

/// A logo at most so large, never larger than it is. It comes with its colours weighed by their opacity (so that the
/// unseen ones do not come in when it is made smaller) and leaves as a picture file wants it, not weighed.
pub fn small_logo(img: RgbaImage, (most_w, most_h): Size) -> RgbaImage {
    let (w, h) = img.dimensions();
    let k = (f64::from(most_w) / f64::from(w)).min(f64::from(most_h) / f64::from(h));
    let mut out = if k < 1.0 {
        let part = |a: u32, most: u32| ((f64::from(a) * k).round() as u32).clamp(1, most);
        imageops::resize(
            &img,
            part(w, most_w),
            part(h, most_h),
            FilterType::CatmullRom,
        )
    } else {
        img
    };
    for p in out.pixels_mut() {
        let a = u32::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = (u32::from(*c) * 255 + a / 2)
                .checked_div(a)
                .map_or(0, |v| v.min(255) as u8);
        }
    }
    out
}

/// The picture itself, nothing kept (a preview). Not for clips.
pub fn draw(src: &Path, shape: Shape) -> Result<RgbImage, String> {
    // by what is in it, not by its name: covers from the net are not always what they say
    let mut r = image::ImageReader::open(src)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?;
    let mut l = image::Limits::default();
    // (a screenshot of three wide screens side by side has more than 8192; `max_alloc` is what bounds the memory)
    l.max_image_width = Some(16384);
    l.max_image_height = Some(16384);
    l.max_alloc = Some(256 << 20);
    r.limits(l);
    Ok(cut(r.decode().map_err(|e| e.to_string())?, shape))
}

/// What lies in the largest circle in the middle of a picture, its edge smooth.
pub fn circle(i: &RgbImage) -> RgbaImage {
    let (w, h) = i.dimensions();
    let (mx, my) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
    let r = mx.min(my);
    RgbaImage::from_fn(w, h, |x, y| {
        let [cr, cg, cb] = i.get_pixel(x, y).0;
        let from = (f64::from(x) + 0.5 - mx).hypot(f64::from(y) + 0.5 - my);
        let a = (r - from + 0.5).clamp(0.0, 1.0) * 255.0;
        image::Rgba([cr, cg, cb, a.round() as u8])
    })
}

/// The picture of a file as a jpeg in the file `to`; of a clip the one that stands for it.
pub(crate) fn write(src: &Path, shape: Shape, to: &Path) -> Result<(), String> {
    if captures::is_clip(src) {
        still(src, shape, to)
    } else {
        picture(src, shape, to)
    }
}

fn picture(src: &Path, shape: Shape, to: &Path) -> Result<(), String> {
    let img = draw(src, shape)?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(to).map_err(|e| e.to_string())?);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 91)
        .encode_image(&img)
        .map_err(|e| e.to_string())?;
    std::io::Write::flush(&mut f).map_err(|e| e.to_string())
}

/// The picture a clip's thumbnail shows, too.
fn still(src: &Path, shape: Shape, to: &Path) -> Result<(), String> {
    let filter = match shape {
        // (no clip is taller than its place)
        Shape::Fill(w, h) | Shape::Whole(w, h) => format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase:flags=lanczos,crop={w}:{h}:(iw-ow)/2:(ih-oh)/{FROM_TOP}"
        ),
        Shape::Fit(w, h) => {
            format!("scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos")
        }
    };
    let len = captures::duration(src).ok_or("no duration")?;
    captures::still_of_clip(src, len, &filter, 2, to)
}

/// The picture in this shape.
pub fn cut(img: DynamicImage, shape: Shape) -> RgbImage {
    let img = if img.color().has_alpha() {
        // (a jpeg has no holes: what shines through is black)
        let img = img.into_rgba8();
        RgbImage::from_fn(img.width(), img.height(), |x, y| {
            let [r, g, b, a] = img.get_pixel(x, y).0;
            image::Rgb([r, g, b].map(|c| (c as u16 * a as u16 / 255) as u8))
        })
    } else {
        img.into_rgb8()
    };
    let (w, h) = img.dimensions();
    let part = |a: u32, k: f64, most: u32| ((a as f64 * k).round() as u32).clamp(1, most);
    let fill = |to_w: u32, to_h: u32, how: FilterType| {
        let k = (w as f64 / to_w as f64).min(h as f64 / to_h as f64);
        let (cw, ch) = (part(to_w, k, w), part(to_h, k, h));
        let seen = imageops::crop_imm(&img, (w - cw) / 2, (h - ch) / FROM_TOP, cw, ch);
        imageops::resize(&*seen, to_w, to_h, how)
    };
    match shape {
        Shape::Whole(to_w, to_h) if (w as f64 / h as f64) < TALLER * to_w as f64 / to_h as f64 => {
            // a small copy is out of focus by itself once it is large again
            let small = |n: u32| (n * 40 / to_w.max(to_h)).max(1);
            let under = fill(small(to_w), small(to_h), FilterType::Triangle);
            let under = imageops::fast_blur(&under, 2.5);
            let mut out = imageops::resize(&under, to_w, to_h, FilterType::CatmullRom);
            for c in out.iter_mut() {
                *c = (*c as u16 * UNDER / 100) as u8;
            }
            let own = part(w, to_h as f64 / h as f64, to_w);
            let over = imageops::resize(&img, own, to_h, FilterType::CatmullRom);
            imageops::replace(&mut out, &over, i64::from((to_w - own) / 2), 0);
            out
        }
        Shape::Fill(to_w, to_h) | Shape::Whole(to_w, to_h) => {
            fill(to_w, to_h, FilterType::CatmullRom)
        }
        Shape::Fit(most_w, most_h) => {
            let k = (most_w as f64 / w as f64).min(most_h as f64 / h as f64);
            if k >= 1.0 {
                return img;
            }
            let (to_w, to_h) = (part(w, k, most_w), part(h, k, most_h));
            imageops::resize(&img, to_w, to_h, FilterType::CatmullRom)
        }
    }
}

#[cfg(test)]
#[path = "guide_pictures_tests.rs"]
mod tests;
