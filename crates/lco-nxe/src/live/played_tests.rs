use super::*;

#[test]
fn the_console_knows_the_end_of_a_game_before_lutris() {
    let ended = Seen::Ended(500);
    assert_eq!(last_played(Some(100), None), Some(100));
    assert_eq!(last_played(None, None), None);
    assert_eq!(last_played(Some(100), Some(&ended)), Some(500));
    assert_eq!(last_played(None, Some(&ended)), Some(500));
    // it was played again since, from Lutris itself
    assert_eq!(last_played(Some(501), Some(&ended)), Some(501));
}

#[test]
fn a_launch_that_was_called_off_is_no_play() {
    let on_its_way = Seen::CalledOff {
        was: Some(100),
        from: 500,
        to: None,
    };
    assert_eq!(last_played(Some(100), Some(&on_its_way)), Some(100));
    assert_eq!(last_played(Some(900), Some(&on_its_way)), Some(100));
    let over = Seen::CalledOff {
        was: None,
        from: 500,
        to: Some(510),
    };
    assert_eq!(last_played(Some(505), Some(&over)), None);
    // that is a play of its own
    assert_eq!(last_played(Some(511), Some(&over)), Some(511));
    assert_eq!(last_played(Some(499), Some(&over)), Some(499));
}
