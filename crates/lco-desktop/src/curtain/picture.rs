//! A picture on the curtain: it comes while the screen goes dark, breathes as long as it waits, and goes with the curtain, or
//! to the place where what comes out from under the curtain has the same picture.

use image::RgbaImage;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};

/// It comes a moment after the dark has begun, and takes this long (seconds).
const COMES_AFTER: f32 = 0.12;
const COMES_OVER: f32 = 0.48;
/// One breath (seconds).
const BREATH: f32 = 1.9;
/// How much smaller it is at the beginning.
const SMALLER: f32 = 0.08;
/// In the place it went to it lies for this long (seconds), and is gone after that: what has the same picture there is drawn
/// under it by then.
const RESTS: f32 = 0.06;
const LEAVES: f32 = 0.1;
/// The larger side of a picture as it is kept; none is drawn larger than that.
const LARGEST: u32 = 2048;

/// Where a picture goes when the curtain lifts. The unit is that of a screen 1920 x 1080, as in [`Picture::size`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// how far its middle is from the left edge of the screen
    #[serde(default)]
    pub left: Option<f32>,
    /// or from the right one
    #[serde(default)]
    pub right: Option<f32>,
    /// how far its middle is below that of the screen
    #[serde(default)]
    pub down: f32,
    /// its height there
    pub size: f32,
}

/// A picture on the curtain, in the middle of the screen.
#[derive(Debug, Clone)]
pub struct Picture {
    image: RgbaImage,
    /// its height on a screen 1080 high
    pub size: f32,
    /// how much of it comes and goes while it waits, 0 to 1
    pub breathes: f32,
    /// where it goes when the curtain lifts; nothing: it goes where it stands
    pub to: Option<Place>,
}

/// What of a picture is on the screen at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shown {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// how much of it is there
    pub alpha: u8,
}

/// How the curtain lifts (seconds).
#[derive(Debug, Clone, Copy)]
pub(super) struct Lift {
    /// when it began, counted like [`Moment::since`]
    pub at: f32,
    /// how long it takes
    pub over: f32,
    /// it had covered all before. If not, it is called off: what lies under it is not what the pictures go to
    pub whole: bool,
}

/// Where the curtain is, for its pictures (seconds).
#[derive(Debug, Clone, Copy)]
pub(super) struct Moment {
    /// since it began to come
    pub since: f32,
    pub lifts: Option<Lift>,
    /// nothing moves: the user has turned movement off
    pub still: bool,
}

fn soft(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

/// Begins and ends slower than [`soft`].
fn softer(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * p * (p * (p * 6.0 - 15.0) + 10.0)
}

/// The unit on a screen: a design of 1920 x 1080 fits into it.
fn unit((w, h): (u32, u32)) -> f32 {
    (w as f32 / 1920.0).min(h as f32 / 1080.0)
}

impl Picture {
    /// Read from the bytes of a picture file.
    pub fn read(bytes: &[u8], size: f32) -> Result<Picture, String> {
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        reader.limits(limits);
        let mut image = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
        for p in image.pixels_mut() {
            let a = u16::from(p.0[3]);
            for c in &mut p.0[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
        Ok(Picture {
            image,
            size: size.clamp(1.0, LARGEST as f32),
            breathes: 0.0,
            to: None,
        })
    }

    /// Never larger than it is shown on that screen (`scale`: its pixels for one of its units): drawn one to one it is sharp.
    pub(super) fn fit(&mut self, screen: (u32, u32), scale: f32) {
        let (w, h) = self.image.dimensions();
        let to = (self.size * unit(screen) * scale).round().max(1.0);
        let by = (to / h as f32).min(LARGEST as f32 / w.max(h) as f32);
        if by < 1.0 {
            let side = |n: u32| (n as f32 * by).round().max(1.0) as u32;
            self.image =
                image::imageops::resize(&self.image, side(w), side(h), FilterType::Lanczos3);
        }
    }

    pub(super) fn dimensions(&self) -> (u32, u32) {
        self.image.dimensions()
    }

    /// Its pixels with so much of it there, as the compositor wants them (blue, green, red, alpha, premultiplied). What is lost by
    /// rounding is spread over the neighbours, or a soft light would have rings.
    pub(super) fn write(&self, alpha: u8, out: &mut [u8]) {
        const SPREAD: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        let w = self.image.width().max(1) as usize;
        let rows = self.image.as_raw().chunks_exact(w * 4);
        for (y, (from, to)) in rows.zip(out.chunks_exact_mut(w * 4)).enumerate() {
            let line = &SPREAD[y % 4];
            for (x, (f, t)) in from.chunks_exact(4).zip(to.chunks_exact_mut(4)).enumerate() {
                // the same for all four: no colour is ever above the alpha
                let more = if alpha == 255 {
                    0
                } else {
                    u16::from(line[x % 4]) * 16 + 7
                };
                let of = |c: u8| ((u16::from(c) * u16::from(alpha) + more) / 255) as u8;
                t.copy_from_slice(&[of(f[2]), of(f[1]), of(f[0]), of(f[3])]);
            }
        }
    }

    /// How much of it is there and how large it is while it waits, 1 = as at rest.
    fn waits(&self, t: f32, still: bool) -> (f32, f32) {
        if still {
            return (1.0, 1.0);
        }
        let p = ((t - COMES_AFTER) / COMES_OVER).clamp(0.0, 1.0);
        let turn = (t - COMES_AFTER - COMES_OVER).max(0.0) / BREATH;
        let out = 0.5 * (1.0 - (turn * std::f32::consts::TAU).cos()) * self.breathes;
        let size = 1.0 - SMALLER * (1.0 - p).powi(3);
        (soft(p) * (1.0 - out), size * (1.0 - 0.05 * out))
    }

    /// What of it is on a screen of that size at that moment.
    pub(super) fn shown(&self, screen: (u32, u32), m: Moment) -> Shown {
        let u = unit(screen);
        let (w, h) = (screen.0 as f32, screen.1 as f32);
        let (mut there, size) = self.waits(m.lifts.map_or(m.since, |l| l.at), m.still);
        let (mut x, mut y, mut size) = (w / 2.0, h / 2.0, self.size * u * size);
        if let Some(Lift { at, over, whole }) = m.lifts {
            let gone = m.since - at;
            let p = if over > 0.0 {
                (gone / over).clamp(0.0, 1.0)
            } else {
                1.0
            };
            match self.to.filter(|_| whole) {
                Some(to) => {
                    let e = softer(p);
                    let at = |a: f32, b: f32, e: f32| a + (b - a) * e;
                    let end = match (to.left, to.right) {
                        (Some(l), _) => l * u,
                        (None, Some(r)) => w - r * u,
                        (None, None) => x,
                    };
                    x = at(x, end, e);
                    // (a little behind: it falls into its place)
                    y = at(y, y + to.down * u, softer(p.powf(1.12)));
                    size = at(size, to.size * u, e);
                    // (what it breathes ends on its way: it comes there whole)
                    there += (1.0 - there) * soft(p / 0.6);
                    if over > 0.0 {
                        there *= 1.0 - soft((gone - over - RESTS) / LEAVES);
                    } else {
                        there = 0.0;
                    }
                }
                None => there *= (1.0 - p) * (1.0 - p),
            }
        }
        let (pw, ph) = self.image.dimensions();
        let high = size.round().max(1.0);
        let wide = (size * pw as f32 / ph.max(1) as f32).round().max(1.0);
        Shown {
            x: (x - wide / 2.0).round() as i32,
            y: (y - high / 2.0).round() as i32,
            w: wide as i32,
            h: high as i32,
            alpha: (there.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(w: u32, h: u32, p: [u8; 4]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        RgbaImage::from_pixel(w, h, image::Rgba(p))
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }
    fn picture(size: f32) -> Picture {
        Picture::read(&file(40, 20, [200, 100, 50, 128]), size).unwrap()
    }
    fn at(since: f32) -> Moment {
        Moment {
            since,
            lifts: None,
            still: false,
        }
    }
    const SCREEN: (u32, u32) = (2560, 1440);

    #[test]
    fn it_comes_stands_in_the_middle_and_breathes() {
        let mut p = picture(300.0);
        p.breathes = 0.4;
        assert_eq!(p.shown(SCREEN, at(0.0)).alpha, 0);
        assert_eq!(p.shown(SCREEN, at(COMES_AFTER)).alpha, 0);
        let mut last = 0;
        for i in 0..=20 {
            let a = p
                .shown(SCREEN, at(COMES_AFTER + COMES_OVER * i as f32 / 20.0))
                .alpha;
            assert!(a >= last, "it only gets more");
            last = a;
        }
        let whole = p.shown(SCREEN, at(COMES_AFTER + COMES_OVER));
        assert_eq!(
            whole,
            Shown {
                x: 1280 - 400,
                y: 720 - 200,
                w: 800,
                h: 400,
                alpha: 255
            }
        );
        let out = p.shown(SCREEN, at(COMES_AFTER + COMES_OVER + BREATH / 2.0));
        assert_eq!(out.alpha, 153, "four tenths of it are gone");
        assert!(out.h < 400 && out.x + out.w / 2 == 1280);
        let again = p.shown(SCREEN, at(COMES_AFTER + COMES_OVER + BREATH));
        assert_eq!((again.alpha, again.h), (255, 400));
        // one that does not breathe stands still
        assert_eq!(picture(300.0).shown(SCREEN, at(7.3)), whole);
        // with movement off it is there at once
        let still = Moment {
            still: true,
            ..at(0.0)
        };
        assert_eq!(p.shown(SCREEN, still), whole);
    }

    #[test]
    fn it_goes_where_it_stands_or_to_its_place() {
        let lift = |at: f32, over: f32, whole: bool| Some(Lift { at, over, whole });
        let lifts = |p: f32| Moment {
            since: 3.0 + 0.6 * p,
            lifts: lift(3.0, 0.6, true),
            still: false,
        };
        let stays = picture(300.0);
        let begins = stays.shown(SCREEN, lifts(0.0));
        assert_eq!(begins, stays.shown(SCREEN, at(3.0)), "no jump");
        let half = stays.shown(SCREEN, lifts(0.5));
        assert_eq!(
            (half.x, half.y, half.alpha),
            (begins.x, begins.y, 64),
            "a quarter is left"
        );
        assert_eq!(stays.shown(SCREEN, lifts(1.0)).alpha, 0);

        let mut goes = picture(300.0);
        goes.to = Some(Place {
            left: None,
            right: Some(184.0),
            down: 411.0,
            size: 96.0,
        });
        assert_eq!(goes.shown(SCREEN, lifts(0.0)), begins);
        let end = goes.shown(SCREEN, lifts(1.0));
        // 184 x 4/3 from the right edge, 411 x 4/3 below the middle, 96 x 4/3 high
        assert_eq!((end.x + end.w / 2, end.y + end.h / 2), (2315, 1268));
        assert_eq!((end.h, end.w, end.alpha), (128, 256, 255));
        // it lies there for a moment, and goes there then
        assert_eq!(goes.shown(SCREEN, lifts(1.09)), end);
        let half = goes.shown(SCREEN, lifts(1.18));
        assert_eq!((half.x, half.y), (end.x, end.y));
        assert!((100..160).contains(&half.alpha), "{half:?}");
        assert_eq!(goes.shown(SCREEN, lifts(1.27)).alpha, 0);
        assert_eq!(
            goes.shown(SCREEN, lifts(0.7)).alpha,
            255,
            "whole on its way"
        );
        let way: Vec<i32> = (0..=20)
            .map(|i| goes.shown(SCREEN, lifts(i as f32 / 20.0)).x)
            .collect();
        assert!(way.windows(2).all(|w| w[1] >= w[0]), "{way:?}");
        // from the left edge, and on a screen of another shape: the unit fits the design into it
        goes.to = Some(Place {
            left: Some(100.0),
            right: None,
            down: -200.0,
            size: 50.0,
        });
        let end = goes.shown((1280, 800), lifts(1.0));
        let u = 1280.0 / 1920.0;
        assert!((end.x + end.w / 2 - (100.0 * u) as i32).abs() <= 1);
        assert!((end.y + end.h / 2 - (400.0 - 200.0 * u) as i32).abs() <= 1);
        // lifted at once
        let cut = Moment {
            since: 1.0,
            lifts: lift(1.0, 0.0, true),
            still: true,
        };
        assert_eq!(stays.shown(SCREEN, cut).alpha, 0);
        assert_eq!(goes.shown(SCREEN, cut).alpha, 0);
        // called off while it came: it goes nowhere, and never gets more
        let off = |p: f32| Moment {
            since: 0.3 + 0.2 * p,
            lifts: lift(0.3, 0.2, false),
            still: false,
        };
        let began = goes.shown(SCREEN, off(0.0));
        assert!(began.alpha > 0 && began.alpha < 255, "{began:?}");
        assert_eq!(began, goes.shown(SCREEN, at(0.3)));
        let mut last = began.alpha;
        for i in 1..=10 {
            let s = goes.shown(SCREEN, off(i as f32 / 10.0));
            assert!(s.alpha <= last && (s.x, s.y, s.h) == (began.x, began.y, began.h));
            last = s.alpha;
        }
        assert_eq!(last, 0);
    }

    #[test]
    fn its_pixels_are_premultiplied_and_never_above_their_alpha() {
        let p = picture(20.0);
        let mut out = vec![0; 40 * 20 * 4];
        p.write(255, &mut out);
        // 200, 100, 50 with half of it: blue, green, red, alpha
        assert_eq!(out[..4], [25, 50, 100, 128]);
        for alpha in [0u8, 1, 7, 100, 254] {
            p.write(alpha, &mut out);
            let (mut sum, mut n) = (0u32, 0u32);
            for q in out.chunks_exact(4) {
                assert!(q[..3].iter().all(|c| *c <= q[3]), "{alpha}: {q:?}");
                sum += u32::from(q[2]);
                n += 1;
            }
            // what is lost by rounding is spread, so the mean is right
            let (mean, want) = (sum as f32 / n as f32, 100.0 * f32::from(alpha) / 255.0);
            assert!((mean - want).abs() < 0.6, "{alpha}: {mean} for {want}");
        }
        assert!(Picture::read(b"no picture", 10.0).is_err());
    }

    #[test]
    fn it_is_kept_as_large_as_it_is_shown_and_never_larger() {
        let mut p = picture(9.0);
        p.fit((1920, 1080), 1.0);
        assert_eq!(p.dimensions(), (18, 9));
        // more pixels than units: twice as many, and not more than it has
        let mut p = picture(9.0);
        p.fit((1920, 1080), 2.0);
        assert_eq!(p.dimensions(), (36, 18));
        let mut p = picture(500.0);
        p.fit(SCREEN, 1.0);
        assert_eq!(p.dimensions(), (40, 20));
    }
}
