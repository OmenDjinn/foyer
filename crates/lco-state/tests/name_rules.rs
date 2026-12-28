//! The two copies of the D19 name rules give the same answers for categories (spec D19; data DA-16;
//! added at the M4 data merge). `lco_core::categories` checks a category name against pga.db and
//! `lco_state::names` against the registry (and checks the other kinds too); lco-state cannot depend
//! on lco-core (12.1), so the rules are written twice in phase 4 and move to one place in phase 5.
//! Until then this test holds them equal: the normalised name, the refusal, its text and the
//! constants, on names that reach every rule (white space, NFD, case, NFKC, reserved and built-in
//! names, length counted in characters, a leading dot, duplicates by fold).

use lco_core::categories as core;
use lco_state::names::{self as state, NameKind};

/// Names that reach every branch of both checks.
fn corpus() -> Vec<String> {
    let mut v: Vec<String> = [
        "Racing",
        "  racing  ",
        "Local   multiplayer",
        "Local\tmultiplayer",
        "Local\u{a0}multiplayer",
        "Café",
        "CAFÉ",
        "Cafe\u{301}",
        "cafe",
        "Halo²",
        "Halo2",
        "İzmir",
        "izmir",
        "x#5",
        ".hidden",
        ".x",
        " .x",
        "all",
        "ALL",
        "favorite",
        "Favourites",
        "Favorites",
        "favourite",
        "recent",
        "Recent",
        "hidden",
        "Hidden games",
        "hidden  games",
        "Hidden\u{a0}games",
        "HIDDEN GAMES",
        "",
        "   ",
        "\t\u{a0}",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    v.push("a".repeat(60));
    v.push("a".repeat(61));
    // 60 characters after NFC, 120 before: the limit counts the normalised name
    v.push("e\u{301}".repeat(60));
    v.push("e\u{301}".repeat(61));
    v.push(format!("  {}  ", "b".repeat(60)));
    v
}

/// Lists of existing names the duplicate check runs against.
fn taken_lists() -> Vec<Vec<&'static str>> {
    vec![
        vec![],
        vec!["racing"],
        vec!["Café"],
        vec!["CAFE\u{301}"],
        vec!["Halo2", "Local multiplayer"],
        vec!["  RACING  "],
    ]
}

fn core_answer(raw: &str, taken: &[&str]) -> Result<String, String> {
    core::check_name(raw, taken.iter().copied()).map_err(|e| format!("{e:?}"))
}

fn state_answer(raw: &str, taken: &[&str]) -> Result<String, String> {
    // the registry passes the folds of its names (create_console_category, rename)
    let folds: Vec<String> = taken.iter().map(|t| state::name_fold(t)).collect();
    state::check_name(
        raw,
        NameKind::Category,
        folds.iter().map(String::as_str),
        core::builtin_names(),
    )
    .map_err(|e| format!("{e:?}"))
}

#[test]
fn name_rules_match_lco_core() {
    assert_eq!(core::NAME_MAX_CHARS, state::NAME_MAX_CHARS);
    assert_eq!(core::RESERVED_FOLDS, state::RESERVED_FOLDS);

    let mut refusals = std::collections::BTreeSet::new();
    let mut checked = 0;
    for raw in corpus() {
        assert_eq!(
            core::normalize_name(&raw),
            state::normalize_name(&raw),
            "normalize_name({raw:?})"
        );
        for taken in taken_lists() {
            let c = core_answer(&raw, &taken);
            let s = state_answer(&raw, &taken);
            assert_eq!(c, s, "check_name({raw:?}) against {taken:?}");
            if let Err(e) = c {
                refusals.insert(e);
            }
            checked += 1;
        }
    }
    // the corpus reaches every refusal, so a rule dropped from one copy shows above
    assert_eq!(
        refusals.into_iter().collect::<Vec<_>>(),
        ["Builtin", "Duplicate", "Empty", "LeadingDot", "TooLong"],
        "every refusal is reached ({checked} checks)"
    );

    // the texts of spec 6.3, one per refusal
    let pairs = [
        (core::NameError::Empty, state::NameError::Empty),
        (core::NameError::LeadingDot, state::NameError::LeadingDot),
        (core::NameError::Builtin, state::NameError::Builtin),
        (core::NameError::Duplicate, state::NameError::Duplicate),
        (core::NameError::TooLong, state::NameError::TooLong),
    ];
    for (c, s) in pairs {
        assert_eq!(c.text("category"), s.text(NameKind::Category), "{c:?}");
    }
}
