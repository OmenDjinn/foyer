use super::*;

#[test]
fn the_player_offers_nothing_without_a_song() {
    assert!(player_actions(None).is_empty());
    let ids = |plays| {
        player_actions(Some(plays))
            .iter()
            .map(|a| (a.0, a.1))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(true),
        [("music.toggle", "Pause"), ("music.next", "Next song")]
    );
    assert_eq!(ids(false)[0], ("music.toggle", "Play"));
}

#[test]
fn nxe_has_no_icon_of_a_program() {
    set(None);
    assert!(own("app:youtube").is_none());
    assert!(own_file("app:youtube").is_none());
    // and what it did not look for is looked for once a theme of its own is there
    assert!(ICONS.with_borrow(BTreeMap::is_empty));
}
