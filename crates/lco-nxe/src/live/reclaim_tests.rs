use super::*;

/// The hooks stay where the feature needs them: the running set arms it, the tick runs it, the Overlay options page
/// shows and changes it (a source guard, as `halt.rs` keeps for its own hooks).
#[test]
fn the_hooks_are_in_place() {
    let live = include_str!("../live.rs");
    assert!(
        live.contains("self.reclaim_after();"),
        "games_changed arms it"
    );
    assert!(live.contains("self.reclaim_tick();"), "watch runs it");
    let forms = include_str!("forms.rs");
    assert!(
        forms.contains(r#""overlay" if id == "steam-memory" => self.reclaim_choose(i),"#),
        "the row's answer reaches it"
    );
    let overlay = include_str!("overlay.rs");
    assert!(
        overlay.contains("self.reclaim_row()"),
        "the row is on the page"
    );
    // the lean start of Steam is its neighbour on the page, and the console's start of Steam asks it
    assert!(
        overlay.contains("self.lean_row()")
            && forms.contains(r#""overlay" if id == "steam-lean" => self.lean_choose(i),"#)
    );
    let steam = include_str!("steam.rs");
    assert!(
        steam.contains("let lean = self.shared.steam_lean();")
            && steam.contains("start_clean(&l.scope, lean, state.as_deref())")
    );
    // the schedule is the core's, the words are the host's
    assert_eq!(sr::due(0), std::time::Duration::from_secs(30));
}
