//! The natural sort order (the body of the `LCO_NAT` collation, spec 5.4).

use std::cmp::Ordering;
use std::iter::Peekable;

use crate::fold::fold;

/// Natural, casefolded order: digit runs compare as numbers, so `Game 2` sorts before `Game 10`, the same
/// idea as Lutris's sidebar key. A total order: `natural_cmp(a, b)` is `Equal` only when the two strings
/// are the same text, so a sort that uses it is stable and needs no tie-break for equal-looking names.
///
/// How two names compare:
/// 1. Both are folded ([`fold`], D44), so case and Unicode form do not count (`halo 2` and `HALO 2` are
///    neighbours, an NFD `Café` sits with the NFC one).
/// 2. The folded texts are read from the left. Where both have a run of ASCII digits (full-width digits
///    count too: the fold turns them into ASCII), the runs compare by value, at any length (no overflow;
///    `007` equals `7` at this step). Any other character compares by its code point, and so does a digit
///    against a non-digit, as in Lutris's key (`get_natural_sort_key` in `L/util/strings.py`: digit runs
///    padded to 16 places, the rest case-folded, compared by code point). A name that is the start of the
///    other comes first.
/// 3. Two names that are still equal (they differ only in case, Unicode form or leading zeros) compare by
///    their bytes, so `Halo` comes before `halo` and `Game 007` before `Game 7`.
///
/// Unlike Lutris's key, numbers longer than 16 digits still compare by value, and compatibility forms are
/// folded (NFKC) first. Two ASCII names are compared without building their folds.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    let folded = if a.is_ascii() && b.is_ascii() {
        cmp_folded(ascii_lower(a), ascii_lower(b))
    } else {
        cmp_folded(fold(a).chars(), fold(b).chars())
    };
    folded.then_with(|| a.cmp(b))
}

/// The fold of ASCII text, one character at a time.
fn ascii_lower(s: &str) -> impl Iterator<Item = char> + '_ {
    s.bytes().map(|b| char::from(b.to_ascii_lowercase()))
}

/// Step 2 of [`natural_cmp`], on two folded texts.
fn cmp_folded(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> Ordering {
    let (mut a, mut b) = (a.peekable(), b.peekable());
    loop {
        let (x, y) = match (a.peek(), b.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&x), Some(&y)) => (x, y),
        };
        let step = if x.is_ascii_digit() && y.is_ascii_digit() {
            cmp_digit_runs(&mut a, &mut b)
        } else {
            a.next();
            b.next();
            x.cmp(&y)
        };
        if step != Ordering::Equal {
            return step;
        }
    }
}

/// Compares the digit runs at the front of `a` and `b` by value; when they are equal both are consumed.
fn cmp_digit_runs<A, B>(a: &mut Peekable<A>, b: &mut Peekable<B>) -> Ordering
where
    A: Iterator<Item = char>,
    B: Iterator<Item = char>,
{
    while a.next_if_eq(&'0').is_some() {}
    while b.next_if_eq(&'0').is_some() {}
    // without leading zeros the longer run is the larger number; at equal length the first digit that
    // differs decides
    let mut first_difference = Ordering::Equal;
    loop {
        match (
            a.next_if(char::is_ascii_digit),
            b.next_if(char::is_ascii_digit),
        ) {
            (None, None) => return first_difference,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if first_difference == Ordering::Equal {
                    first_difference = x.cmp(&y);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "natural_tests.rs"]
mod tests;
