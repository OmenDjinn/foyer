//! The draft of the logo editor, made once for every host (Theme API 1.21): where a game's logo lies while the user moves
//! it, how far one press of the D-pad, the right stick, the mouse or a shoulder moves or grows it, and what is written when
//! the page is saved.
//!
//! The NXE logo screen used to keep this in `.slint` (`NxeLogoDraft`, `NxeLogoGeometry`, and the screen's `take`, `shift`,
//! `grow`, `pad`, `save` and the glide). Each function here is that code, in the same order of operations, so the pictures
//! stay as they were. Three details are copied on purpose:
//! - the interpreter works in f64 and keeps property values as `Value::Number` (f64), and a number the host answers (the
//!   places the page reads when it opens) stays f64 too, so a draft holds plain f64s;
//! - `Math.clamp(v, lo, hi)` is `max(lo, min(v, hi))` (so `lo` wins when `lo > hi`), in f64 like `Math.min` and `Math.max`;
//! - `Math.round` and `Math.abs` are run on an f32 by the interpreter (Slint's runtime builtins take f32): [`math_round`] and
//!   [`math_abs`] do the same, so a size on the edge of a hundredth rounds the way it did.
//!
//! The rules do not know whether the page is ready (art and logo are there, the page is on top): the host that calls
//! them checks that first, as the theme's `ready` did, and also has the [`Frame`] and the picture size.
//! SPDX-License-Identifier: GPL-3.0-only

/// The 60-pixel edge every logo picture has around the logo (the app puts it there for its shadow).
pub const EDGE: f64 = 60.0;

/// `Math.round` as the interpreter runs it: on an f32, to an i32 (half away from zero).
pub fn math_round(v: f64) -> f64 {
    f64::from((v as f32).round() as i32)
}

/// `Math.abs` as the interpreter runs it: on an f32.
pub fn math_abs(v: f64) -> f64 {
    f64::from((v as f32).abs())
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    lo.max(v.min(hi))
}

/// The theme's layout of a logo, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// the screen the theme draws on
    pub w: f64,
    /// the screen's height
    pub h: f64,
    /// how far down a logo may reach
    pub room: f64,
    /// where a logo in the usual place (pin 1) starts: its left edge
    pub left: f64,
    /// where a logo in the usual place ends: its bottom
    pub low: f64,
    /// one pixel of the logo's picture at size 1 (without the edge)
    pub unit: f64,
    /// one pixel of the theme's design: the D-pad and the stick move by it
    pub px: f64,
}

/// Where a logo lies. `pin` 1: the usual place. 0: where `x` and `y` say (parts of the screen), held by the point `ax`,
/// `ay` of the logo (0 its left or upper edge, 0.5 its middle, 1 its right or lower edge). `size` 1 is the usual one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// 1 or 0
    pub pin: i32,
    /// the x of the held point, as a part of the screen
    pub x: f64,
    /// the y of the held point
    pub y: f64,
    /// the held point of the logo, from its left edge
    pub ax: f64,
    /// the held point from its upper edge
    pub ay: f64,
    /// times the usual size
    pub size: f64,
}

impl Place {
    /// The usual place of all games.
    pub const USUAL: Place = Place {
        pin: 1,
        x: 0.5,
        y: 0.5,
        ax: 0.5,
        ay: 0.5,
        size: 1.0,
    };
}

/// A logo on the screen, without the edge its shadow needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// left edge
    pub x: f64,
    /// top edge
    pub y: f64,
    /// width
    pub width: f64,
    /// height
    pub height: f64,
    /// the size it has (the one asked for, or less when it would not fit)
    pub scale: f64,
}

/// A place, worked out for a logo picture of `iw` by `ih` pixels. It never leaves the picture it lies on.
pub fn spot(p: Place, iw: i64, ih: i64, f: &Frame) -> Spot {
    let w = ((iw as f64) - 120.0).max(1.0) * f.unit;
    let h = ((ih as f64) - 120.0).max(1.0) * f.unit;
    let s = p.size.min((0.96 * f.w / w).min(0.96 * f.room / h));
    let x = if p.pin == 0 {
        p.x * f.w - w * s * p.ax
    } else {
        f.left
    };
    let y = if p.pin == 0 {
        p.y * f.h - h * s * p.ay
    } else {
        f.low - h * s
    };
    Spot {
        x: clamp(x, 0.0, f.w - w * s),
        y: clamp(y, 0.0, f.room - h * s),
        width: w * s,
        height: h * s,
        scale: s,
    }
}

/// What logos of all sizes line up by when one of them lies here: an edge near the side of the screen, the names or the
/// row, else the middle (across).
pub fn line_x(s: &Spot, f: &Frame) -> f64 {
    if math_abs((s.x + s.width / 2.0) / f.w - 0.5) < 0.02 {
        0.5
    } else if s.x < 0.36 * f.w {
        0.0
    } else if s.x + s.width > 0.9 * f.w {
        1.0
    } else {
        0.5
    }
}

/// The same, down the screen.
pub fn line_y(s: &Spot, f: &Frame) -> f64 {
    if s.y + s.height > f.low - 0.06 * f.h {
        1.0
    } else if s.y < 0.08 * f.h {
        0.0
    } else {
        0.5
    }
}

/// What `save` writes: the game's own place (or forgetting it), then the place of all games.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavePlan {
    /// the game's own place (x, y, size: it is held by its middle); `None`: forget it
    pub own: Option<(f64, f64, f64)>,
    /// the place of all games
    pub all: Place,
}

/// The draft while the page is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draft {
    /// the game has a place of its own
    pub own: bool,
    /// its own place: the middle of the logo, x
    pub x: f64,
    /// its own place: y
    pub y: f64,
    /// its own place: size
    pub size: f64,
    /// the place of all games (as `Place`)
    pub pin: i32,
    /// all games: x
    pub all_x: f64,
    /// all games: y
    pub all_y: f64,
    /// all games: held point across
    pub all_ax: f64,
    /// all games: held point down
    pub all_ay: f64,
    /// all games: size
    pub all_size: f64,
    /// the page edits the place of all games
    pub all: bool,
    /// how long the D-pad is held
    pub held: i32,
    /// what a held D-pad still has to move by (x), over `owed` frames
    pub owed_x: f64,
    /// the same, y
    pub owed_y: f64,
    /// frames of glide left
    pub owed: i32,
}

impl Default for Draft {
    fn default() -> Draft {
        Draft {
            own: false,
            x: 0.0,
            y: 0.0,
            size: 1.0,
            pin: 1,
            all_x: 0.5,
            all_y: 0.5,
            all_ax: 0.5,
            all_ay: 0.5,
            all_size: 1.0,
            all: false,
            held: 0,
            owed_x: 0.0,
            owed_y: 0.0,
            owed: 0,
        }
    }
}

impl Draft {
    /// The page opens: the draft is read from the places (`mine`: the game's own, if `own`; `all`: of all games), and the
    /// page is back on the game, nothing held, nothing owed.
    pub fn open(own: bool, mine: (f64, f64, f64), all: Place) -> Draft {
        Draft {
            own,
            x: mine.0,
            y: mine.1,
            size: mine.2,
            pin: all.pin,
            all_x: all.x,
            all_y: all.y,
            all_ax: all.ax,
            all_ay: all.ay,
            all_size: all.size,
            ..Draft::default()
        }
    }

    /// The place the page shows now: of all games in that mode, or while the game has none of its own; else the game's.
    pub fn now(&self) -> Place {
        if self.all || !self.own {
            Place {
                pin: self.pin,
                x: self.all_x,
                y: self.all_y,
                ax: self.all_ax,
                ay: self.all_ay,
                size: self.all_size,
            }
        } else {
            Place {
                pin: 0,
                x: self.x,
                y: self.y,
                ax: 0.5,
                ay: 0.5,
                size: self.size,
            }
        }
    }

    /// The point all logos line up by, shown on the frame.
    pub fn line(&self) -> (f64, f64) {
        if self.pin != 0 {
            (0.0, 1.0)
        } else {
            (self.all_ax, self.all_ay)
        }
    }

    /// The spot now.
    pub fn shown(&self, iw: i64, ih: i64, f: &Frame) -> Spot {
        spot(self.now(), iw, ih, f)
    }

    /// From here on the game has a place of its own: where the logo is now.
    pub fn take(&mut self, s: &Spot, f: &Frame) {
        self.x = (s.x + s.width / 2.0) / f.w;
        self.y = (s.y + s.height / 2.0) / f.h;
        self.size = s.scale;
        self.own = true;
    }

    /// Moves the logo by `dx`, `dy` (logical pixels).
    pub fn shift(&mut self, dx: f64, dy: f64, iw: i64, ih: i64, f: &Frame) {
        let was = self.shown(iw, ih, f);
        if !self.all {
            self.take(&was, f);
        }
        let s = spot(
            Place {
                pin: 0,
                x: (was.x + was.width / 2.0 + dx) / f.w,
                y: (was.y + was.height / 2.0 + dy) / f.h,
                ax: 0.5,
                ay: 0.5,
                size: was.scale,
            },
            iw,
            ih,
            f,
        );
        if !self.all {
            self.x = (s.x + s.width / 2.0) / f.w;
            self.y = (s.y + s.height / 2.0) / f.h;
            return;
        }
        // the other games' logos are wider, narrower, higher, lower: they line up by what this one's place is near to.
        // Moved along one axis it keeps the other.
        if self.pin != 0 || dx != 0.0 {
            let ax = if self.pin != 0 && dx == 0.0 {
                0.0
            } else {
                line_x(&s, f)
            };
            self.all_x = (s.x + s.width * ax) / f.w;
            self.all_ax = ax;
        }
        if self.pin != 0 || dy != 0.0 {
            let ay = if self.pin != 0 && dy == 0.0 {
                1.0
            } else {
                line_y(&s, f)
            };
            self.all_y = (s.y + s.height * ay) / f.h;
            self.all_ay = ay;
        }
        self.pin = 0;
    }

    /// Bigger or smaller by `by`. True when the size changed (the theme plays its sound then, unless the key repeats).
    pub fn grow(&mut self, by: f64, iw: i64, ih: i64, f: &Frame) -> bool {
        let was = self.shown(iw, ih, f);
        let to = clamp(math_round((was.scale + by) * 100.0) / 100.0, 0.3, 2.0);
        if !self.all {
            self.take(&was, f);
            self.size = to;
        } else {
            self.all_size = to;
        }
        to != was.scale
    }

    /// The D-pad: `dx`, `dy` are -1, 0 or 1. One press moves by 2 px; a held one (`repeating`) moves by more each repeat,
    /// and the rest of it glides over the next 6 frames ([`Draft::glide`]).
    pub fn pad(&mut self, dx: i32, dy: i32, repeating: bool, iw: i64, ih: i64, f: &Frame) {
        if self.owed > 0 {
            let (ox, oy) = (self.owed_x, self.owed_y);
            self.shift(ox, oy, iw, ih, f);
            self.owed = 0;
        }
        if !repeating {
            self.held = 0;
            self.shift(
                f64::from(dx * 2) * f.px,
                f64::from(dy * 2) * f.px,
                iw,
                ih,
                f,
            );
            return;
        }
        self.held = (self.held + 1).min(12);
        self.owed_x = f64::from(dx * (4 + self.held * 4)) * f.px;
        self.owed_y = f64::from(dy * (4 + self.held * 4)) * f.px;
        self.owed = 6;
    }

    /// A held D-pad still has distance to go.
    pub fn gliding(&self) -> bool {
        self.owed > 0
    }

    /// One frame of the glide: an equal part of what is owed.
    pub fn glide(&mut self, iw: i64, ih: i64, f: &Frame) {
        if self.owed <= 0 {
            return;
        }
        let x = self.owed_x / f64::from(self.owed);
        let y = self.owed_y / f64::from(self.owed);
        self.owed_x -= x;
        self.owed_y -= y;
        self.owed -= 1;
        self.shift(x, y, iw, ih, f);
    }

    /// The right stick (-1 to 1 each way): moves by a curve of its distance from the middle, up to 9 px a frame.
    pub fn stick(&mut self, sx: f64, sy: f64, iw: i64, ih: i64, f: &Frame) {
        self.shift(
            sx * math_abs(sx) * 9.0 * f.px,
            sy * math_abs(sy) * 9.0 * f.px,
            iw,
            ih,
            f,
        );
    }

    /// X: the usual place again and size 1 (of all games in that mode, else the game's own place is forgotten).
    pub fn reset(&mut self) {
        self.owed = 0;
        if self.all {
            self.pin = 1;
            self.all_size = 1.0;
        } else {
            self.own = false;
        }
    }

    /// Y: the other place.
    pub fn toggle(&mut self) {
        self.owed = 0;
        self.all = !self.all;
    }

    /// The page closes: back on the game, nothing held, nothing owed (the theme did this as the page went, so the words
    /// and the place it fades out with are the game's).
    pub fn close(&mut self) {
        self.all = false;
        self.held = 0;
        self.owed = 0;
    }

    /// What the page writes when it is saved (in this order).
    pub fn save_plan(&self) -> SavePlan {
        SavePlan {
            own: self.own.then_some((self.x, self.y, self.size)),
            all: Place {
                pin: self.pin,
                x: self.all_x,
                y: self.all_y,
                ax: self.all_ax,
                ay: self.all_ay,
                size: self.all_size,
            },
        }
    }
}

#[cfg(test)]
#[path = "logo_draft_tests.rs"]
mod tests;
