//! The tests of the sessions page's drill-down. The expected values come from the old `pages/presentmon.slint`
//! (`git show 6c794383:nxe/nxe/pages/presentmon.slint`).
use super::*;

fn game(key: &str, title: &str, first: i64, count: i64, front: i64) -> Game {
    Game {
        key: key.into(),
        title: title.into(),
        first,
        count,
        front,
    }
}

/// three games: A (sessions 0-2, front 0), B (3-4, front 3), C (5, no front: it is recording)
fn three() -> Vec<Game> {
    vec![
        game("a", "Alpha", 0, 3, 0),
        game("b", "Beta", 3, 2, 3),
        game("", "Gamma", 5, 1, -1),
    ]
}

fn page() -> Page {
    let mut p = Page::default();
    p.rebuilt(three(), -1, 6, false);
    p
}

#[test]
fn find_by_key() {
    assert_eq!(Page::find(&three(), "b", "whatever"), Some(1));
    assert_eq!(Page::find(&three(), "zz", "Beta"), None);
}

#[test]
fn find_by_title_when_the_key_is_empty() {
    assert_eq!(Page::find(&three(), "", "Gamma"), Some(2));
    assert_eq!(Page::find(&three(), "", "Nope"), None);
}

#[test]
fn a_game_that_moves_is_found_again() {
    let mut p = page();
    p.enter(1);
    assert_eq!(p.open, 1);
    // a new game came in front of it
    let mut g = vec![game("z", "Zeta", 0, 1, 0)];
    g.extend([game("a", "Alpha", 1, 3, 1), game("b", "Beta", 4, 2, 4)]);
    p.rebuilt(g, 4, 6, false);
    assert_eq!(p.open, 2);
}

#[test]
fn the_open_game_gone_last_one() {
    let mut p = page();
    p.enter(2);
    assert_eq!(p.open, 2);
    // Gamma has no sessions left: the nearest game is the last one, its front session is shown
    let shown = p.rebuilt(three()[..2].to_vec(), -1, 5, false);
    assert_eq!((p.open, p.cursor), (-1, 1));
    assert_eq!(shown, Some(3));
}

#[test]
fn the_open_game_gone_middle() {
    let mut p = page();
    p.enter(1);
    let g = vec![three()[0].clone(), game("", "Gamma", 3, 1, -1)];
    let shown = p.rebuilt(g, -1, 4, false);
    assert_eq!((p.open, p.cursor), (-1, 1));
    // the game now at row 1 has no front session: nothing in front (clears)
    assert_eq!(shown, Some(-1));
}

#[test]
fn the_open_game_gone_no_games_left() {
    let mut p = page();
    p.enter(0);
    let shown = p.rebuilt(vec![], -1, 0, false);
    assert_eq!((p.open, p.cursor), (-1, 0));
    assert_eq!(shown, None);
}

#[test]
fn row_to_target_in_both_modes() {
    let mut p = page();
    assert_eq!(p.target(0), 0);
    assert_eq!(p.target(1), 3);
    // a game whose front is -1
    assert_eq!(p.target(2), -1);
    p.enter(1);
    assert_eq!(p.target(0), 3);
    assert_eq!(p.target(1), 4);
}

#[test]
fn selected_to_row_in_both_modes() {
    let mut p = page();
    assert_eq!(p.row_of(0), Some(0));
    assert_eq!(p.row_of(2), Some(0));
    assert_eq!(p.row_of(4), Some(1));
    assert_eq!(p.row_of(5), Some(2));
    assert_eq!(p.row_of(-1), None);
    assert_eq!(p.row_of(6), None);
    p.enter(1);
    assert_eq!(p.row_of(4), Some(1));
    assert_eq!(p.row_of(3), Some(0));
    // outside the open game: no row
    assert_eq!(p.row_of(0), None);
    assert_eq!(p.row_of(5), None);
}

#[test]
fn enter_a_game_puts_the_cursor_on_its_front_session() {
    let mut p = Page::default();
    let mut g = three();
    g[1].front = 4;
    p.rebuilt(g, -1, 6, false);
    assert_eq!(p.enter(1), Some(4));
    assert_eq!((p.open, p.cursor), (1, 1));
}

#[test]
fn enter_a_game_without_a_front_session() {
    let mut p = page();
    assert_eq!(p.enter(2), Some(5));
    assert_eq!((p.open, p.cursor), (2, 0));
}

#[test]
fn enter_a_session_shows_it() {
    let mut p = page();
    p.enter(0);
    assert_eq!(p.enter(2), Some(2));
    assert_eq!(p.open, 0);
}

#[test]
fn leave_goes_back_to_the_game() {
    let mut p = page();
    p.enter(1);
    assert_eq!(p.leave(), Some(3));
    assert_eq!((p.open, p.cursor), (-1, 1));
    assert_eq!(p.leave(), None);
}

#[test]
fn the_cursor_shows_the_target_of_its_row() {
    let mut p = page();
    assert_eq!(p.at(1), Some(3));
    assert_eq!(p.at(2), Some(-1));
    assert_eq!(p.cursor, 2);
    assert!(p.placed);
    assert_eq!(p.at(9), None);
    assert_eq!(p.cursor, 2);
}

#[test]
fn the_cursor_follows_the_session_in_front() {
    let mut p = page();
    p.enter(1);
    p.rebuilt(three(), 4, 6, false);
    assert_eq!(p.cursor, 1);
    // on the list of games, the session's game
    p.leave();
    p.selected(5, 7, false);
    assert_eq!(p.cursor, 2);
}

#[test]
fn a_selection_outside_the_open_game_leaves_the_cursor() {
    let mut p = page();
    p.enter(1);
    p.at(1);
    p.selected(0, 7, true);
    assert_eq!(p.cursor, 1);
}

#[test]
fn a_refused_selection_is_not_pulled_back() {
    // the cursor stands on a live row (refused); a later rebuild with the same selected and count leaves it
    let mut p = Page::default();
    p.rebuilt(three(), 0, 6, false);
    p.at(2);
    assert_eq!(p.rebuilt(three(), 0, 6, false), None);
    assert_eq!(p.cursor, 2);
}

#[test]
fn a_cleared_selection_shows_the_row_again_once_placed() {
    let mut p = page();
    // not placed yet: nothing
    assert_eq!(p.selected(-1, 7, false), None);
    p.at(1);
    assert_eq!(p.selected(-1, 8, false), Some(3));
    // while comparing: nothing
    assert_eq!(p.selected(-1, 9, true), None);
}

#[test]
fn a_new_front_session_under_the_cursor_is_shown() {
    let mut p = page();
    p.at(0);
    p.rebuilt(three(), 0, 6, false);
    let mut g = three();
    g[0].front = 1;
    assert_eq!(p.rebuilt(g, 0, 6, false), Some(1));
}

#[test]
fn a_game_coming_before_the_cursor_is_not_a_new_front() {
    let mut p = page();
    p.at(1);
    p.rebuilt(three(), 4, 6, false);
    assert_eq!(p.cursor, 1);
    // Zeta came first: Beta is now row 2 and its sessions moved by one, its front is the same session
    let mut g = vec![game("z", "Zeta", 0, 1, 0)];
    g.extend([
        game("a", "Alpha", 1, 3, 1),
        game("b", "Beta", 4, 2, 4),
        game("", "Gamma", 6, 1, -1),
    ]);
    // the session in front (Beta's second, now number 5) is not Beta's front, and Beta's front is the same
    // session as before: nothing is shown (the row number alone would have compared Beta with Gamma)
    assert_eq!(p.rebuilt(g, 5, 7, false), None);
    assert_eq!(p.cursor, 2);
}

#[test]
fn a_new_front_session_in_the_open_game_is_not_shown_again() {
    let mut p = page();
    p.at(0);
    p.enter(0);
    let mut g = three();
    g[0].front = 1;
    assert_eq!(p.rebuilt(g, 0, 6, false), None);
}

#[test]
fn a_session_replaced_in_one_rebuild_shows_the_row_again() {
    let mut p = page();
    p.at(1);
    assert_eq!(p.selected(3, 6, false), None);
    // the host cleared the session in front before the new list (as long as the old one) was in
    p.selected(-1, 6, false);
    p.forget();
    assert_eq!(p.rebuilt(three(), -1, 6, false), Some(3));
}

#[test]
fn reset_forgets_everything() {
    let mut p = page();
    p.enter(1);
    p.at(1);
    p.reset();
    assert_eq!(p, Page::default());
}
