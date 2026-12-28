//! The text fold (spec D44).
//!
//! `fold(s)` is NFKC, then Unicode full case folding (`CaseFolding.txt` statuses C and F, no Turkic T rows),
//! then NFKC once more. The normaliser is `icu_normalizer` 2.4.0 (Unicode-3.0 licence), the case fold is
//! `unicase` 2.10.0 (`UniCase::to_folded_case`, MIT OR Apache-2.0); both are pinned exactly. The record
//! (`docs/phase4/base.md`) says why these two and why the last NFKC pass.

use icu_normalizer::ComposingNormalizerBorrowed;
use unicase::UniCase;

/// The version of [`fold`], stored by `lco-state` in `kv fold.version` (D44): when it changes, every stored
/// `name_fold` is computed again at start. Its parts, from left to right:
/// * `f1`, the fold's own revision: raise it by hand for a change the digest cannot see;
/// * the locked versions of the three crates that make the fold: `icu_normalizer`, its NFKC tables
///   `icu_normalizer_data` (which `icu_normalizer` asks for as `~2.4.0`, so only `Cargo.lock` pins it) and
///   `unicase`; the test `fold_version_names_the_locked_crates` fails when `Cargo.lock` and this text
///   disagree;
/// * a digest (FNV-1a, 64 bits) of what [`fold`] gives for a fixed set of texts: every code point of planes
///   0 and 1 and of the CJK compatibility supplement (the fold changes no code point elsewhere), each one
///   that the fold or NFKD changes (Hangul syllables aside) followed by a combining mark, some letters
///   followed by two marks, and the names of `core_cat_names`. The test `fold_version_names_the_fold_digest`
///   computes it, so a change of the fold body or of a crate's data that changes one of these answers
///   fails until this text changes too.
///
/// Only ASCII letters, digits, `.`, `-` and `_`: `lco-state` puts it in a backup file name
/// (`state.db.bak-fold-<old>-<new>`, 0005).
pub const FOLD_VERSION: &str =
    "f1-icu_normalizer-2.4.0-icu_normalizer_data-2.4.0-unicase-2.10.0-8686587545c9a0d4";

/// The fold of a name: two names that differ only in case or in Unicode form fold to the same text;
/// accents are kept (`cafe` and `café` stay different).
///
/// NFKC, then full case folding, then NFKC again:
/// * `Café`, `CAFÉ` and an NFD `Café` fold to `café`; `cafe` stays `cafe` (D19, D79).
/// * `Straße` and `STRASSE` fold to `strasse` (full folding, D44).
/// * Compatibility forms fold to their plain letters: NBSP is a space, `ﬁ` is `fi`, full-width `Ｈａｌｏ` is
///   `halo`, `²` is `2`. A tab stays a tab.
/// * The fold is the same in every language: `İ` folds to `i` plus a combining dot above (not to `i`), and
///   the dotless `ı` stays `ı`. So `IZMIR` and `izmir` are one name and `İzmir` is another.
/// * The last NFKC pass composes again what the case fold took apart, so names that differ only in case
///   fold to the same text: `ΐ` and its capital form `Ϊ́` (Python's `normalize("NFKC", s).casefold()` keeps
///   them apart). The result is in NFKC form, and `fold(fold(s)) == fold(s)`.
///
/// The fold never drops a character, and it can make a name longer (`ß` is `ss`): the 60-character limit of
/// D19 is counted on the name, never on its fold. ASCII text takes a short path (NFKC changes no ASCII
/// character and full folding of ASCII is `to_ascii_lowercase`).
pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    fold_unicode(s)
}

/// The full path of [`fold`], for any text.
///
/// A change here that changes what [`fold`] gives fails `fold_version_names_the_fold_digest` until
/// [`FOLD_VERSION`] changes too (so stored folds are computed again, D44); tell the data row.
fn fold_unicode(s: &str) -> String {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    let folded = UniCase::unicode(nfkc.normalize(s)).to_folded_case();
    nfkc.normalize(&folded).into_owned()
}

#[cfg(test)]
#[path = "fold_tests.rs"]
mod tests;
