//! Versions of programs that are not ours to number. SPDX-License-Identifier: GPL-3.0-only

use std::cmp::Ordering;

/// pacman's way of comparing versions.
pub fn vercmp(a: &str, b: &str) -> Ordering {
    fn epoch(v: &str) -> (u64, &str) {
        match v.split_once(':') {
            Some((e, rest)) => (e.parse().unwrap_or(0), rest),
            None => (0, v),
        }
    }
    fn runs(v: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = v;
        while let Some(start) = rest.find(|c: char| c.is_ascii_alphanumeric()) {
            rest = &rest[start..];
            let digits = rest.starts_with(|c: char| c.is_ascii_digit());
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() || c.is_ascii_digit() != digits)
                .unwrap_or(rest.len());
            out.push(&rest[..end]);
            rest = &rest[end..];
        }
        out
    }
    fn part(a: &str, b: &str) -> Ordering {
        let (a, b) = (runs(a), runs(b));
        for (x, y) in a.iter().zip(&b) {
            let number = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
            let order = match (number(x), number(y)) {
                (true, true) => {
                    let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                    x.len().cmp(&y.len()).then_with(|| x.cmp(y))
                }
                (false, false) => x.cmp(y),
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        // 1.0 is older than 1.0.1, and newer than 1.0rc
        let letters = |v: &[&str], from: usize| {
            v.get(from)
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()))
        };
        match a.len().cmp(&b.len()) {
            Ordering::Greater if letters(&a, b.len()) => Ordering::Less,
            Ordering::Less if letters(&b, a.len()) => Ordering::Greater,
            order => order,
        }
    }
    let ((ea, a), (eb, b)) = (epoch(a), epoch(b));
    let split = |v: &'_ str| -> (String, Option<String>) {
        match v.rsplit_once('-') {
            Some((v, r)) => (v.to_owned(), Some(r.to_owned())),
            None => (v.to_owned(), None),
        }
    };
    let ((va, ra), (vb, rb)) = (split(a), split(b));
    ea.cmp(&eb)
        .then_with(|| part(&va, &vb))
        .then_with(|| match (ra, rb) {
            (Some(x), Some(y)) => part(&x, &y),
            _ => Ordering::Equal,
        })
}

/// The version of what a build is based on: `6.2.2` of `6.2.2-4`.
pub fn upstream(v: &str) -> &str {
    match v.rsplit_once('-') {
        Some((up, build)) if !up.is_empty() && build.starts_with(|c: char| c.is_ascii_digit()) => {
            up
        }
        _ => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_number_is_no_part_of_what_it_is_based_on() {
        for (v, up) in [
            ("6.2.2-4", "6.2.2"),
            ("6.2.2", "6.2.2"),
            ("1:2.0-1.1", "1:2.0"),
            ("0.3.0-beta", "0.3.0-beta"),
            ("-1", "-1"),
        ] {
            assert_eq!(upstream(v), up);
        }
        assert_eq!(vercmp("6.2.2-5", "6.2.2-4"), Ordering::Greater);
        assert_eq!(vercmp("6.2.10-1", "6.2.9-9"), Ordering::Greater);
        // a build without a number is not older than one with it, as pacman sees it
        assert_eq!(vercmp("6.2.2", "6.2.2"), Ordering::Equal);
    }
}
