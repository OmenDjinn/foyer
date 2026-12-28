use super::*;

#[test]
fn steam_game_without_a_steam_total_is_unknown() {
    assert!(play_total_unknown("steam", "steam", None, 12.0, Some(5)));
    assert!(play_total_unknown(
        "steam",
        "steam",
        Some("lutris"),
        12.0,
        Some(5)
    ));
    assert!(play_total_unknown("steam", "", None, 0.0, None));
}

#[test]
fn uninstalled_steam_game_with_blank_runner_is_still_steam() {
    assert!(play_total_unknown(
        "",
        "steam",
        Some("lutris"),
        3.0,
        Some(9)
    ));
}

#[test]
fn only_the_steam_source_makes_a_steam_game_known() {
    assert!(!play_total_unknown(
        "steam",
        "steam",
        Some("steam"),
        0.0,
        None
    ));
}

#[test]
fn another_source_never_stands_in_for_steam() {
    // review 1, requests-5: a console session or an extension row is not Steam's playtime
    assert!(play_total_unknown(
        "steam",
        "steam",
        Some("console"),
        0.0,
        None
    ));
    assert!(play_total_unknown(
        "",
        "steam",
        Some("ext:somebody"),
        0.0,
        None
    ));
}

#[test]
fn non_steam_with_no_time_and_no_last_played_is_unknown() {
    assert!(play_total_unknown("wine", "", None, 0.0, None));
    assert!(play_total_unknown(
        "wine",
        "gog",
        Some("lutris"),
        f64::NAN,
        None
    ));
    assert!(play_total_unknown("linux", "", None, -1.0, None));
}

#[test]
fn non_steam_with_time_or_a_last_played_is_known() {
    assert!(!play_total_unknown("wine", "", Some("lutris"), 0.5, None));
    assert!(!play_total_unknown("wine", "", None, 0.0, Some(100)));
}

#[test]
fn non_steam_with_a_non_lutris_source_is_known() {
    assert!(!play_total_unknown("wine", "", Some("console"), 0.0, None));
}

#[test]
fn masking_covers_the_date_and_played_too() {
    assert!(masked_for_steam("steam", "steam", Some("lutris")));
    assert!(masked_for_steam("", "steam", None));
    assert!(!masked_for_steam("steam", "steam", Some("steam")));
    assert!(!masked_for_steam("wine", "", Some("lutris")));
}

#[test]
fn is_steam_reads_both_fields() {
    assert!(is_steam("steam", ""));
    assert!(is_steam("", "steam"));
    assert!(!is_steam("wine", "gog"));
}

/// One fixture game: runner, service, `play.source` of the total, Lutris hours, Lutris last played.
type Game = (
    &'static str,
    &'static str,
    Option<&'static str>,
    f64,
    Option<i64>,
);

/// Spec 5.5 (D76): the one predicate, on the fixture games that `rules_play_steam_uninstalled`,
/// `ui_detail_fields_steam_unknown` and `core_sort_playtime_steam_unknown_last` use. Those tests check
/// that `t_play`, `game_row` and `detail_of` agree with it; this one pins what it says for each game.
#[test]
fn core_play_unknown_predicate() {
    let old = Some(1_600_000_000);
    // (what, game, unknown, masked)
    let table: [(&str, Game, bool, bool); 17] = [
        (
            "Steam, 40 Lutris hours and an old Lutris date",
            ("steam", "steam", Some("lutris"), 40.0, old),
            true,
            true,
        ),
        (
            "Steam, only a console session",
            ("steam", "steam", Some("console"), 0.0, None),
            true,
            true,
        ),
        (
            "Steam, only an extension row",
            ("steam", "steam", Some("ext:lco.protondb"), 2.0, None),
            true,
            true,
        ),
        (
            "Steam, no play row",
            ("steam", "steam", None, 0.0, None),
            true,
            true,
        ),
        (
            "Steam, a steam row",
            ("steam", "steam", Some("steam"), 12.0, old),
            false,
            false,
        ),
        (
            "Steam, a steam row of zero",
            ("steam", "steam", Some("steam"), 0.0, None),
            false,
            false,
        ),
        (
            "uninstalled Steam: service steam, blank runner",
            ("", "steam", Some("lutris"), 3.0, old),
            true,
            true,
        ),
        (
            "uninstalled Steam with a steam row",
            ("", "steam", Some("steam"), 3.0, old),
            false,
            false,
        ),
        (
            "runner steam, no service",
            ("steam", "", Some("lutris"), 5.0, old),
            true,
            true,
        ),
        (
            "wine, 0 h, never started",
            ("wine", "", None, 0.0, None),
            true,
            false,
        ),
        (
            "wine, 0 h, a Lutris row",
            ("wine", "gog", Some("lutris"), 0.0, None),
            true,
            false,
        ),
        (
            "wine, 1 h",
            ("wine", "", Some("lutris"), 1.0, None),
            false,
            false,
        ),
        (
            "linux, only a last-played date",
            ("linux", "", Some("lutris"), 0.0, old),
            false,
            false,
        ),
        (
            "wine, a console session, 0 h",
            ("wine", "", Some("console"), 0.0, None),
            false,
            false,
        ),
        (
            "wine, NaN hours",
            ("wine", "", Some("lutris"), f64::NAN, None),
            true,
            false,
        ),
        (
            "wine, negative hours",
            ("wine", "", None, -3.0, None),
            true,
            false,
        ),
        (
            "wine, a few seconds",
            ("wine", "", Some("lutris"), 0.001, None),
            false,
            false,
        ),
    ];
    for (what, (runner, store, source, hours, last), unknown, masked) in table {
        assert_eq!(
            play_total_unknown(runner, store, source, hours, last),
            unknown,
            "unknown: {what}"
        );
        assert_eq!(
            masked_for_steam(runner, store, source),
            masked,
            "masked: {what}"
        );
        // a Steam game is unknown exactly when its numbers are masked; any other game is never masked
        assert_eq!(masked, is_steam(runner, store) && unknown, "{what}");
    }
}
