//! The fixed texts of the rule language that a user can see (spec 5.5, 5.6). Rust formats; the theme
//! never does.

/// A missing node: an unknown field, or a tag, status or category that no longer exists (5.6).
pub const MISSING: &str = "Field not available (extension missing?)";
/// An unknown operator, or one the field's type does not allow.
pub const BAD_OP: &str = "This operator does not work with this field";
/// A value of the wrong shape.
pub const BAD_VALUE: &str = "This value does not fit the field";
/// A node that is neither a group nor a leaf.
pub const BAD_NODE: &str = "This part of the rule is not understood";
/// `between [a, b]` with `a` after `b` (6.10).
pub const REVERSED: &str = "From is after To";
/// An empty text for `contains` or `starts_with` (6.10).
pub const EMPTY_TEXT: &str = "Type the text to look for";
/// An empty list for `in`, `has_all` or `has_none` (6.10).
pub const EMPTY_LIST: &str = "Pick at least one value";
/// `age_*` days that are not a whole number from 0 to 36500.
pub const AGE_RANGE: &str = "Days must be a whole number from 0 to 36500";
/// The 250 ms abort (5.4 step 5): the warning on the rule.
pub const TOO_SLOW: &str = "This rule is too slow";
/// `Rules.error` of a damaged rule (5.6).
pub const DAMAGED: &str = "This rule is damaged (too large or not a rule). Fix it or replace it.";
/// The banner of a rule whose `v` is not 1 (5.6).
pub const NEWER: &str = "This rule was made by a newer version. Convert it before you save.";
/// The footer line when the pga temp tables could not be refreshed (5.4).
pub const REFRESH_FAILED: &str = "Library data could not be refreshed";

/// The hint of a leaf on a `play.*` field (5.5): `None` when no Steam game lacks its playtime.
pub fn steam_hint(n: u64) -> Option<String> {
    match n {
        0 => None,
        1 => Some("1 Steam game has no playtime yet and is not counted".to_string()),
        n => Some(format!(
            "{n} Steam games have no playtime yet and are not counted"
        )),
    }
}
