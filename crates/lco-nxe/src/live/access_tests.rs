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

/// `first`: a switch stands under the choices of its page, unless the theme wants it at the top. A page of the theme sets it, too.
#[test]
fn a_dark_mode_stands_first_and_a_page_can_set_it() {
    let own = r#"[[param]]
key = "tint"
label = "Colour"
kind = "select"
default = "sea"
options = [{ id = "sea", label = "Sea" }, { id = "rose", label = "Rose" }]
section = "Movement"
[[param]]
key = "glow"
label = "Glow"
kind = "toggle"
default = true
section = "Movement"
[[param]]
key = "dark"
label = "Dark mode"
kind = "toggle"
default = false
section = "Movement""#;
    // (the page has rows of the console's, too)
    let page = |own: &str| {
        let r = rig_with(true, own);
        r.live.form_set_page_id("motion");
        let l = rows_of(&r).into_iter();
        let l: Vec<String> = l
            .map(|x| x.split('=').next().unwrap().to_string())
            .collect();
        l.join(" ")
    };
    assert_eq!(
        page(own),
        "motion tint avatar-effects avatar-rate glow dark avatar-moves"
    );
    let own = format!("{own}\nfirst = true");
    assert_eq!(
        page(&own),
        "dark motion tint avatar-effects avatar-rate glow avatar-moves"
    );

    let r = rig_with(true, &own);
    let flag = |k: &str| matches!(r.ask("Params", "flag-of", k), Value::Bool(true));
    let kept = |k: &str| {
        let t = r.settings();
        let of = t.get("themes").and_then(|t| t.get("theme"));
        let v = of.and_then(|t| t.get("params")).and_then(|p| p.get(k));
        v.and_then(|v| v.as_str()).map(String::from)
    };
    assert!(!flag("dark"));
    r.say("Params", "set", &["dark", "true"]);
    assert!(flag("dark"));
    assert_eq!(kept("dark").as_deref(), Some("true"));
    r.say("Params", "set", &["dark", "false"]);
    assert!(!flag("dark"));
    // what it does not offer changes nothing, and a choice takes none of these two words
    r.say("Params", "set", &["dark", "rose"]);
    r.say("Params", "set", &["tint", "true"]);
    r.say("Params", "set", &["nobody", "true"]);
    assert!(!flag("dark"));
    assert_eq!((kept("tint"), kept("nobody")), (None, None));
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
