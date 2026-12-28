//! Radial deadzone with hysteresis for the left stick. Pure, no SDL.

use crate::{Dir, PadEvent};

/// Stick threshold to enter a direction (radius, 0..1).
pub const ENTER: f32 = 0.55;
/// Stick threshold to leave it again.
pub const LEAVE: f32 = 0.35;

/// A held direction survives until the other axis is this much larger than the held one.
pub const SWITCH_BIAS: f32 = 1.25;

fn sanitize(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Turns stick positions into `NavPress` / `NavRelease` events.
#[derive(Debug, Clone)]
pub struct StickNav {
    enter: f32,
    leave: f32,
    held: Option<Dir>,
}

impl StickNav {
    /// With the default thresholds [`ENTER`] and [`LEAVE`].
    pub fn new() -> StickNav {
        StickNav::with_thresholds(ENTER, LEAVE)
    }

    /// With custom thresholds (`leave < enter`).
    pub fn with_thresholds(enter: f32, leave: f32) -> StickNav {
        StickNav {
            enter,
            leave: leave.min(enter),
            held: None,
        }
    }

    /// Feed one stick sample (`x` right-positive, `y` DOWN-positive as SDL reports it,
    /// both -1..1). Returns the events caused by the change (a release of the old
    /// direction before the press of a new one), usually empty.
    ///
    /// Rules: inside the radius `enter` nothing starts; once a direction is held it stays
    /// until the radius drops below `leave`; the direction is the dominant axis.
    pub fn update(&mut self, x: f32, y: f32) -> Vec<PadEvent> {
        let (x, y) = (sanitize(x), sanitize(y));
        let mag = (x * x + y * y).sqrt();
        let threshold = if self.held.is_some() {
            self.leave
        } else {
            self.enter
        };
        let want = if mag < threshold {
            None
        } else {
            Some(self.pick(x, y))
        };
        let mut out = Vec::new();
        if want != self.held {
            if let Some(old) = self.held {
                out.push(PadEvent::NavRelease(old));
            }
            if let Some(new) = want {
                out.push(PadEvent::NavPress(new));
            }
            self.held = want;
        }
        out
    }

    /// The direction currently held by the stick, if any.
    pub fn held(&self) -> Option<Dir> {
        self.held
    }

    /// Forget the held direction without emitting anything (pad removed).
    pub fn reset(&mut self) {
        self.held = None;
    }

    /// Dominant axis. A held direction is kept until the other axis is clearly larger
    /// (by [`SWITCH_BIAS`]), so a stick resting near the diagonal does not flicker.
    fn pick(&self, x: f32, y: f32) -> Dir {
        let horizontal = |x: f32| if x > 0.0 { Dir::Right } else { Dir::Left };
        let vertical = |y: f32| if y > 0.0 { Dir::Down } else { Dir::Up };
        let (ax, ay) = (x.abs(), y.abs());
        match self.held {
            Some(Dir::Left | Dir::Right) if ax * SWITCH_BIAS >= ay => horizontal(x),
            Some(Dir::Up | Dir::Down) if ay * SWITCH_BIAS >= ax => vertical(y),
            _ if ax >= ay => horizontal(x),
            _ => vertical(y),
        }
    }
}

impl Default for StickNav {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(d: Dir) -> PadEvent {
        PadEvent::NavPress(d)
    }
    fn rel(d: Dir) -> PadEvent {
        PadEvent::NavRelease(d)
    }

    #[test]
    fn inside_enter_radius_nothing_happens() {
        let mut s = StickNav::new();
        assert!(s.update(0.0, 0.0).is_empty());
        assert!(s.update(0.54, 0.0).is_empty());
        assert!(s.update(0.0, -0.5).is_empty());
        // 0.4 + 0.4 diagonal has radius 0.566, which does enter
        assert_eq!(s.update(0.4, 0.4).len(), 1);
    }

    #[test]
    fn enter_then_hysteresis_then_leave() {
        let mut s = StickNav::new();
        assert_eq!(s.update(0.6, 0.0), vec![press(Dir::Right)]);
        // between leave and enter: still held, no events
        assert!(s.update(0.4, 0.0).is_empty());
        assert!(s.update(0.36, 0.0).is_empty());
        assert_eq!(s.update(0.34, 0.0), vec![rel(Dir::Right)]);
        // after leaving, 0.4 is below enter again
        assert!(s.update(0.4, 0.0).is_empty());
        assert_eq!(s.update(0.56, 0.0), vec![press(Dir::Right)]);
    }

    #[test]
    fn all_four_directions_and_y_is_down_positive() {
        for (x, y, d) in [
            (0.0, -1.0, Dir::Up),
            (0.0, 1.0, Dir::Down),
            (-1.0, 0.0, Dir::Left),
            (1.0, 0.0, Dir::Right),
        ] {
            let mut s = StickNav::new();
            assert_eq!(s.update(x, y), vec![press(d)]);
            assert_eq!(s.held(), Some(d));
            assert_eq!(s.update(0.0, 0.0), vec![rel(d)]);
            assert_eq!(s.held(), None);
        }
    }

    #[test]
    fn dominant_axis_wins_on_entry() {
        let mut s = StickNav::new();
        assert_eq!(s.update(0.7, 0.5), vec![press(Dir::Right)]);
        let mut s = StickNav::new();
        assert_eq!(s.update(0.5, -0.7), vec![press(Dir::Up)]);
    }

    #[test]
    fn switching_direction_releases_before_pressing() {
        let mut s = StickNav::new();
        s.update(1.0, 0.0);
        assert_eq!(s.update(0.0, 1.0), vec![rel(Dir::Right), press(Dir::Down)]);
    }

    #[test]
    fn near_diagonal_does_not_flicker() {
        let mut s = StickNav::new();
        assert_eq!(s.update(0.8, 0.7), vec![press(Dir::Right)]);
        // y now slightly larger than x: bias keeps Right
        assert!(s.update(0.7, 0.8).is_empty());
        assert!(s.update(0.7, 0.85).is_empty());
        // clearly vertical: switches
        assert_eq!(s.update(0.5, 0.9), vec![rel(Dir::Right), press(Dir::Down)]);
    }

    #[test]
    fn bad_input_is_harmless() {
        let mut s = StickNav::new();
        assert!(s.update(f32::NAN, f32::INFINITY).is_empty());
        assert_eq!(s.update(5.0, 0.0), vec![press(Dir::Right)]);
    }

    #[test]
    fn leave_is_clamped_below_enter() {
        let mut s = StickNav::with_thresholds(0.5, 0.9);
        assert_eq!(s.update(0.6, 0.0), vec![press(Dir::Right)]);
        assert_eq!(s.update(0.4, 0.0), vec![rel(Dir::Right)]);
    }

    #[test]
    fn reset_forgets_silently() {
        let mut s = StickNav::new();
        s.update(1.0, 0.0);
        s.reset();
        assert_eq!(s.held(), None);
        assert_eq!(s.update(1.0, 0.0), vec![press(Dir::Right)]);
    }
}
