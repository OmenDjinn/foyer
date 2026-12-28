//! Key-repeat logic with injectable time (400 ms first delay, then 100 ms), so it can be
//! unit tested with mocked time. The UI's Router can use it directly or mirror it with a
//! `slint::Timer`.

use crate::Dir;
use std::time::{Duration, Instant};

/// First delay before repeating starts.
pub const FIRST_DELAY: Duration = Duration::from_millis(400);
/// Interval between repeats.
pub const INTERVAL: Duration = Duration::from_millis(100);

/// Most repeats one `poll` returns, so a long stall cannot flood the UI.
pub const MAX_BURST: usize = 32;

/// Tracks held directions and says when a repeat is due. The most recently pressed
/// direction repeats; releasing it falls back to another still-held one.
#[derive(Debug, Clone)]
pub struct Repeater {
    first: Duration,
    interval: Duration,
    held: Vec<Dir>,
    next_at: Option<Instant>,
}

impl Repeater {
    /// With the default timing.
    pub fn new() -> Repeater {
        Repeater::with_timing(FIRST_DELAY, INTERVAL)
    }

    /// With custom timing.
    pub fn with_timing(first: Duration, interval: Duration) -> Repeater {
        Repeater {
            first,
            interval,
            held: Vec::new(),
            next_at: None,
        }
    }

    /// A direction went down at `now`. The press itself is the caller's to act on; the
    /// first repeat is due at `now + first`.
    pub fn press(&mut self, dir: Dir, now: Instant) {
        self.held.retain(|d| *d != dir);
        self.held.push(dir);
        self.next_at = Some(now + self.first);
    }

    /// A direction went up.
    pub fn release(&mut self, dir: Dir) {
        self.held.retain(|d| *d != dir);
        if self.held.is_empty() {
            self.next_at = None;
        }
        // If the repeating direction was released, the one below it takes over and keeps
        // the current cadence (next_at is left alone).
    }

    /// Repeats that are due at `now`: the direction to repeat, once per elapsed interval
    /// (a long gap between polls returns several entries).
    pub fn poll(&mut self, now: Instant) -> Vec<Dir> {
        let mut out = Vec::new();
        let (Some(dir), Some(mut at)) = (self.held.last().copied(), self.next_at) else {
            return out;
        };
        while at <= now {
            if out.len() == MAX_BURST {
                // Long stall (suspend, debugger): do not flood, resume from now.
                at = now + self.interval;
                break;
            }
            out.push(dir);
            at += self.interval;
        }
        self.next_at = Some(at);
        out
    }

    /// When the next repeat is due, so a timer can sleep until then. `None` if nothing is held.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.next_at
    }

    /// Forget everything held (focus lost, pad removed).
    pub fn clear(&mut self) {
        self.held.clear();
        self.next_at = None;
    }
}

impl Default for Repeater {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn nothing_held_nothing_due() {
        let mut r = Repeater::new();
        let t0 = Instant::now();
        assert!(r.poll(t0 + ms(10_000)).is_empty());
        assert_eq!(r.next_deadline(), None);
    }

    #[test]
    fn first_repeat_at_400_then_every_100() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Down, t0);
        assert_eq!(r.next_deadline(), Some(t0 + ms(400)));
        assert!(r.poll(t0 + ms(399)).is_empty());
        assert_eq!(r.poll(t0 + ms(400)), vec![Dir::Down]);
        assert!(r.poll(t0 + ms(499)).is_empty());
        assert_eq!(r.poll(t0 + ms(500)), vec![Dir::Down]);
        assert_eq!(r.next_deadline(), Some(t0 + ms(600)));
    }

    #[test]
    fn hold_for_750ms_gives_press_plus_four_repeats_when_polled_each_10ms() {
        // press (caller's) + repeats at 400, 500, 600, 700
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Down, t0);
        let mut n = 0;
        for t in (0..=750).step_by(10) {
            n += r.poll(t0 + ms(t)).len();
        }
        assert_eq!(n, 4);
    }

    #[test]
    fn tap_never_repeats() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Up, t0);
        assert!(r.poll(t0 + ms(100)).is_empty());
        r.release(Dir::Up);
        assert!(r.poll(t0 + ms(5_000)).is_empty());
        assert_eq!(r.next_deadline(), None);
    }

    #[test]
    fn late_poll_returns_all_missed_repeats() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Left, t0);
        // due at 400, 500, 600, 700 by t=750
        assert_eq!(r.poll(t0 + ms(750)), vec![Dir::Left; 4]);
        assert_eq!(r.next_deadline(), Some(t0 + ms(800)));
    }

    #[test]
    fn stall_is_capped_and_resumes_from_now() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Left, t0);
        let now = t0 + ms(3_600_000);
        assert_eq!(r.poll(now).len(), MAX_BURST);
        assert_eq!(r.next_deadline(), Some(now + ms(100)));
    }

    #[test]
    fn newest_direction_repeats_and_restarts_the_delay() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Down, t0);
        r.press(Dir::Right, t0 + ms(300));
        assert_eq!(r.next_deadline(), Some(t0 + ms(700)));
        assert!(r.poll(t0 + ms(699)).is_empty());
        assert_eq!(r.poll(t0 + ms(700)), vec![Dir::Right]);
    }

    #[test]
    fn releasing_the_top_falls_back_to_the_one_still_held() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Down, t0);
        r.press(Dir::Right, t0 + ms(100));
        r.release(Dir::Right);
        assert_eq!(r.next_deadline(), Some(t0 + ms(500)));
        assert_eq!(r.poll(t0 + ms(500)), vec![Dir::Down]);
        r.release(Dir::Down);
        assert_eq!(r.next_deadline(), None);
    }

    #[test]
    fn releasing_a_lower_one_changes_nothing() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Down, t0);
        r.press(Dir::Right, t0);
        r.release(Dir::Down);
        assert_eq!(r.poll(t0 + ms(400)), vec![Dir::Right]);
    }

    #[test]
    fn pressing_the_same_direction_twice_does_not_stack() {
        let t0 = Instant::now();
        let mut r = Repeater::new();
        r.press(Dir::Up, t0);
        r.press(Dir::Up, t0 + ms(50));
        r.release(Dir::Up);
        assert_eq!(r.next_deadline(), None);
    }

    #[test]
    fn release_of_unheld_direction_is_harmless() {
        let mut r = Repeater::new();
        r.release(Dir::Up);
        assert_eq!(r.next_deadline(), None);
    }

    #[test]
    fn clear_stops_everything_and_custom_timing_works() {
        let t0 = Instant::now();
        let mut r = Repeater::with_timing(ms(200), ms(50));
        r.press(Dir::Up, t0);
        assert_eq!(r.poll(t0 + ms(300)), vec![Dir::Up, Dir::Up, Dir::Up]);
        r.clear();
        assert!(r.poll(t0 + ms(1000)).is_empty());
        assert_eq!(r.next_deadline(), None);
    }
}
