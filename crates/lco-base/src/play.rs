//! The one definition of "playtime unknown" (spec 5.5, D76).

/// The `play.source` value of Steam's own playtime.
pub const STEAM_SOURCE: &str = "steam";
/// The `play.source` value of Lutris's own numbers (`set_lutris_baseline`).
pub const LUTRIS_SOURCE: &str = "lutris";

/// Is the total playtime of this game **unknown** (as opposed to zero)?
///
/// `source` is the `play.source` of the total (`None` when there is no row).
///
/// * A Steam game (`store == "steam"` or `runner == "steam"`; an uninstalled Steam game has a blank
///   runner but still `store = "steam"`) is unknown unless the total comes from the source `steam`.
///   Lutris's own timer, a console session and an extension row never stand in for Steam's playtime
///   (review 1, requests-5: before, any source other than Lutris counted).
/// * Any other game is known when a source other than Lutris reported a total, else unknown when
///   Lutris recorded no time (`playtime_hours` is not above zero) and no last-played date.
///
/// Used by the `t_play` build, the row builder `game_row`, the page field builder `detail_of` and the old
/// sort, so all of them agree. `set_lutris_baseline` does not call it: it writes Lutris's numbers for every
/// game, Steam games included, and the readers mask them (spec 5.5, review 2; code-5).
/// `playtime_hours` is `games.playtime` as Lutris stores it (hours); NaN or negative counts as zero.
pub fn play_total_unknown(
    runner: &str,
    store: &str,
    source: Option<&str>,
    playtime_hours: f64,
    last_played: Option<i64>,
) -> bool {
    if is_steam(runner, store) {
        return source != Some(STEAM_SOURCE);
    }
    if matches!(source, Some(s) if s != LUTRIS_SOURCE) {
        return false;
    }
    let has_time = playtime_hours > 0.0; // false for NaN and negative numbers
    !has_time && last_played.is_none()
}

/// Must a total, a last-played date and `played` that come from `source` be ignored for this game?
/// True for a Steam game unless `source` is `steam` (5.5): the same masking rule for the total, the
/// date and `played`, so Lutris's last start never makes a Steam game "played".
pub fn masked_for_steam(runner: &str, store: &str, source: Option<&str>) -> bool {
    is_steam(runner, store) && source != Some(STEAM_SOURCE)
}

/// "A Steam game" (spec 5.5, r28-RQ-1): the service or the runner is `steam`.
pub fn is_steam(runner: &str, store: &str) -> bool {
    runner == "steam" || store == "steam"
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;
