//! The calendar, without a date crate: the one civil date of a day count that the crates agree on.
//! SPDX-License-Identifier: GPL-3.0-only

/// Year, month (1 to 12) and day (1 to 31) of a day count since 1970-01-01, in the proleptic Gregorian
/// calendar (Howard Hinnant's `civil_from_days`). Days before 1970 are negative.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::civil_from_days;

    #[test]
    fn known_days() {
        for (days, want) in [
            (0, (1970, 1, 1)),
            (11_016, (2000, 2, 29)),
            (47_541, (2100, 3, 1)),
            (20_795, (2026, 12, 8)),
            (-1, (1969, 12, 31)),
            (-25_508, (1900, 3, 1)),
        ] {
            assert_eq!(civil_from_days(days), want, "{days}");
        }
    }

    /// Walking the calendar a day at a time from 1600 to 2400 gives the same dates.
    #[test]
    fn every_day_of_eight_centuries_follows_the_one_before() {
        let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let (mut y, mut m, mut d) = civil_from_days(-135_140); // 1600-01-01
        assert_eq!((y, m, d), (1600, 1, 1));
        for days in -135_140..=156_000 {
            assert_eq!(civil_from_days(days), (y, m, d), "day {days}");
            let len = match m {
                2 if leap(y) => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            if d < len {
                d += 1;
            } else if m < 12 {
                (m, d) = (m + 1, 1);
            } else {
                (y, m, d) = (y + 1, 1, 1);
            }
        }
    }
}
