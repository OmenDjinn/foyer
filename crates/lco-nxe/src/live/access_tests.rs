//! The page "Accessibility" and the text size of a theme. SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::forms::items_of;
use crate::live::own_theme_tests::{Rig, rig, rig_with};

/// The theme of the test with three text sizes and a setting of its own.
fn sizes() -> Rig {
    let own = r#"font_scales = [1.2, 1.0, 1.1, 9.0]
[[param]]
key = "bold"
label = "Bold text"
kind = "toggle"
default = false
section = "Accessibility""#;
    rig_with(true, own)
}

fn pages(r: &Rig) -> Vec<String> {
    items_of(&field(&r.live.get("Forms", "current"), "page-ids"))
        .iter()
        .map(text)
        .collect()
}
fn rows_of(r: &Rig) -> Vec<String> {
    items_of(&field(&r.live.get("Forms", "current"), "rows"))
        .iter()
        .map(|v| {
            let l = items_of(&field(v, "choices"));
            let at = num(&field(v, "selected")) as usize;
            let chosen = l.get(at).map(|c| text(&field(c, "label")));
            format!("{}={}", text(&field(v, "id")), chosen.unwrap_or_default())
        })
        .collect()
}
fn scale(r: &Rig) -> (f64, f64, String) {
    (
        (num(&r.live.get("Params", "font-scale")) * 100.0).round() / 100.0,
        (num(&r.live.get("Themes", "font-scale")) * 100.0).round() / 100.0,
        text(&r.live.get("Themes", "font-scale-text")),
    )
}

#[test]
fn the_page_is_there_for_a_theme_that_has_something_for_it() {
    for (r, there) in [(rig(false), false), (rig(true), false), (sizes(), true)] {
        r.live.form_set_page_id("customization");
        assert_eq!(pages(&r).contains(&PAGE.to_string()), there);
    }
    let r = sizes();
    r.live.form_set_page_id(PAGE);
    assert_eq!(
        rows_of(&r),
        ["text-size=100 %", "motion=As designed", "bold="]
    );
    // its own setting is not on the first page, too
    r.live.form_set_page_id("dashboard");
    assert!(!rows_of(&r).contains(&"bold=".to_string()));
}

#[test]
fn the_text_size_is_one_the_theme_has_and_stays() {
    let r = sizes();
    let l = &r.live;
    assert_eq!(
        l.text_sizes(),
        [1.0, 1.1, 1.2],
        "what cannot be is left out"
    );
    assert_eq!(scale(&r), (1.0, 1.0, "100 %".into()));
    l.form_set_page_id(PAGE);
    l.form_choose("text-size", 2);
    assert_eq!(scale(&r), (1.2, 1.2, "120 %".into()));
    assert_eq!(rows_of(&r)[0], "text-size=120 %");
    let kept = r.settings()["themes"]["theme"]["font_scale"].clone();
    assert_eq!(kept, toml::Value::Float(1.2));
    // the page of the themes steps through them
    l.text_size_step(1, false);
    assert_eq!(scale(&r).0, 1.2, "the last one");
    l.text_size_step(1, true);
    assert_eq!(scale(&r).0, 1.0);
    l.text_size_step(-1, true);
    assert_eq!(scale(&r).0, 1.2);
    l.text_size_set(1.04);
    assert_eq!(scale(&r).0, 1.0);
    // the guide over a game is told
    l.text_size_set(1.1);
    assert_eq!(l.own_settings().font_scale, 1.1);
    // a file of somebody's own words is no reason to fall over
    l.keep_in(
        &l.text_size_at(),
        KEPT,
        Some(toml::Value::String("big".into())),
    );
    assert_eq!(l.text_size(), 1.0);
}

#[test]
fn the_movement_stands_there_too() {
    let r = sizes();
    r.live.form_set_page_id(PAGE);
    r.live.form_choose("motion", 0);
    assert_eq!(r.live.motion(), 0.0);
    assert_eq!(rows_of(&r)[1], "motion=Off");
}

#[test]
fn nxe_has_one_text_size() {
    let r = rig(false);
    r.live.text_size_set(1.2);
    assert_eq!(scale(&r), (1.0, 1.0, "100 %".into()));
}
