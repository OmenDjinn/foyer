// Derived from JoyShockMapper (MIT), see NOTICE.md
//! Angular rate to a stick vector.

/// `(x, y)` in deg/s to a vector of length 0..=1 (same orientation as the input: x right, y down).
/// `max_dps` gives full deflection; `undeadzone` is the game's inner deadzone: output above the
/// noise floor starts there, so tiny movements are not eaten by the game's own deadzone.
pub fn stick_vector(x: f32, y: f32, max_dps: f32, undeadzone: f32) -> (f32, f32) {
    const FLOOR: f32 = 0.01;
    if max_dps <= 0.0 || !x.is_finite() || !y.is_finite() {
        return (0.0, 0.0);
    }
    let len = (x * x + y * y).sqrt() / max_dps;
    if len <= FLOOR {
        return (0.0, 0.0);
    }
    let u = undeadzone.clamp(0.0, 0.99);
    let s = (u + len.min(1.0) * (1.0 - u)).min(1.0);
    let k = s / len;
    // direction of the input, length s
    (
        (x / max_dps * k).clamp(-1.0, 1.0),
        (y / max_dps * k).clamp(-1.0, 1.0),
    )
}
