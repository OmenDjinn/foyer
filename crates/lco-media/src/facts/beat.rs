//! How long a game takes, as players told IGDB. Anybody may send a time there and what comes back is the plain
//! average, so one joke, or one game left running for weeks, makes it thousands of hours. What cannot be is not shown.
//! SPDX-License-Identifier: GPL-3.0-only
use lco_ext::metadata::GameMeta;

/// from the quickest way through a game to the most thorough
const FIELDS: [&str; 3] = ["hltb_main", "hltb_plus", "hltb_complete"];
/// Different people tell of each, so a quicker way may come out this much longer than a more thorough one.
const SLACK: f64 = 1.5;
/// A more thorough way takes at most this many times the one before it (of the games many told of: 6 times).
const LEAP: f64 = 8.0;
/// Hours somebody can play in a day, at the most.
const A_DAY: f64 = 16.0;
/// Hours that are believed of a new game too: it may have been out elsewhere, or not finished, for long.
const NEW: f64 = 200.0;

/// The times (in seconds) that can be true of a game that is out for so many days.
fn possible(mut t: [Option<f64>; 3], days: Option<i64>) -> [Option<f64>; 3] {
    if let Some(d) = days.filter(|d| *d >= 0) {
        let most = (A_DAY * (d + 1) as f64).max(NEW) * 3600.0;
        t = t.map(|s| s.filter(|s| *s <= most));
    }
    // far too long is the usual mistake: the shorter of two that do not fit is believed
    for i in [1, 0] {
        let least = t[i + 1..].iter().flatten().copied().reduce(f64::min);
        t[i] = t[i].filter(|s| least.is_none_or(|l| *s <= l * SLACK));
    }
    for i in [1, 2] {
        let before = t[..i].iter().flatten().copied().next_back();
        t[i] = t[i].filter(|s| before.is_none_or(|b| *s <= b * LEAP));
    }
    t
}

/// Days since 1970 of "2026-11-19", "2026-11" or "2026": the first day it can mean.
fn day(date: &str) -> Option<i64> {
    let mut l = date.split('-').map(|n| n.parse::<i64>().ok());
    let y = l.next()??;
    let m = l.next().map_or(Some(1), |m| m)?;
    let d = l.next().map_or(Some(1), |d| d)?;
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // the way back of lco_base::civil_from_days
    let y = y - i64::from(m <= 2);
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// Takes out the times of IGDB that cannot be. The user's own and those of an extension stay as they are.
pub fn believe(m: &mut GameMeta, now: i64) {
    let ours = |f: &str| {
        let f = m.fields.get(f)?;
        (f.source == "igdb" && !f.user_override).then(|| f.value.as_f64())?
    };
    let told = FIELDS.map(ours);
    let days = m
        .fields
        .get("release_date")
        .and_then(|f| day(f.value.as_str()?))
        .map(|d| now.div_euclid(86_400) - d);
    for ((f, t), kept) in FIELDS.iter().zip(told).zip(possible(told, days)) {
        if t.is_some() && kept.is_none() {
            m.fields.remove(*f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// in hours, 0 = not told
    fn left(t: [f64; 3], days: i64) -> [f64; 3] {
        let s = t.map(|h| (h > 0.0).then_some(h * 3600.0));
        possible(s, Some(days)).map(|s| s.map_or(0.0, |s| s / 3600.0))
    }

    #[test]
    fn times_that_cannot_be_are_left_out() {
        for (told, days, want) in [
            // Grand Theft Auto VI five weeks after it came out, and years later
            ([837.0, 3678.0, 180.0], 35, [0.0, 0.0, 180.0]),
            ([837.0, 3678.0, 180.0], 3000, [0.0, 0.0, 180.0]),
            // nobody can have played it for so long yet
            ([837.0, 3678.0, 4000.0], 35, [0.0; 3]),
            // Counter-Strike, Fortnite, Terraria
            ([9.0, 15.0, 761.0], 9000, [9.0, 15.0, 0.0]),
            ([3839.0, 298.0, 12524.0], 3000, [0.0, 298.0, 0.0]),
            ([25.0, 67.0, 770.0], 5000, [25.0, 67.0, 0.0]),
            ([16.5, 5.0, 0.0], 1000, [0.0, 5.0, 0.0]),
        ] {
            assert_eq!(left(told, days), want, "{told:?}");
        }
    }

    #[test]
    fn times_that_can_be_stay() {
        for (told, days) in [
            // Bloodborne, Cyberpunk 2077, The Witcher 3
            ([24.3, 36.8, 55.3], 4000),
            ([32.8, 72.7, 129.2], 2000),
            ([37.6, 71.9, 161.8], 4000),
            // few told of Broforce: a little out of order
            ([5.2, 10.7, 9.0], 4000),
            // Ready or Not: much to do after the story
            ([14.5, 30.8, 186.0], 1000),
            // new here, played elsewhere for years; not out at all
            ([19.0, 25.0, 40.0], 0),
            ([19.0, 25.0, 40.0], -30),
            ([0.0, 100.0, 0.0], 3000),
            ([0.0; 3], 10),
        ] {
            assert_eq!(left(told, days), told, "{told:?}");
        }
        let t = [None, Some(9e9), None];
        assert_eq!(possible(t, None), t);
    }

    #[test]
    fn a_date_is_its_day() {
        for n in (-200_000..200_000).step_by(37) {
            let (y, m, d) = lco_base::civil_from_days(n);
            assert_eq!(day(&format!("{y:04}-{m:02}-{d:02}")), Some(n));
        }
        assert_eq!(day("2026"), day("2026-01-01"));
        assert_eq!(day("2026-11"), day("2026-11-01"));
        for t in ["", "soon", "2026-13-01", "2026-01-x", "0-1-1"] {
            assert_eq!(day(t), None, "{t}");
        }
    }
}
