//! Local calendar periods (spec 5.2 "Dates").
//!
//! Every date-typed value is a half-open range of unix seconds `[start, end)` in the user's local time
//! zone. A rule value `YYYY`, `YYYY-MM` or `YYYY-MM-DD` and a custom date's stored text both become such
//! a range here; `age_*` bounds are the local midnight `n` calendar days before today. The zone comes
//! from the system zone database (jiff reads `TZ` and `/etc/localtime`), so a daylight-saving day is 23 or
//! 25 hours and a bound never moves with it.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::{Offset, TimeZone};

/// The most days an `age_*` leaf may name (5.2).
pub const AGE_MAX_DAYS: i64 = 36_500;

/// The user's time zone, fixed for the life of a query connection.
#[derive(Clone, Debug)]
pub struct Zone(TimeZone);

impl Zone {
    /// The system zone (read at start). Falls back to UTC when the system has none.
    pub fn system() -> Zone {
        Zone(TimeZone::try_system().unwrap_or(TimeZone::UTC))
    }

    /// A zone of the system database by name (`Europe/Berlin`); `None` when the database has no such zone.
    pub fn named(name: &str) -> Option<Zone> {
        TimeZone::get(name).ok().map(Zone)
    }

    /// A fixed offset from UTC in whole hours (`3` is that many hours ahead of UTC).
    pub fn fixed_hours(h: i8) -> Zone {
        Zone(TimeZone::fixed(Offset::constant(h)))
    }

    /// The local start of a calendar day, as unix seconds. Where a daylight-saving gap swallows local
    /// midnight, the day starts at the first instant after the gap.
    pub fn day_start(&self, d: Date) -> Option<i64> {
        d.to_zoned(self.0.clone())
            .ok()
            .map(|z| z.timestamp().as_second())
    }

    /// The local calendar day of a unix time.
    pub fn date_of(&self, unix: i64) -> Option<Date> {
        Timestamp::from_second(unix)
            .ok()
            .map(|t| t.to_zoned(self.0.clone()).date())
    }

    /// The `[start, end)` of a `YYYY`, `YYYY-MM` or `YYYY-MM-DD` period; `None` for any other text
    /// (the node is then "wrong shape", or the stored value unknown).
    pub fn period(&self, iso: &str) -> Option<(i64, i64)> {
        let (first, next) = parse_period(iso)?;
        Some((self.day_start(first)?, self.day_start(next)?))
    }

    /// `B` of `age_gt` and `age_lt` (5.2): the local midnight `days` calendar days before the local day of
    /// `now`. `None` when `days` is out of range.
    pub fn midnight_days_before(&self, now: i64, days: i64) -> Option<i64> {
        if !(0..=AGE_MAX_DAYS).contains(&days) {
            return None;
        }
        let today = self.date_of(now)?;
        let d = today.checked_sub(jiff::Span::new().days(days)).ok()?;
        self.day_start(d)
    }
}

/// The first day of the period and the first day after it.
fn parse_period(iso: &str) -> Option<(Date, Date)> {
    let b = iso.as_bytes();
    let digits = |r: std::ops::Range<usize>| -> Option<i32> {
        let s = iso.get(r)?;
        if s.bytes().all(|c| c.is_ascii_digit()) {
            s.parse().ok()
        } else {
            None
        }
    };
    let year = digits(0..4)?;
    let y = i16::try_from(year).ok()?;
    match b.len() {
        4 => {
            let first = Date::new(y, 1, 1).ok()?;
            Some((first, Date::new(y.checked_add(1)?, 1, 1).ok()?))
        }
        7 if b[4] == b'-' => {
            let m = i8::try_from(digits(5..7)?).ok()?;
            let first = Date::new(y, m, 1).ok()?;
            Some((first, first.last_of_month().tomorrow().ok()?))
        }
        10 if b[4] == b'-' && b[7] == b'-' => {
            let m = i8::try_from(digits(5..7)?).ok()?;
            let d = i8::try_from(digits(8..10)?).ok()?;
            let first = Date::new(y, m, d).ok()?;
            Some((first, first.tomorrow().ok()?))
        }
        _ => None,
    }
}

/// Is this text one of the three ISO forms of a valid period?
pub fn is_period(iso: &str) -> bool {
    parse_period(iso).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_of_the_three_forms_in_a_fixed_zone() {
        let z = Zone::fixed_hours(3);
        // 2026-11-21 00:00 at UTC+3 is 2026-11-20 21:00 UTC
        let day = z.period("2026-11-21").unwrap();
        assert_eq!(
            day.0,
            1_795_219_200 - 3 * 3600,
            "2026-11-21T00:00Z is 1795219200"
        );
        assert_eq!(day.1 - day.0, 86_400);
        let month = z.period("2026-02").unwrap();
        assert_eq!(month.1 - month.0, 28 * 86_400);
        let year = z.period("2024").unwrap();
        assert_eq!(year.1 - year.0, 366 * 86_400);
        assert_eq!(
            z.period("2026-11-21").unwrap().0,
            z.period("2026-11").unwrap().0 + 20 * 86_400
        );
    }

    #[test]
    fn bad_text_is_no_period() {
        for bad in [
            "",
            "2026-1",
            "2026-13",
            "2026-02-30",
            "26",
            "2026/11/21",
            "2026-11-21T00:00",
            "abcd",
            " 2026",
            "２０２６",
            "-202",
        ] {
            assert!(!is_period(bad), "{bad:?}");
            assert!(Zone::fixed_hours(0).period(bad).is_none());
        }
    }

    #[test]
    fn a_dst_day_has_its_real_length() {
        let z = Zone::named("Europe/Berlin").expect("the system zone database has Europe/Berlin");
        let (s, e) = z.period("2026-10-25").unwrap(); // clocks go back: 25 hours
        assert_eq!(e - s, 25 * 3600);
        let (s, e) = z.period("2026-03-29").unwrap(); // clocks go forward: 23 hours
        assert_eq!(e - s, 23 * 3600);
    }

    #[test]
    fn age_bound_is_a_local_midnight_counted_in_calendar_days() {
        let z = Zone::named("Europe/Berlin").unwrap();
        // 2026-11-10 12:00 local (CET, UTC+1); 30 calendar days before is 2026-10-11 (CEST, UTC+2)
        let now = z.period("2026-11-10").unwrap().0 + 12 * 3600;
        let b = z.midnight_days_before(now, 30).unwrap();
        assert_eq!(b, z.period("2026-10-11").unwrap().0);
        assert_ne!(
            b,
            z.period("2026-11-10").unwrap().0 - 30 * 86_400,
            "not 30 x 24 h"
        );
        assert_eq!(
            z.midnight_days_before(now, 0).unwrap(),
            z.period("2026-11-10").unwrap().0
        );
        assert!(z.midnight_days_before(now, -1).is_none());
        assert!(z.midnight_days_before(now, AGE_MAX_DAYS + 1).is_none());
        assert!(z.midnight_days_before(now, AGE_MAX_DAYS).is_some());
    }
}
