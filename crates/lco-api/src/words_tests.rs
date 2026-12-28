//! E3-2a: members the typed layer used to leave blank and now says with the lco-core helper the live host uses, read
//! back from the host of the test hub.

use super::hub_lite::HubLite;
use super::mock::Case;
use slint_interpreter::Value;

fn text(h: &HubLite, g: &str, m: &str) -> String {
    match h.host.last_value(g, m) {
        Some(Value::String(s)) => s.to_string(),
        other => panic!("{g}.{m} is not a text: {other:?}"),
    }
}

#[test]
fn the_music_words_are_said_from_the_player() {
    let mut h = HubLite::new(Case::Normal, 6);
    h.state.music.volume = 0.65;
    h.state.music.lists_available = true;
    h.refresh();
    assert_eq!(text(&h, "Music", "volume-text"), "65 %");
    assert_eq!(
        text(&h, "Music", "empty-text"),
        lco_core::ui_words::music_empty_text(true)
    );
    h.state.music.lists_available = false;
    h.refresh();
    assert_eq!(
        text(&h, "Music", "empty-text"),
        lco_core::ui_words::music_empty_text(false)
    );
    assert_ne!(
        lco_core::ui_words::music_empty_text(true),
        lco_core::ui_words::music_empty_text(false)
    );
}

#[test]
fn the_empty_news_note_follows_the_online_state() {
    let mut h = HubLite::new(Case::Normal, 6);
    h.state.online.busy = true;
    h.refresh();
    assert_eq!(
        text(&h, "GamePage", "empty-note"),
        lco_core::ui_words::game_empty_note(true, false)
    );
    h.state.online.busy = false;
    h.state.online.allowed = true;
    h.refresh();
    assert_eq!(
        text(&h, "GamePage", "empty-note"),
        lco_core::ui_words::game_empty_note(false, true)
    );
}

#[test]
fn the_start_lines_name_the_selected_game() {
    let mut h = HubLite::new(Case::Normal, 6);
    h.refresh();
    let g = h.state.library.selected.game.clone();
    assert!(h.state.library.has_selected, "the mock selects a game");
    {
        let line = text(&h, "GamePage", "start-line");
        assert!(
            line.starts_with("Play ") || line.starts_with("Back to the game "),
            "{line}"
        );
        assert!(line.ends_with(g.name.as_str()), "{line}");
    }
}
