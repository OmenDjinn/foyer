//! Panic combos (spec 3.11), pure logic so a broken theme cannot swallow them: the app feeds raw
//! pad and keyboard state in before key dispatch.

use std::time::{Duration, Instant};

pub const HOLD: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct PanicTracker {
    since: Option<Instant>,
    fired: bool,
}

impl PanicTracker {
    /// Feed the state of Select and Start; returns true once when both have been held for 3 s.
    pub fn pad(&mut self, select: bool, start: bool, now: Instant) -> bool {
        if !(select && start) {
            self.since = None;
            self.fired = false;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if !self.fired && now.duration_since(since) >= HOLD {
            self.fired = true;
            return true;
        }
        false
    }
}

/// Ctrl+Alt+Shift+F12
pub fn keyboard_combo(ctrl: bool, alt: bool, shift: bool, f12: bool) -> bool {
    ctrl && alt && shift && f12
}

/// Hold B for 1.5 s: back / close the top layer, handled by the host so a theme that forgot Escape
/// cannot trap the user. Returns true once per hold.
#[derive(Default)]
pub struct HoldBack {
    since: Option<Instant>,
    fired: bool,
}

pub const BACK_HOLD: Duration = Duration::from_millis(1500);

impl HoldBack {
    pub fn update(&mut self, b_down: bool, now: Instant) -> bool {
        if !b_down {
            self.since = None;
            self.fired = false;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if !self.fired && now.duration_since(since) >= BACK_HOLD {
            self.fired = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn select_start_hold() {
        let mut t = PanicTracker::default();
        let t0 = Instant::now();
        assert!(!t.pad(true, true, t0));
        assert!(!t.pad(true, true, t0 + Duration::from_millis(2900)));
        assert!(t.pad(true, true, t0 + Duration::from_millis(3000)));
        assert!(
            !t.pad(true, true, t0 + Duration::from_millis(4000)),
            "fires once per hold"
        );
        assert!(!t.pad(true, false, t0 + Duration::from_millis(4100)));
        assert!(
            !t.pad(true, true, t0 + Duration::from_millis(4200)),
            "released resets"
        );
        assert!(t.pad(true, true, t0 + Duration::from_millis(7300)));
    }
    #[test]
    fn keyboard() {
        assert!(keyboard_combo(true, true, true, true));
        assert!(!keyboard_combo(true, true, false, true));
    }
    #[test]
    fn hold_b() {
        let mut h = HoldBack::default();
        let t0 = Instant::now();
        assert!(!h.update(true, t0));
        assert!(h.update(true, t0 + Duration::from_millis(1500)));
        assert!(!h.update(true, t0 + Duration::from_millis(2500)));
    }
}
