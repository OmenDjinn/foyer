// Derived from JoyShockMapper (MIT), see NOTICE.md
//! Sub-pixel carry: whole pixels go out, the fraction stays for the next sample.

#[derive(Clone, Debug, Default)]
pub struct MouseAccum {
    x: f64,
    y: f64,
}

fn take(acc: &mut f64) -> i32 {
    // the epsilon keeps 100 x 0.4 at exactly 40 despite binary rounding; symmetric for negatives
    let whole = (*acc + acc.signum() * 1e-9).trunc();
    *acc -= whole;
    whole as i32
}

impl MouseAccum {
    pub fn new() -> MouseAccum {
        MouseAccum::default()
    }
    /// Adds a movement in pixels, returns the whole pixels to send now.
    pub fn add(&mut self, dx: f32, dy: f32) -> (i32, i32) {
        self.x += f64::from(dx);
        self.y += f64::from(dy);
        (take(&mut self.x), take(&mut self.y))
    }
    pub fn reset(&mut self) {
        *self = MouseAccum::default();
    }
}
