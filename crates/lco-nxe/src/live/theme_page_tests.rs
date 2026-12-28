//! The settings page "Theme". SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::forms::items_of;
use crate::live::own_theme_tests::{Rig, rig_beside};

fn of_form(r: &Rig, member: &str) -> Vec<Value> {
    items_of(&field(&r.live.get("Forms", "current"), member))
}
fn pages(r: &Rig) -> Vec<String> {
    of_form(r, "page-ids").iter().map(text).collect()
}
/// The one row of the page: its choices, the one that is chosen and what the row says.
fn row(r: &Rig) -> (Vec<String>, i64, String) {
    let rows = of_form(r, "rows");
    assert_eq!(rows.len(), 1);
    let l = items_of(&field(&rows[0], "choices"));
    let names = l.iter().map(|c| text(&field(c, "label"))).collect();
    let at = num(&field(&rows[0], "selected")) as i64;
    (names, at, text(&field(&rows[0], "shown")))
}
/// The page as the keys open it: on "Customization" A opens its list, the last page of it is this one, and A goes to its rows.
fn open(r: &Rig) {
    let l = &r.live;
    l.go("home", "", "");
    l.go("settings", "", "");
    l.form_set_page_id("customization/");
    let at = pages(r).iter().position(|p| p == PAGE).unwrap() as i32;
    l.form_look(at);
    l.form_press(at);
    assert_eq!(l.form_now().0, PAGE);
    assert_eq!(text(&field(&l.get("Forms", "current"), "level")), "rows");
}

#[test]
fn the_page_is_there_as_soon_as_there_are_two_themes() {
    for (theme, beside, there) in [
        (false, vec![], false),
        (false, vec!["sea"], true),
        (true, vec!["theme"], true),
    ] {
        let r = rig_beside(theme, &beside);
        r.live.form_set_page_id("customization/");
        let l = pages(&r);
        assert_eq!(l.contains(&PAGE.to_string()), there, "{beside:?}");
        // the pages before it are where they were, and the first one is still the one that opens
        assert_eq!(
            l[..5],
            ["dashboard", "game-page", "attract", "motion", "intro"]
        );
        // the page that holds them says the same, with the theme that is shown
        r.live.form_set_page_id("..");
        let rows = of_form(&r, "rows");
        let it = rows.iter().find(|v| text(&field(v, "id")) == PAGE);
        let named = it.map(|v| text(&field(v, "text")));
        let name = if theme { "The theme" } else { "NXE" };
        assert_eq!(named, there.then(|| name.to_string()));
    }
}

#[test]
fn the_row_offers_every_theme_and_the_chosen_one_comes() {
    let r = rig_beside(false, &["sea", "sky"]);
    open(&r);
    let all = ["NXE", "The sea", "The sky"].map(String::from).to_vec();
    assert_eq!(row(&r), (all, 0, "NXE".into()));
    // left and right turn no other row's value into a new start of the console
    r.live.form_nudge(0, 1);
    r.live.form_nudge(0, -1);
    assert_eq!(r.live.wanted(), None);
    // A opens the list on the one that is shown; A on it changes nothing
    assert_eq!(r.live.form_press(0), 0);
    r.live.form_press(0);
    assert_eq!(r.live.wanted(), None);
    r.live.form_press(0);
    r.live.form_press(2);
    assert_eq!(r.live.wanted().as_deref(), Some("sky"));

    // and back: from a theme to NXE
    let r = rig_beside(true, &["theme"]);
    open(&r);
    let both = ["NXE", "The theme"].map(String::from).to_vec();
    assert_eq!(row(&r), (both, 1, "The theme".into()));
    assert_eq!(r.live.form_press(0), 1);
    r.live.form_press(0);
    assert_eq!(r.live.wanted().as_deref(), Some("nxe"));
}

#[test]
fn a_game_that_runs_keeps_the_theme_and_the_press_is_heard_once() {
    let r = rig_beside(true, &["theme"]);
    let l = &r.live;
    l.quiet.set(false);
    let press = |busy: bool| {
        open(&r);
        let game = busy.then(|| ("1".to_string(), Instant::now()));
        *l.trial_games.borrow_mut() = game.into_iter().collect();
        l.form_press(0);
        *l.heard.borrow_mut() = None;
        l.form_press(0);
        l.heard.borrow().as_ref().map(|h| h.0.clone())
    };
    assert_eq!(press(true).as_deref(), Some("error"));
    assert_eq!(l.wanted(), None);
    assert_eq!(press(false).as_deref(), Some("accept"));
    assert_eq!(l.wanted().as_deref(), Some("nxe"));
}
