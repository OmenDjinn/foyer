use super::*;
use fnv::FnvHasher;
use icu_normalizer::DecomposingNormalizerBorrowed;
use std::hash::Hasher;

#[test]
fn case_is_folded() {
    assert_eq!(fold("Café"), fold("CAFÉ"));
    assert_eq!(fold("Hello World"), "hello world");
}

#[test]
fn unicode_form_is_folded() {
    // "é" as one code point and as "e" plus a combining acute are one name
    assert_eq!(fold("Caf\u{e9}"), fold("Cafe\u{301}"));
}

#[test]
fn accents_are_kept() {
    assert_ne!(fold("cafe"), fold("café"));
}

#[test]
fn empty_stays_empty() {
    assert_eq!(fold(""), "");
}

/// The fold half of `core_cat_names` (spec 10.1; 10.6: it runs in `lco-base`): the table of D19 and D44
/// that chose the crates. The name rules and their messages (D19, 6.3) belong to the category writer.
#[test]
fn core_cat_names() {
    let nfd_cafe = "Cafe\u{301}";
    let nfc_cafe = "Caf\u{e9}";
    // NFD against NFC, and case: Café = CAFÉ = NFD Café, and cafe is another name
    assert_eq!(fold(nfd_cafe), fold(nfc_cafe));
    assert_eq!(fold("CAFÉ"), fold(nfc_cafe));
    assert_eq!(fold("CAFE\u{301}"), fold(nfd_cafe));
    assert_eq!(fold(nfd_cafe), "caf\u{e9}", "kept in NFC form");
    assert_ne!(fold("cafe"), fold(nfc_cafe));
    assert_ne!(fold("cafe"), fold(nfd_cafe));
    // ß against SS (full folding, D44: fold('Straße') = 'strasse')
    assert_eq!(fold("Straße"), "strasse");
    assert_eq!(fold("STRASSE"), fold("Straße"));
    assert_eq!(fold("\u{1E9E}"), "ss", "capital sharp s");
    // Turkish İ: the default fold, the same in every language
    assert_eq!(fold("İ"), "i\u{307}");
    assert_ne!(fold("İstanbul"), fold("istanbul"));
    assert_eq!(fold("İstanbul"), fold("i\u{307}stanbul"));
    assert_eq!(fold("IZMIR"), fold("izmir"));
    assert_eq!(fold("ı"), "ı", "the dotless i stays");
    assert_ne!(fold("ı"), fold("i"));
    // 61 characters: the fold keeps every character (the limit is counted on the name, not here)
    let s61 = format!("{}É", "Ab".repeat(30));
    assert_eq!(s61.chars().count(), 61);
    assert_eq!(fold(&s61), format!("{}é", "ab".repeat(30)));
    assert_eq!(
        fold(&"ß".repeat(61)).chars().count(),
        122,
        "the fold may grow"
    );
    // empty, tab and NBSP
    assert_eq!(fold(""), "");
    assert_eq!(fold("Half\tLife"), "half\tlife");
    assert_ne!(fold("Half\tLife"), fold("Half Life"));
    assert_eq!(
        fold("Half\u{a0}Life"),
        "half life",
        "NBSP is a space after NFKC"
    );
    assert_eq!(fold("Half\u{a0}Life"), fold("HALF LIFE"));
    // the reserved names of D19 fold like any other name
    assert_eq!(fold("Favourites"), "favourites");
    assert_eq!(fold("FAVORITE"), "favorite");
    assert_eq!(fold("Hidden Games"), "hidden games");
    assert_eq!(fold(".x"), ".x");
    // compatibility forms and other case pairs
    assert_eq!(fold("\u{FB01}nal"), "final");
    assert_eq!(fold("Ｈａｌｏ"), "halo");
    assert_eq!(fold("Halo²"), "halo2");
    assert_eq!(fold("\u{212A}"), "k", "Kelvin sign");
    assert_eq!(fold("ΟΔΥΣΣΕΥΣ"), fold("οδυσσευσ"), "final sigma");
    assert_eq!(
        fold("ΐ"),
        fold("\u{399}\u{308}\u{301}"),
        "closed under case"
    );
}

/// The code points that carry a decomposition or a case mapping: planes 0 and 1 and the CJK
/// compatibility supplement (planes 2 to 16 hold no other character that NFKC or the case fold change).
fn every_mapped_char() -> impl Iterator<Item = char> {
    (0u32..=0x1FFFF)
        .chain(0x2F800..=0x2FA1F)
        .filter_map(char::from_u32)
}

#[test]
fn fold_is_closed_over_case_and_form() {
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let nfkd = DecomposingNormalizerBorrowed::new_nfkd();
    let mut case_gaps = Vec::new();
    // each check runs only where the input differs from `c` (else it holds trivially), to stay fast
    for c in every_mapped_char() {
        let s = c.to_string();
        let f = fold(&s);
        let at = c as u32;
        if f != s {
            assert_eq!(fold(&f), f, "fold(fold) of U+{at:04X}");
        }
        for form in [nfd.normalize(&s), nfkd.normalize(&s)] {
            if form != s {
                assert_eq!(fold(&form), f, "{form:?}, a normal form of U+{at:04X}");
            }
        }
        let lower: String = c.to_lowercase().collect();
        if lower != s {
            assert_eq!(fold(&lower), f, "lowercase of U+{at:04X}");
        }
        let upper: String = c.to_uppercase().collect();
        if upper != s && fold(&upper) != f {
            case_gaps.push(c);
        }
    }
    // the one case pair a fold that is the same in every language keeps apart: the dotless i
    assert_eq!(case_gaps, ['ı']);
}

#[test]
fn ascii_short_path_equals_the_full_path() {
    let all: String = (0u8..=0x7F).map(char::from).collect();
    assert_eq!(fold(&all), fold_unicode(&all));
    for c in (0u8..=0x7F).map(char::from) {
        let s = c.to_string();
        assert_eq!(fold(&s), fold_unicode(&s), "U+{:04X}", c as u32);
    }
}

/// The `version` line after `name = "<name>"` in a lock file, or `None` unless there is exactly one.
fn locked_version<'a>(lock: &'a str, name: &str) -> Option<&'a str> {
    let head = format!("name = \"{name}\"");
    let mut lines = lock.lines();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        if line == head {
            let v = lines
                .next()?
                .strip_prefix("version = \"")?
                .strip_suffix('"')?;
            found.push(v);
        }
    }
    (found.len() == 1).then(|| found[0])
}

/// The lock file the workspace builds with, read at compile time (no I/O when the tests run).
const LOCK: &str = include_str!("../../../Cargo.lock");

/// The three crates that make the fold, in the order [`FOLD_VERSION`] names them.
const FOLD_CRATES: [&str; 3] = ["icu_normalizer", "icu_normalizer_data", "unicase"];

/// What [`FOLD_VERSION`] must say before its digest, for a lock file:
/// `f1-icu_normalizer-<v>-icu_normalizer_data-<v>-unicase-<v>`.
fn crates_part(lock: &str) -> String {
    let mut part = String::from("f1");
    for name in FOLD_CRATES {
        let v =
            locked_version(lock, name).unwrap_or_else(|| panic!("exactly one {name} in the lock"));
        part.push_str(&format!("-{name}-{v}"));
    }
    part
}

/// [`FOLD_VERSION`] cut at its last `-`: the crates part and the digest.
fn version_parts() -> (&'static str, &'static str) {
    FOLD_VERSION
        .rsplit_once('-')
        .expect("FOLD_VERSION ends with -<digest>")
}

#[test]
fn fold_version_names_the_locked_crates() {
    assert_eq!(
        version_parts().0,
        crates_part(LOCK),
        "a fold crate changed version: change FOLD_VERSION so stored folds are computed again"
    );
    assert!(
        FOLD_VERSION
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')),
        "safe in a file name"
    );
}

/// The names in the `dependencies` list of the one `name = "<name>"` entry of a lock file.
fn locked_dependencies<'a>(lock: &'a str, name: &str) -> Vec<&'a str> {
    let head = format!("name = \"{name}\"");
    lock.lines()
        .skip_while(|l| *l != head)
        .take_while(|l| !l.is_empty())
        .skip_while(|l| *l != "dependencies = [")
        .skip(1)
        .take_while(|l| *l != "]")
        .filter_map(|l| {
            l.trim()
                .trim_end_matches(',')
                .strip_prefix('"')?
                .strip_suffix('"')
        })
        .map(|d| d.split(' ').next().unwrap_or(d))
        .collect()
}

/// The data crates of `icu_normalizer` (its NFKC tables: `icu_normalizer_data`, which
/// `icu_normalizer` asks for as `~2.4.0`, so only the lock pins it) are read from the lock and must
/// be among [`FOLD_CRATES`]; and a `cargo update` that moves only one of [`FOLD_CRATES`] gives another
/// crates part, so `fold_version_names_the_locked_crates` fails until [`FOLD_VERSION`] changes.
#[test]
fn each_fold_crate_moves_the_version() {
    let data: Vec<&str> = locked_dependencies(LOCK, "icu_normalizer")
        .into_iter()
        .filter(|d| d.ends_with("_data"))
        .collect();
    assert!(
        !data.is_empty(),
        "icu_normalizer has a data crate in the lock"
    );
    for d in data {
        assert!(
            FOLD_CRATES.contains(&d),
            "{d} makes the fold: FOLD_VERSION must name it"
        );
    }
    for name in FOLD_CRATES {
        let entry = format!("name = \"{name}\"\nversion = \"");
        let moved = LOCK.replace(&entry, &format!("{entry}9."));
        assert_ne!(moved, LOCK, "{name} has an entry in the lock");
        assert_ne!(crates_part(&moved), crates_part(LOCK), "{name} moved");
    }
}

/// Marks put after each code point the fold or NFKD changes: the Greek and Latin marks the case
/// fold and the two NFKC passes reorder and compose (U+0342 and U+0345 above all), a mark below, an
/// overlay and a Kana voicing mark.
const DIGEST_MARKS: [char; 8] = [
    '\u{301}', '\u{308}', '\u{307}', '\u{323}', '\u{342}', '\u{345}', '\u{338}', '\u{3099}',
];

/// Letters put before every ordered pair of [`DIGEST_MARKS`]: plain Latin and Greek letters in both
/// cases, the two Turkish i, and letters whose fold takes more than one code point (`İ`, `ῌ`, `ᾳ`).
const DIGEST_BASES: [char; 16] = [
    'A', 'a', 'I', 'i', '\u{130}', '\u{131}', '\u{391}', '\u{3B1}', '\u{397}', '\u{3B7}',
    '\u{399}', '\u{3B9}', '\u{3A9}', '\u{3C9}', '\u{1FCC}', '\u{1FB3}',
];

/// The names of `core_cat_names` and the other texts the record cites.
const DIGEST_NAMES: [&str; 22] = [
    "Café",
    "CAFÉ",
    "Cafe\u{301}",
    "CAFE\u{301}",
    "cafe",
    "Straße",
    "STRASSE",
    "İstanbul",
    "i\u{307}stanbul",
    "IZMIR",
    "İzmir",
    "Half\tLife",
    "Half\u{a0}Life",
    "Favourites",
    "Hidden Games",
    ".x",
    "\u{FB01}nal",
    "Ｈａｌｏ",
    "Halo²",
    "ΟΔΥΣΣΕΥΣ",
    "\u{399}\u{308}\u{301}",
    "\u{1FCC}\u{342}",
];

/// The digest at the end of [`FOLD_VERSION`]: FNV-1a (crate `fnv`, a fixed algorithm) over what
/// [`fold`] gives for every text of the set, each answer closed by a 0xFF byte (never in UTF-8).
/// The code points are those of [`every_mapped_char`], unassigned ones included, so one that a later
/// Unicode version maps there counts too (a move of the data crate also fails
/// `fold_version_names_the_locked_crates`).
fn fold_digest() -> u64 {
    let nfkd = DecomposingNormalizerBorrowed::new_nfkd();
    let mut h = FnvHasher::default();
    let mut put = |folded: &str| {
        h.write(folded.as_bytes());
        h.write(&[0xFF]);
    };
    let mut changed = Vec::new();
    for c in every_mapped_char() {
        let s = c.to_string();
        let f = fold(&s);
        put(&f);
        // Hangul syllables are left out here: NFKC takes them apart and puts them back by a rule,
        // not by a table, and no case fold touches them
        let hangul = ('\u{AC00}'..='\u{D7A3}').contains(&c);
        if !hangul && (f != s || nfkd.normalize(&s) != s) {
            changed.push(s);
        }
    }
    for s in &changed {
        for m in DIGEST_MARKS {
            put(&fold(&format!("{s}{m}")));
        }
    }
    for b in DIGEST_BASES {
        for m1 in DIGEST_MARKS {
            for m2 in DIGEST_MARKS {
                put(&fold(&format!("{b}{m1}{m2}")));
            }
        }
    }
    for s in DIGEST_NAMES {
        put(&fold(s));
    }
    h.finish()
}

#[test]
fn fold_version_names_the_fold_digest() {
    let digest = format!("{:016x}", fold_digest());
    assert_eq!(
        version_parts().1,
        digest,
        "fold() gives other answers (its body or a crate's data changed): end FOLD_VERSION with \
         -{digest} so stored folds are computed again (D44), and tell the data row"
    );
}
