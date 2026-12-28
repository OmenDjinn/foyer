//! The one clock the crates read: Unix seconds.
//! SPDX-License-Identifier: GPL-3.0-only
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// The test clock: `LCO_FROZEN_NOW=<unix seconds>` stops [`now`] at that second for the whole run, so
/// "Played 3 days ago" and the clock on screen do not change from day to day (the NXE picture net,
/// tests/nxe-net). Read once. Anything but a whole number above 0 leaves the real clock.
pub const FROZEN_ENV: &str = "LCO_FROZEN_NOW";

/// Unix seconds now (0 when the clock is before 1970), or the frozen second of [`FROZEN_ENV`].
pub fn now() -> i64 {
    if let Some(t) = frozen() {
        return t;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn frozen() -> Option<i64> {
    static FROZEN: OnceLock<Option<i64>> = OnceLock::new();
    *FROZEN.get_or_init(|| {
        let t = parse_frozen(std::env::var(FROZEN_ENV).ok().as_deref());
        if let Some(t) = t {
            // tests/nxe-net/run.sh looks for this exact line to know the freeze took: change both together
            eprintln!("the clock is frozen at {t} ({FROZEN_ENV})");
        }
        t
    })
}

fn parse_frozen(v: Option<&str>) -> Option<i64> {
    v?.trim().parse::<i64>().ok().filter(|t| *t > 0)
}

#[cfg(test)]
mod tests {
    use super::parse_frozen;

    #[test]
    fn only_a_whole_second_above_zero_freezes_the_clock() {
        assert_eq!(parse_frozen(Some("1795210000")), Some(1_795_210_000));
        assert_eq!(parse_frozen(Some(" 1795210000\n")), Some(1_795_210_000));
        for v in [
            None,
            Some(""),
            Some("0"),
            Some("-5"),
            Some("soon"),
            Some("1.5"),
        ] {
            assert_eq!(parse_frozen(v), None, "{v:?}");
        }
    }
}
