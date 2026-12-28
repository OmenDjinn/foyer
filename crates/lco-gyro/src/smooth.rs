// Derived from JoyShockMapper (MIT), see NOTICE.md (idea: soft tiered smoothing)
//! Time-window average with a soft cutoff: slow motion is averaged, fast motion passes untouched.

use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct Smoother {
    win: VecDeque<(f32, f32, f32)>, // x, y, dt
    sum_x: f64,
    sum_y: f64,
    sum_t: f64,
}

impl Smoother {
    pub fn new() -> Smoother {
        Smoother::default()
    }
    pub fn reset(&mut self) {
        *self = Smoother::default();
    }
    /// `window_s` <= 0 passes the rate through. Rates (deg/s) of magnitude >= `cutoff` are not smoothed,
    /// below `cutoff / 2` fully smoothed, in between blended.
    pub fn push(&mut self, x: f32, y: f32, dt: f32, window_s: f32, cutoff: f32) -> (f32, f32) {
        if window_s <= 0.0 {
            self.reset();
            return (x, y);
        }
        self.win.push_back((x, y, dt));
        self.sum_x += f64::from(x * dt);
        self.sum_y += f64::from(y * dt);
        self.sum_t += f64::from(dt);
        while self.win.len() > 1 && self.sum_t - f64::from(self.win[0].2) >= f64::from(window_s) {
            let (ox, oy, ot) = self.win.pop_front().unwrap_or_default();
            self.sum_x -= f64::from(ox * ot);
            self.sum_y -= f64::from(oy * ot);
            self.sum_t -= f64::from(ot);
        }
        let (ax, ay) = (
            (self.sum_x / self.sum_t) as f32,
            (self.sum_y / self.sum_t) as f32,
        );
        let mag = (x * x + y * y).sqrt();
        let direct = if cutoff <= 0.0 {
            1.0
        } else {
            ((mag - cutoff * 0.5) / (cutoff * 0.5)).clamp(0.0, 1.0)
        };
        (ax + (x - ax) * direct, ay + (y - ay) * direct)
    }
}
