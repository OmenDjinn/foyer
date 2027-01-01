//! Tests of the page "updates": its cursor, its keys and what a press does. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::forms::items_of;
use crate::live::parts;

fn rig(what: &str) -> Rig {
    let r = rig_on("_golden-api164");
    r.live.step_updates(what);
    r.live.step_go("updates", "", "");
    r
}

impl Rig {
    fn now(&self) -> UpdatesState {
        self.live.update_page_sync();
        self.live.update_page.last.borrow().clone()
    }
    fn front(&self) -> String {
        let l = self.now();
        l.rows[l.cursor as usize].id.clone()
    }
    fn keys(&self, l: &[&str]) {
        for k in l {
            self.live.update_page_key(k);
        }
    }
    fn place(&self) -> (String, String, String) {
        let t = self.live.top();
        (t.route, t.params, t.page)
    }
}

#[test]
fn the_cursor_goes_over_buttons_and_rows() {
    let r = rig("offer");
    let l = r.now();
    assert_eq!(l.state, "ready");
    assert_eq!(l.buttons, 2);
    let ids: Vec<_> = l.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        [words::UPDATE, words::LATER, words::AUTO, words::VERSIONS]
    );
    assert_eq!(r.front(), words::UPDATE);
    r.keys(&["left", "up"]);
    assert_eq!(r.front(), words::UPDATE);
    r.keys(&["right"]);
    assert_eq!(r.front(), words::LATER);
    r.keys(&["down"]);
    assert_eq!(r.front(), words::AUTO);
    r.keys(&["down", "down"]);
    assert_eq!(r.front(), words::VERSIONS);
    r.keys(&["up", "up"]);
    assert_eq!(r.front(), words::UPDATE);
}

#[test]
fn reading_leaves_up_and_down_to_the_theme() {
    let r = rig("offer");
    r.keys(&["right", "right"]);
    assert!(r.now().reading, "right of the last button are the news");
    assert_eq!(r.front(), words::LATER);
    r.keys(&["down", "activate"]);
    assert_eq!((r.now().reading, r.front().as_str()), (true, words::LATER));
    let said = |r: &Rig| -> Vec<String> {
        r.live
            .update_page_prompts()
            .into_iter()
            .map(|p| p.0)
            .collect()
    };
    assert_eq!(said(&r), ["b"]);
    // B ends that, not the page
    r.keys(&["back"]);
    assert!(!r.now().reading);
    assert_eq!(r.place().2, PAGE);
    assert_eq!(said(&r), ["a", "rb", "b"]);
    r.keys(&["rb"]);
    assert!(r.now().reading);
    r.keys(&["lb"]);
    assert!(!r.now().reading);
    // nothing to read
    let r = rig("none");
    r.keys(&["rb"]);
    assert!(!r.now().reading);
    assert!(!r.now().news_empty.is_empty());
}

#[test]
fn a_button_that_came_under_the_cursor_is_not_pressed_by_the_same_thumb() {
    let r = rig("fetching");
    assert_eq!(r.front(), words::STOP);
    r.live.step_updates("ready");
    assert_eq!(r.front(), words::RESTART);
    r.keys(&["activate"]);
    // (a restart that is asked for in a test run says so)
    let told = |r: &Rig| format!("{:?}", r.live.get("Toasts", "items"));
    assert!(!told(&r).contains("does not restart"), "{}", told(&r));
    r.live.update_page.moved.set(None);
    r.keys(&["activate"]);
    assert!(told(&r).contains("does not restart"), "{}", told(&r));
}

#[test]
fn later_leaves_the_page_and_asks_no_more() {
    let r = rig("offer");
    r.keys(&["right", "activate"]);
    assert_ne!(r.place().2, PAGE);
    let asks = r.live.updates.asks();
    assert!(!asks, "it was put off");
}

#[test]
fn the_list_of_parts_stands_behind_its_row() {
    let r = rig("offer");
    r.keys(&["down", "down", "activate"]);
    assert_eq!(r.place().0, "settings");
    let ids: Vec<String> = items_of(&field(&r.live.get("Forms", "current"), "rows"))
        .iter()
        .map(|r| text(&field(r, "id")))
        .collect();
    assert!(ids.iter().any(|i| i == "part-lutris"), "{ids:?}");
    assert!(
        !ids.iter().any(|i| i == "parts-look" || i == "parts-auto"),
        "{ids:?}"
    );
    assert!(ids.iter().any(|i| i == "parts-reset"));
    r.live.back_pressed();
    assert_eq!(r.place().2, PAGE);
    // and the list of the Settings is the short one again
    r.live.go("settings", "", "");
    r.live.form_set_page_id(parts::LIST);
    let rows = items_of(&field(&r.live.get("Forms", "current"), "rows"));
    assert!(rows.len() <= 4, "{}", rows.len());
}

#[test]
fn a_on_updates_in_the_settings_opens_it() {
    let r = rig_on("_golden-api164");
    let l = &r.live;
    l.step_go("settings", "", "");
    let pages = items_of(&field(&l.get("Forms", "current"), "page-ids"));
    let at = pages.iter().position(|p| text(p) == parts::LIST).unwrap();
    l.form_look(at as i32);
    let rows = items_of(&field(&l.get("Forms", "current"), "rows"));
    assert!(rows.iter().all(|r| text(&field(r, "kind")) == "info"));
    assert!(rows.len() <= 4, "{}", rows.len());
    l.form_press(at as i32);
    assert_eq!(r.place().2, PAGE);
    l.update_page_key("back");
    assert_eq!(r.place().0, "settings");
    assert_eq!(text(&field(&l.get("Forms", "current"), "level")), "pages");
    assert_eq!(num(&field(&l.get("Forms", "current"), "page")) as usize, at);
    // a theme without the page keeps its list
    let r = rig_on("_golden-api134");
    r.live.step_go("updates", "", "");
    assert_eq!(r.place().0, "settings");
    assert_eq!(r.live.form_now().0, parts::LIST);
}
