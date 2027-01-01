use super::*;
use crate::host::{ApiHost, RecordingSink, Sink};
use crate::mock::MockServices;
use slint::Model;
use slint_interpreter::Value;
use std::rc::Rc;

/// Every member of the nine groups (63 in all: the five of E3-4a, PadTest, GuidePages, the channel group and the forms
/// facts of E3-4c), as the contract lists them.
const MEMBERS: &[(&str, &[&str])] = &[
    ("Pads", &["managed", "busy", "items"]),
    (
        "Modes",
        &[
            "available",
            "game-key",
            "state",
            "message",
            "modes",
            "suggested-name",
            "can-put-back",
        ],
    ),
    (
        "Intros",
        &["available", "section", "items", "note", "loading", "busy"],
    ),
    ("Intro", &["active", "ready", "frame", "aspect"]),
    ("Avatar", &["cards", "edit-cards", "edit-start"]),
    ("PadTest", &PADTEST_MEMBERS),
    ("Calibration", &CALIBRATION_MEMBERS),
    (
        "GuidePages",
        &[
            "sub", "items", "current", "cell", "pressed", "heading", "note", "family",
        ],
    ),
    (
        "Channels",
        &[
            "group",
            "group-label",
            "group-detail",
            "sub",
            "sub-current",
            "sub-empty",
        ],
    ),
    (
        "Forms",
        &[
            "facts-title",
            "facts",
            "facts-foot",
            "cursor-page",
            "cursor-row",
        ],
    ),
];

fn host() -> (ApiHost, Rc<RecordingSink>) {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    (h, sink)
}
fn get(s: &RecordingSink, g: &str, p: &str) -> Value {
    s.get_property(g, p)
        .unwrap_or_else(|| panic!("{g}.{p} was not set"))
}
fn text(v: Value) -> String {
    match v {
        Value::String(s) => s.to_string(),
        v => panic!("not a string: {v:?}"),
    }
}
fn flag(v: Value) -> bool {
    matches!(v, Value::Bool(true))
}
fn num(v: Value) -> f64 {
    match v {
        Value::Number(n) => n,
        v => panic!("not a number: {v:?}"),
    }
}
fn rows(v: Value) -> Vec<Value> {
    match v {
        Value::Model(m) => m.iter().collect(),
        v => panic!("not a list: {v:?}"),
    }
}
fn field(v: &Value, k: &str) -> Value {
    match v {
        Value::Struct(s) => s.get_field(k).cloned().unwrap_or(Value::Void),
        v => panic!("not a struct: {v:?}"),
    }
}

#[test]
fn every_member_of_the_four_groups_is_set_by_the_mock() {
    let (mut h, sink) = host();
    push_all(&mut h, &MockServices);
    for (g, ms) in MEMBERS {
        for m in *ms {
            assert!(sink.get_property(g, m).is_some(), "{g}.{m} was not set");
        }
    }
    for m in FRAMES_MEMBERS {
        assert!(
            sink.get_property("Frames", m).is_some(),
            "Frames.{m} was not set"
        );
    }
    let total: usize = MEMBERS.iter().map(|m| m.1.len()).sum();
    assert_eq!(total, 23 + 22 + 8 + 6 + 5 + 20); // 1.26: PadTest.highlight and Calibration (18, and 2 of 1.37)
    assert_eq!(FRAMES_MEMBERS.len(), 52);
    assert_eq!(
        sink.set_count(),
        total + 52 + 57 + 45 + 20 + 25 + 39 + 16 + 29 + 35 + 45 + 35 + 13, // 13 = Updates (1.64), 35 = Friends (1.60, 1.63), 45 = Backups (1.54), 35 = Gallery (1.42, 1.46, 1.49), 16 = ModList (1.38), 29 = ModsMenu (1.40), 57 = the members of Shaders (1.23), 45 = its game page (1.28), 20 = Downloads (1.30), 25 = Captures (1.34, 1.46, 1.49), 39 = Nexus (1.31, 1.32), set by the mock too
        "no member is set twice or extra"
    );
}

/// The members of `api.slint`'s `Frames`, read from the source: `FRAMES_MEMBERS` lists every one and no other.
#[test]
fn the_frames_member_list_is_the_slint_global() {
    let src = include_str!("../../../themes/lco/api.slint");
    let at = src.find("export global Frames {").expect("Frames");
    let body = &src[at..at + src[at..].find("\n}\n").unwrap()];
    let mut found: Vec<&str> = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix("in property <"))
        .filter_map(|l| l.split_once("> "))
        .map(|(_, r)| r.split([':', ';']).next().unwrap().trim())
        .collect();
    found.sort_unstable();
    let mut have = FRAMES_MEMBERS.to_vec();
    have.sort_unstable();
    assert_eq!(found, have);
    // every member is one `apply` knows, by its part
    let mut st = FramesState::default();
    let mock = MockServices.frames();
    assert!(st != mock);
    let parts = [
        FramesPart::Flag("available", true),
        FramesPart::Text("note", "x".into()),
        FramesPart::Int("selected", 3),
        FramesPart::Float("vrr-at", 0.5),
        FramesPart::Picture(Image::default()),
        FramesPart::Sessions(mock.sessions.clone()),
        FramesPart::Games(mock.games.clone()),
        FramesPart::Tiles(mock.tiles.clone()),
        FramesPart::Ticks("chart-y", mock.chart_y.clone()),
        FramesPart::Words("meta", mock.meta.clone()),
        FramesPart::Bars(mock.histogram.clone()),
        FramesPart::Compare(mock.compare.clone()),
    ];
    for p in &parts {
        assert!(st.apply(p), "{p:?}");
    }
    assert!(!st.apply(&FramesPart::Flag("nothing", true)));
    assert!(!st.apply(&FramesPart::Text("available", "x".into())));
    assert_eq!(st.selected, 3);
    assert_eq!(st.sessions.len(), 2);
}

#[test]
fn frames_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_frames(&mut h, &MockServices.frames());
    assert!(flag(get(&s, "Frames", "available")));
    assert_eq!(text(get(&s, "Frames", "title")), "1 game · 2 sessions");
    let r = rows(get(&s, "Frames", "sessions"));
    assert_eq!(r.len(), 2);
    assert_eq!(text(field(&r[0], "fps-text")), "141 fps");
    assert!(flag(field(&r[1], "live")));
    assert_eq!(num(field(&r[1], "level")), 1.0);
    let g = rows(get(&s, "Frames", "games"));
    assert_eq!(text(field(&g[0], "header")), "Mock Game · 2");
    assert_eq!(num(get(&s, "Frames", "selected")), 0.0);
    assert_eq!(num(get(&s, "Frames", "cursor-row")), 1.0);
    assert_eq!(rows(get(&s, "Frames", "chart-y")).len(), 2);
    assert_eq!(rows(get(&s, "Frames", "histogram")).len(), 3);
    let c = rows(get(&s, "Frames", "compare"));
    assert_eq!(rows(field(&c[0], "values")).len(), 2);
    assert!(flag(get(&s, "Frames", "has-hero")));
    match get(&s, "Frames", "hero") {
        Value::Image(i) => assert_eq!((i.size().width, i.size().height), (16, 9)),
        v => panic!("{v:?}"),
    }
}

#[test]
fn no_services_blank_the_frames_page() {
    let (mut h, s) = host();
    push_frames(&mut h, &NoServices.frames());
    for m in FRAMES_MEMBERS {
        assert!(s.get_property("Frames", m).is_some(), "Frames.{m}");
    }
    assert_eq!(num(get(&s, "Frames", "selected")), -1.0);
    assert_eq!(num(get(&s, "Frames", "open-game")), -1.0);
    assert_eq!(num(get(&s, "Frames", "vrr-level")), -1.0);
    assert_eq!(num(get(&s, "Frames", "verdict-level")), -1.0);
    assert_eq!(num(get(&s, "Frames", "cursor-row")), 0.0);
    assert!(rows(get(&s, "Frames", "sessions")).is_empty());
}

#[test]
fn a_part_sends_one_member_and_the_same_part_again_nothing() {
    let (mut h, s) = host();
    let m = MockServices.frames();
    let parts = [
        FramesPart::Flag("loading", true),
        FramesPart::Text("heading", "H".into()),
        FramesPart::Int("selected", 2),
        FramesPart::Float("vrr-low", 0.25),
        FramesPart::Sessions(m.sessions.clone()),
        FramesPart::Picture(m.hero.clone()),
    ];
    for p in &parts {
        push_frames_part(&mut h, p);
    }
    assert_eq!(s.set_count(), parts.len(), "one send per part");
    for p in &parts {
        push_frames_part(&mut h, p);
    }
    assert_eq!(s.set_count(), parts.len(), "an unchanged part is not sent");
    assert_eq!(num(get(&s, "Frames", "selected")), 2.0);
    assert_eq!(num(get(&s, "Frames", "vrr-low")), 0.25);
}

#[test]
fn pads_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_pads(&mut h, &MockServices.pads());
    assert!(flag(get(&s, "Pads", "managed")));
    assert!(flag(get(&s, "Pads", "busy")));
    let r = rows(get(&s, "Pads", "items"));
    assert_eq!(r.len(), 2);
    assert_eq!(text(field(&r[0], "id")), "pad-1");
    assert_eq!(text(field(&r[0], "name")), "Mock Pad One");
    assert_eq!(text(field(&r[0], "kind")), "xbox");
    assert!(flag(field(&r[0], "connected")));
    assert_eq!(num(field(&r[0], "battery")), 80.0);
    assert!(!flag(field(&r[1], "connected")));
    assert_eq!(num(field(&r[1], "battery")), -1.0);
}

#[test]
fn modes_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_modes(&mut h, &MockServices.modes());
    assert!(flag(get(&s, "Modes", "available")));
    assert_eq!(text(get(&s, "Modes", "game-key")), "g1-mock");
    assert_eq!(text(get(&s, "Modes", "state")), "ready");
    assert_eq!(text(get(&s, "Modes", "message")), "Performance is on");
    assert_eq!(text(get(&s, "Modes", "suggested-name")), "Balanced");
    assert!(flag(get(&s, "Modes", "can-put-back")));
    let r = rows(get(&s, "Modes", "modes"));
    assert_eq!(r.len(), 2);
    assert_eq!(text(field(&r[0], "id")), "m1");
    assert_eq!(text(field(&r[1], "name")), "Fidelity");
    assert!(flag(field(&r[0], "on-now")) && !flag(field(&r[1], "on-now")));
    assert!(flag(field(&r[0], "last-used")));
    assert_eq!(text(field(&r[1], "when-text")), "13 December 2026, 09:05");
}

#[test]
fn intros_and_the_film_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_intros(&mut h, &MockServices.intros());
    push_intro(&mut h, &MockServices.intro());
    assert!(flag(get(&s, "Intros", "available")));
    assert_eq!(num(get(&s, "Intros", "section")), 2.0);
    assert_eq!(text(get(&s, "Intros", "note")), "The store has none.");
    assert!(flag(get(&s, "Intros", "loading")) && flag(get(&s, "Intros", "busy")));
    let r = rows(get(&s, "Intros", "items"));
    assert_eq!(r.len(), 1);
    assert_eq!(text(field(&r[0], "title")), "Mock Intro");
    assert_eq!(text(field(&r[0], "by")), "Someone");
    assert_eq!(text(field(&r[0], "detail")), "0:12, 340 likes");
    assert!(flag(field(&r[0], "has-image")) && flag(field(&r[0], "on")));
    assert!(flag(field(&r[0], "have")));
    assert_eq!(text(field(&r[0], "line")), "Mock Intro by Someone");
    assert!(flag(get(&s, "Intro", "active")) && flag(get(&s, "Intro", "ready")));
    assert_eq!(num(get(&s, "Intro", "aspect")), 2.0);
    match get(&s, "Intro", "frame") {
        Value::Image(i) => assert_eq!((i.size().width, i.size().height), (8, 4)),
        v => panic!("{v:?}"),
    }
}

#[test]
fn the_avatar_pages_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_avatar_pages(&mut h, &MockServices.avatar_pages());
    let c = rows(get(&s, "Avatar", "cards"));
    assert_eq!(c.len(), 1);
    assert_eq!(text(field(&c[0], "id")), "me");
    assert_eq!(text(field(&c[0], "number-key")), "games");
    assert_eq!(text(field(&c[0], "action")), "editor");
    let e = rows(get(&s, "Avatar", "edit-cards"));
    assert_eq!(e.len(), 1);
    assert_eq!(text(field(&e[0], "sign")), "restart");
    assert!(flag(field(&e[0], "enabled")) && flag(field(&e[0], "mirrored")));
    assert_eq!(rows(field(&e[0], "parts")).len(), 2);
    assert_eq!(num(get(&s, "Avatar", "edit-start")), 1.0);
}

/// The members of a global of `api.slint`, read from the source (`in property` lines).
fn slint_members(global: &str) -> Vec<String> {
    let src = include_str!("../../../themes/lco/api.slint");
    let at = src
        .find(&format!("export global {global} {{"))
        .unwrap_or_else(|| panic!("{global}"));
    let body = &src[at..at + src[at..].find("\n}\n").unwrap()];
    let mut v: Vec<String> = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix("in property <"))
        .filter_map(|l| l.split_once("> "))
        .map(|(_, r)| r.split([':', ';']).next().unwrap().trim().to_string())
        .collect();
    v.sort();
    v
}

#[test]
fn the_padtest_member_list_is_the_slint_global() {
    let mut have: Vec<String> = PADTEST_MEMBERS.iter().map(|s| s.to_string()).collect();
    have.sort();
    assert_eq!(slint_members("PadTest"), have);
    // every member is one `apply` knows, by its part
    let mut st = PadTestState::default();
    let mock = MockServices.pad_test();
    assert!(st != mock);
    for p in [
        PadTestPart::Flag("active", true),
        PadTestPart::Flag("show-zones", true),
        PadTestPart::Text("title", "T".into()),
        PadTestPart::Text("family", "playstation".into()),
        PadTestPart::Text("model", "ds4".into()),
        PadTestPart::Text("highlight", "left".into()),
        PadTestPart::Int("buttons", 5),
        PadTestPart::Float("lx", 0.5),
        PadTestPart::Float("ly", 0.5),
        PadTestPart::Float("rx", 0.5),
        PadTestPart::Float("ry", 0.5),
        PadTestPart::Float("l-mag", 0.5),
        PadTestPart::Float("r-mag", 0.5),
        PadTestPart::Float("lt", 0.5),
        PadTestPart::Float("rt", 0.5),
        PadTestPart::Float("dz-l-inner", 0.5),
        PadTestPart::Float("dz-l-outer", 0.5),
        PadTestPart::Float("dz-r-inner", 0.5),
        PadTestPart::Float("dz-r-outer", 0.5),
        PadTestPart::Float("dz-lt", 0.5),
        PadTestPart::Float("dz-rt", 0.5),
        PadTestPart::Float("leave", 0.5),
    ] {
        assert!(st.apply(&p), "{p:?}");
    }
    assert!(!st.apply(&PadTestPart::Flag("nothing", true)));
    assert!(!st.apply(&PadTestPart::Float("buttons", 1.0)));
    assert_eq!(st.buttons, 5);
    assert_eq!(st.dz_rt, 0.5);
    assert_eq!(st.highlight, "left");
}

#[test]
fn the_calibration_member_list_is_the_slint_global() {
    let mut have: Vec<String> = CALIBRATION_MEMBERS.iter().map(|s| s.to_string()).collect();
    have.sort();
    assert_eq!(slint_members("Calibration"), have);
    // the mock differs from the defaults in every member, and a push sends every one
    let mock = MockServices.calibration();
    assert!(mock != CalibrationState::default());
    let (mut h, sink) = host();
    push_calibration(&mut h, &mock);
    let sent: Vec<String> = sink
        .sets
        .borrow()
        .iter()
        .map(|((g, p), _)| format!("{g}.{p}"))
        .filter(|k| k.starts_with("Calibration."))
        .collect();
    assert_eq!(sent.len(), CALIBRATION_MEMBERS.len(), "{sent:?}");
}

#[test]
fn the_group_member_lists_are_the_slint_globals() {
    for (g, ms) in MEMBERS
        .iter()
        .filter(|m| matches!(m.0, "GuidePages" | "PadTest"))
    {
        let mut have: Vec<String> = ms.iter().map(|s| s.to_string()).collect();
        have.sort();
        assert_eq!(&slint_members(g), &have, "{g}");
    }
}

#[test]
fn the_padtest_state_comes_out_member_by_member() {
    let (mut h, s) = host();
    push_pad_test(&mut h, &MockServices.pad_test());
    assert!(flag(get(&s, "PadTest", "active")));
    assert_eq!(text(get(&s, "PadTest", "title")), "Mock Pad");
    assert_eq!(text(get(&s, "PadTest", "family")), "playstation");
    assert_eq!(text(get(&s, "PadTest", "model")), "dualsense");
    assert_eq!(num(get(&s, "PadTest", "buttons")), 5.0);
    for (m, x) in [
        ("lx", 0.5),
        ("ly", -0.25),
        ("rx", -0.5),
        ("ry", 0.75),
        ("l-mag", 0.56),
        ("r-mag", 0.9),
        ("lt", 0.25),
        ("rt", 1.0),
        ("dz-l-inner", 0.125),
        ("dz-l-outer", 0.875),
        ("dz-r-inner", 0.25),
        ("dz-r-outer", 0.75),
        ("dz-lt", 0.0625),
        ("dz-rt", 0.125),
        ("leave", 0.5),
    ] {
        assert!((num(get(&s, "PadTest", m)) - x).abs() < 1e-6, "{m}");
    }
    assert!(flag(get(&s, "PadTest", "show-zones")));
}

#[test]
fn a_padtest_part_sends_one_member_and_the_same_part_again_nothing() {
    let (mut h, s) = host();
    let parts = [
        PadTestPart::Flag("active", true),
        PadTestPart::Text("title", "P".into()),
        PadTestPart::Int("buttons", 3),
        PadTestPart::Float("lx", 0.5),
    ];
    for p in &parts {
        push_pad_test_part(&mut h, p);
    }
    assert_eq!(s.set_count(), parts.len(), "one send per part");
    for p in &parts {
        push_pad_test_part(&mut h, p);
    }
    assert_eq!(s.set_count(), parts.len(), "an unchanged part is not sent");
    assert_eq!(num(get(&s, "PadTest", "buttons")), 3.0);
    assert_eq!(num(get(&s, "PadTest", "lx")), 0.5);
}

#[test]
fn the_guide_pages_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_guide_pages(&mut h, &MockServices.guide_pages());
    assert_eq!(text(get(&s, "GuidePages", "sub")), "order");
    assert_eq!(num(get(&s, "GuidePages", "current")), 1.0);
    assert_eq!(num(get(&s, "GuidePages", "cell")), 2.0);
    assert!(flag(get(&s, "GuidePages", "pressed")));
    assert_eq!(text(get(&s, "GuidePages", "heading")), "Controller order");
    assert_eq!(text(get(&s, "GuidePages", "note")), "Moved up");
    assert_eq!(text(get(&s, "GuidePages", "family")), "playstation");
    let r = rows(get(&s, "GuidePages", "items"));
    assert_eq!(r.len(), 2);
    assert_eq!(text(field(&r[0], "id")), "pad-1");
    assert_eq!(text(field(&r[0], "label")), "Mock Pad One");
    assert_eq!(text(field(&r[0], "detail")), "Player 1");
    assert!(flag(field(&r[0], "enabled")) && !flag(field(&r[0], "off")));
    assert!(flag(field(&r[0], "pad")) && flag(field(&r[0], "wireless")));
    assert!(flag(field(&r[0], "down")) && flag(field(&r[0], "ident")));
    assert!(flag(field(&r[1], "up")) && flag(field(&r[1], "off")));
    assert_eq!(num(field(&r[1], "slot")), 1.0);
    assert_eq!(text(field(&r[1], "family")), "playstation");
}

#[test]
fn the_channel_group_comes_out_as_the_state_says() {
    let (mut h, s) = host();
    push_channel_group(&mut h, &MockServices.channel_group());
    assert_eq!(text(get(&s, "Channels", "group")), "recent");
    assert_eq!(text(get(&s, "Channels", "group-label")), "Recent");
    assert_eq!(
        text(get(&s, "Channels", "group-detail")),
        "What you played last"
    );
    assert_eq!(num(get(&s, "Channels", "sub-current")), 1.0);
    let r = rows(get(&s, "Channels", "sub"));
    assert_eq!(r.len(), 1);
    assert_eq!(text(field(&r[0], "id")), "sub-1");
    assert_eq!(text(field(&r[0], "count-text")), "2 games");
    let items = rows(field(&r[0], "items"));
    assert_eq!(items.len(), 2);
    assert_eq!(text(field(&items[1], "id")), "b");
    assert!(flag(field(&items[0], "has-game")));
    assert_eq!(
        text(field(&field(&items[0], "game"), "key")).is_empty(),
        false
    );
    let e = get(&s, "Channels", "sub-empty");
    assert_eq!(text(field(&e, "empty-reason")), "none");
    assert_eq!(text(field(&e, "empty-label")), "Nothing here");
    assert_eq!(text(field(&e, "empty-detail")), "Play something");
}

#[test]
fn the_forms_facts_come_out_as_the_state_says() {
    let (mut h, s) = host();
    push_forms_facts(&mut h, &MockServices.forms_facts());
    assert_eq!(text(get(&s, "Forms", "facts-title")), "Facts");
    assert_eq!(text(get(&s, "Forms", "facts-foot")), "Last seen today");
    assert_eq!(text(get(&s, "Forms", "cursor-page")), "pad-test");
    assert_eq!(num(get(&s, "Forms", "cursor-row")), 2.0);
    let r = rows(get(&s, "Forms", "facts"));
    assert_eq!(r.len(), 2);
    assert_eq!(text(field(&r[0], "key")), "name");
    assert_eq!(text(field(&r[0], "label")), "Name");
    assert_eq!(text(field(&r[0], "value")), "Mock Pad");
    assert_eq!(text(field(&r[0], "note")), "a note");
    assert_eq!(text(field(&r[1], "kind")), "number");
    let f = get(&s, "Forms", "current");
    assert_eq!(text(field(&f, "id")), "mock-form");
    assert_eq!(num(field(&f, "page")), 1.0);
    assert_eq!(num(field(&f, "sub-row")), 3.0);
    assert_eq!(rows(field(&f, "rows")).len(), 1);
    assert_eq!(rows(field(&f, "pages")).len(), 2);
}

#[test]
fn no_services_forms_current_is_the_default_form() {
    let (mut h, s) = host();
    push_forms_facts(&mut h, &NoServices.forms_facts());
    let f = get(&s, "Forms", "current");
    assert_eq!(text(field(&f, "id")), "");
    assert_eq!(num(field(&f, "sub-row")), -1.0);
    assert_eq!(rows(field(&f, "rows")).len(), 0);
}

#[test]
fn no_services_set_the_e3_4c_groups_to_their_slint_defaults() {
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    assert!(!flag(get(&s, "PadTest", "active")));
    assert_eq!(text(get(&s, "PadTest", "family")), "xbox");
    assert_eq!(text(get(&s, "PadTest", "model")), "xbox");
    assert_eq!(num(get(&s, "PadTest", "dz-l-outer")), 1.0);
    assert_eq!(num(get(&s, "PadTest", "dz-r-outer")), 1.0);
    assert_eq!(num(get(&s, "PadTest", "buttons")), 0.0);
    assert_eq!(text(get(&s, "GuidePages", "sub")), "");
    assert_eq!(text(get(&s, "GuidePages", "family")), "xbox");
    assert!(rows(get(&s, "GuidePages", "items")).is_empty());
    assert_eq!(text(get(&s, "Channels", "group")), "");
    assert!(rows(get(&s, "Channels", "sub")).is_empty());
    assert_eq!(num(get(&s, "Channels", "sub-current")), 0.0);
    assert_eq!(text(field(&get(&s, "Channels", "sub-empty"), "id")), "");
    assert_eq!(num(get(&s, "Forms", "cursor-row")), -1.0);
    assert_eq!(text(get(&s, "Forms", "cursor-page")), "");
    assert!(rows(get(&s, "Forms", "facts")).is_empty());
}

#[test]
fn no_services_set_every_member_to_its_default() {
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    for (g, ms) in MEMBERS {
        for m in *ms {
            assert!(s.get_property(g, m).is_some(), "{g}.{m} was not set");
        }
    }
    assert!(!flag(get(&s, "Pads", "managed")));
    assert!(rows(get(&s, "Pads", "items")).is_empty());
    assert_eq!(text(get(&s, "Modes", "state")), "");
    assert!(rows(get(&s, "Modes", "modes")).is_empty());
    assert!(!flag(get(&s, "Intros", "available")));
    assert!(rows(get(&s, "Intros", "items")).is_empty());
    assert!(!flag(get(&s, "Intro", "active")));
    assert!((num(get(&s, "Intro", "aspect")) - 16.0 / 9.0).abs() < 1e-6);
    assert!(rows(get(&s, "Avatar", "cards")).is_empty());
    assert_eq!(num(get(&s, "Avatar", "edit-start")), 0.0);
}

#[test]
fn the_same_state_again_writes_nothing() {
    let (mut h, s) = host();
    let (p, m, i, f, a, fr) = (
        MockServices.pads(),
        MockServices.modes(),
        MockServices.intros(),
        MockServices.intro(),
        MockServices.avatar_pages(),
        MockServices.frames(),
    );
    let all = |h: &mut ApiHost| {
        push_pads(h, &p);
        push_modes(h, &m);
        push_intros(h, &i);
        push_intro(h, &f);
        push_avatar_pages(h, &a);
        push_frames(h, &fr);
    };
    all(&mut h);
    let n = s.set_count();
    all(&mut h);
    assert_eq!(s.set_count(), n, "an unchanged state was written again");
}

// ---- E3-5a: Attract, Music, Online, Saves, Profile, Creations ----

const ATTRACT_MEMBERS: &[&str] = &[
    "active",
    "mode",
    "item",
    "clock-text",
    "elapsed-s",
    "lower",
    "upper",
    "lower-frame",
    "upper-frame",
    "upper-shown",
    "blend-ms",
    "covered",
    "name-shown",
    "name-ms",
    "clock-shown",
    "shade-shown",
    "keys-shown",
    "swapped",
    "light",
    "drift-x",
    "drift-y",
    "drift-ms",
];
const ONLINE_MEMBERS: &[&str] = &[
    "available",
    "allowed",
    "trailers",
    "busy",
    "game-key",
    "players",
    "players-text",
    "news",
    "shot",
    "has-shot",
    "shot-index",
];
const SAVES_MEMBERS: &[&str] = &[
    "available",
    "enabled",
    "after-play",
    "game-key",
    "title",
    "state",
    "message",
    "busy",
    "backups",
];
const PROFILE_MEMBERS: &[&str] = &[
    "games-line",
    "last-line",
    "first-fact-line",
    "name",
    "initial",
    "picture",
    "has-picture",
    "facts",
    "last",
    "has-last",
    "fact",
    "fact-several",
    "fact-line",
    "card",
    "says",
    "bars",
    "rows",
];
const CREATIONS_MEMBERS: &[&str] = &["list", "in-own", "shelf"];

fn all_set(s: &RecordingSink, g: &str, ms: &[&str]) {
    for m in ms {
        assert!(s.get_property(g, m).is_some(), "{g}.{m} was not set");
    }
}

#[test]
fn the_mock_sets_every_member_of_attract() {
    let (mut h, s) = host();
    push_attract(&mut h, &MockServices.attract());
    all_set(&s, "Attract", ATTRACT_MEMBERS);
    assert!(flag(get(&s, "Attract", "active")));
    assert_eq!(text(get(&s, "Attract", "mode")), "slideshow");
    assert_eq!(text(get(&s, "Attract", "clock-text")), "21:05");
    assert_eq!(num(get(&s, "Attract", "elapsed-s")), 7.0);
    assert!(!text(field(&get(&s, "Attract", "item"), "about")).is_empty());
}

#[test]
fn an_attract_part_is_one_member() {
    let (mut h, s) = host();
    push_attract_part(&mut h, &AttractPart::ClockText("9:00".into()));
    assert_eq!(s.set_count(), 1);
    assert_eq!(text(get(&s, "Attract", "clock-text")), "9:00");
    let mut st = AttractState::default();
    st.apply(&AttractPart::ElapsedS(4));
    st.apply(&AttractPart::Mode("m".into()));
    assert_eq!((st.elapsed_s, st.mode.as_str()), (4, "m"));
    // 1.61: a picture of a trailer goes alone, 60 times a second
    push_attract_part(&mut h, &AttractPart::UpperFrame(Image::default()));
    assert_eq!(s.set_count(), 2);
    st.apply(&AttractPart::Upper(Box::new(AttractLayer {
        key: "g2".into(),
        film: true,
        ..Default::default()
    })));
    st.apply(&AttractPart::UpperShown(true));
    assert!(st.upper.film && st.upper_shown && st.lower.key.is_empty());
}

#[test]
fn the_mock_sets_every_member_of_music() {
    let (mut h, s) = host();
    push_music(&mut h, &MockServices.music());
    all_set(&s, "Music", MUSIC_MEMBERS);
    assert_eq!(MUSIC_MEMBERS.len(), 24);
    assert_eq!(text(get(&s, "Music", "title")), "Mock Song");
    assert_eq!(
        text(get(&s, "Music", "byline")),
        "Mock Band   \u{b7}   Mock Album"
    );
    assert_eq!(rows(get(&s, "Music", "items")).len(), 1);
    assert!(flag(get(&s, "Music", "game-music")));
}

#[test]
fn a_music_part_is_one_member_and_apply_knows_it() {
    let (mut h, s) = host();
    push_music_part(&mut h, &MusicPart::Text("at", "0:09".into()));
    push_music_part(&mut h, &MusicPart::Float("part", 0.5));
    assert_eq!(s.set_count(), 2);
    let mut st = MusicState::default();
    assert!(st.apply(&MusicPart::Text("at", "0:09".into())));
    assert!(st.apply(&MusicPart::Float("volume", 0.4)));
    assert!(st.apply(&MusicPart::Flag("shuffled", true)));
    assert!(st.apply(&MusicPart::Int("again", 2)));
    assert!(st.apply(&MusicPart::Text("byline", "x".into())));
    assert!(!st.apply(&MusicPart::Flag("nothing", true)));
    assert_eq!(
        (st.at.as_str(), st.volume, st.shuffle, st.again),
        ("0:09", 0.4, true, 2)
    );
}

#[test]
fn the_mock_sets_every_member_of_online() {
    let (mut h, s) = host();
    push_online(&mut h, &MockServices.online());
    all_set(&s, "Online", ONLINE_MEMBERS);
    assert!(!flag(get(&s, "Online", "trailers")));
    assert_eq!(num(get(&s, "Online", "players")), 1234.0);
    assert_eq!(num(get(&s, "Online", "shot-index")), 2.0);
    assert_eq!(rows(get(&s, "Online", "news")).len(), 1);
}

#[test]
fn the_mock_sets_every_member_of_saves() {
    let (mut h, s) = host();
    push_saves(&mut h, &MockServices.saves());
    all_set(&s, "Saves", SAVES_MEMBERS);
    assert_eq!(text(get(&s, "Saves", "state")), "ready");
    assert_eq!(rows(get(&s, "Saves", "backups")).len(), 1);
}

#[test]
fn the_mock_sets_every_member_of_profile_and_leaves_the_guide_tabs_to_their_owner() {
    let (mut h, s) = host();
    push_profile(&mut h, &MockServices.profile());
    all_set(&s, "Profile", PROFILE_MEMBERS);
    // E3-5f.1: one owner per host (Live's guide_menu(), the Hub's push_figures), never push_profile
    assert!(s.get_property("GuideMenu", "tabs").is_none());
    assert_eq!(text(get(&s, "Profile", "name")), "Mock Player");
    assert_eq!(rows(get(&s, "Profile", "facts")).len(), 2);
    assert!(flag(get(&s, "Profile", "fact-several")));
    assert!(!text(get(&s, "Profile", "first-fact-line")).is_empty());
    assert_eq!(text(get(&s, "Profile", "fact-line")), "12 games");
    assert_eq!(rows(get(&s, "Profile", "card")).len(), 1);
    push_profile_word(&mut h, "games-line", "x games");
    assert_eq!(text(get(&s, "Profile", "games-line")), "x games");
}

#[test]
fn the_mock_sets_every_member_of_creations() {
    let (mut h, s) = host();
    push_creations(&mut h, &MockServices.creations());
    all_set(&s, "Creations", CREATIONS_MEMBERS);
    assert_eq!(num(get(&s, "Creations", "in-own")), 3.0);
    assert_eq!(rows(get(&s, "Creations", "list")).len(), 1);
}

#[test]
fn no_services_hand_over_the_e3_5a_defaults_and_push_all_leaves_them_alone() {
    assert!(!NoServices.attract().active);
    assert_eq!(NoServices.attract().mode, "video");
    assert!(NoServices.music().items.is_empty());
    assert!(NoServices.profile().facts.is_empty());
    // the Hub pushes its own values of these groups: push_all must not touch them
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    let six = [
        "Attract",
        "Music",
        "Online",
        "Saves",
        "Profile",
        "Creations",
    ];
    let touched: Vec<String> = s
        .sets
        .borrow()
        .iter()
        .filter(|((g, _), _)| six.contains(&g.as_str()))
        .map(|((g, p), _)| format!("{g}.{p}"))
        .collect();
    assert!(touched.is_empty(), "push_all set {touched:?}");
    assert!(s.set_count() > 0, "push_all set nothing at all");
}

// ---- E3-5b.1: the page family ----

#[test]
fn the_mock_sets_every_member_of_the_page_family() {
    let m = MockServices;
    let (mut h, s) = host();
    push_library_page(&mut h, &m.library_page());
    all_set(&s, "Library", LIBRARY_MEMBERS);
    assert_eq!(num(get(&s, "Library", "selected-index")), 4.0);
    assert_eq!(rows(get(&s, "Library", "rows")).len(), 2);
    assert_eq!(rows(get(&s, "Library", "collection-list")).len(), 2);
    assert_eq!(text(get(&s, "Library", "view-title")), "All games");
    push_scenery_state(&mut h, &m.scenery());
    all_set(&s, "Scenery", SCENERY_MEMBERS);
    assert_eq!(num(get(&s, "Scenery", "art-revision")), 3.0);
    push_wide(&mut h, &m.wide());
    all_set(&s, "WideCovers", WIDE_MEMBERS);
    assert_eq!(rows(get(&s, "WideCovers", "items")).len(), 1);
    push_logo_view(&mut h, &m.logo_editor());
    all_set(&s, "LogoEditor", LOGO_EDITOR_MEMBERS);
    assert!(flag(get(&s, "LogoEditor", "gliding")));
    push_artwork_state(&mut h, &m.artwork());
    all_set(&s, "Artwork", ARTWORK_MEMBERS);
    assert_eq!(rows(get(&s, "Artwork", "items")).len(), 1);
    push_video_state(&mut h, &m.video());
    all_set(&s, "Video", VIDEO_MEMBERS);
    assert_eq!(text(get(&s, "Video", "kind")), "trailer");
    push_picker(&mut h, &m.picker());
    all_set(&s, "Picker", PICKER_MEMBERS);
    assert_eq!(text(get(&s, "Picker", "title")), "Add to");
    push_search_page(&mut h, &m.search_page());
    all_set(&s, "Search", SEARCH_MEMBERS);
    assert_eq!(rows(get(&s, "Search", "results")).len(), 1);
    push_game_page_words(&mut h, &m.game_page_words());
    all_set(&s, "GamePage", GAME_PAGE_MEMBERS);
    assert_eq!(num(get(&s, "GamePage", "fresh")), 4.0);
    push_decks_state(&mut h, &m.decks());
    all_set(&s, "Decks", DECKS_MEMBERS);
    assert_eq!(num(get(&s, "Decks", "revision")), 5.0);
    push_params_page(&mut h, &m.params_page());
    all_set(&s, "Params", PARAMS_MEMBERS);
    assert_eq!(rows(get(&s, "Params", "items")).len(), 1);
}

#[test]
fn a_part_sends_one_member_and_applies_to_its_state() {
    let (mut h, s) = host();
    push_video_part(&mut h, &VideoPart::Fade(0.25));
    assert_eq!(s.set_count(), 1);
    assert!((num(get(&s, "Video", "fade")) - 0.25).abs() < 1e-6);
    let mut st = VideoState::default();
    VideoPart::Ready(true).apply(&mut st);
    assert!(st.ready);
    assert_eq!(VideoPart::Ready(true).member(), "ready");
    // every list of members names each member once
    for ms in [
        LIBRARY_MEMBERS,
        SCENERY_MEMBERS,
        LOGO_EDITOR_MEMBERS,
        ARTWORK_MEMBERS,
        VIDEO_MEMBERS,
        PICKER_MEMBERS,
        SEARCH_MEMBERS,
        PARAMS_MEMBERS,
    ] {
        let mut v = ms.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), ms.len());
    }
}

#[test]
fn library_selected_index_always_lands() {
    // `selected-index` is in-out: the theme moves it; a put of the same number as before must still reach the instance
    let (mut h, s) = host();
    push_library_part(&mut h, &LibraryPart::SelectedIndex(5));
    assert_eq!(num(get(&s, "Library", "selected-index")), 5.0);
    // the theme moved it to 7 on its own
    s.set_property("Library", "selected-index", Value::Number(7.0))
        .unwrap();
    push_library_part(&mut h, &LibraryPart::SelectedIndex(5));
    assert_eq!(num(get(&s, "Library", "selected-index")), 5.0);
}

#[test]
fn no_services_hand_over_the_page_family_defaults() {
    assert!(NoServices.library_page().rows.is_empty());
    assert_eq!(NoServices.library_page().selected_in_section, -1);
    assert!(NoServices.picker().items.is_empty());
    assert!((NoServices.video().aspect - 1.7778).abs() < 1e-4);
    assert!(NoServices.search_page().results.is_empty());
    assert!(NoServices.params_page().items.is_empty());
}

// ---- E3-5b.2b: the shell family (Nav, Lco) ----

#[test]
fn the_mock_sets_every_member_of_nav_and_lco() {
    let m = MockServices;
    let (mut h, s) = host();
    push_nav_words(&mut h, &m.nav_words());
    all_set(&s, "Nav", NAV_MEMBERS);
    assert_eq!(NAV_MEMBERS.len(), 13);
    assert_eq!(text(get(&s, "Nav", "route")), "library");
    assert_eq!(num(get(&s, "Nav", "stack-depth")), 3.0);
    assert!(flag(get(&s, "Nav", "can-back")));
    assert_eq!(num(get(&s, "Nav", "focus-gen")), 7.0);
    assert_eq!(text(get(&s, "Nav", "layer-params")), "lay");
    push_lco_words(&mut h, &m.lco_words());
    all_set(&s, "Lco", LCO_MEMBERS);
    assert_eq!(LCO_MEMBERS.len(), 12);
    assert_eq!(num(get(&s, "Lco", "screen-w")), 1920.0);
    assert_eq!(num(get(&s, "Lco", "design-width")), 1920.0);
    assert_eq!(text(get(&s, "Lco", "app-version")), "1.2.3");
    assert_eq!(rows(get(&s, "Lco", "features")).len(), 2);
    assert!(flag(get(&s, "Lco", "starting")) && flag(get(&s, "Lco", "returning")));
    assert_eq!(text(get(&s, "Lco", "arriving")), "in");
    assert!(flag(get(&s, "Lco", "entering")));
}

#[test]
fn a_shell_part_sends_one_member_and_applies_to_its_state() {
    let (mut h, s) = host();
    push_nav_part(&mut h, &NavPart::Route("settings".into()));
    assert_eq!(s.set_count(), 1);
    assert_eq!(text(get(&s, "Nav", "route")), "settings");
    push_lco_part(&mut h, &LcoPart::Scale(1.5));
    assert_eq!(s.set_count(), 2);
    let mut st = NavWords::default();
    NavPart::CanBack(true).apply(&mut st);
    assert!(st.can_back);
    assert_eq!(LcoPart::Starting(true).member(), "starting");
    for ms in [NAV_MEMBERS, LCO_MEMBERS] {
        let mut v = ms.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), ms.len());
    }
    // the same word again sends nothing
    push_nav_part(&mut h, &NavPart::Route("settings".into()));
    assert_eq!(s.set_count(), 2);
}

#[test]
fn no_services_hand_over_the_shell_defaults() {
    assert_eq!(NoServices.nav_words().route, "home");
    assert_eq!(NoServices.nav_words().stack_depth, 1);
    assert_eq!(NoServices.nav_words().layer, "none");
    assert_eq!(NoServices.lco_words().scale, 1.0);
    assert_eq!(NoServices.lco_words().design_height, 1080);
    // push_all leaves them to the Hub
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    assert!(s.get_property("Nav", "route").is_none());
}

// ---- E3-5b.2b part 2: Motion, System, Session, Dialog, Toasts ----

#[test]
fn the_mock_sets_every_member_of_motion_and_system() {
    let m = MockServices;
    let (mut h, s) = host();
    push_motion_words(&mut h, &m.motion_words());
    all_set(&s, "Motion", MOTION_MEMBERS);
    assert_eq!(MOTION_MEMBERS.len(), 13);
    assert_eq!(num(get(&s, "Motion", "focus-ms")), 120.0);
    assert_eq!(num(get(&s, "Motion", "hero-ms")), 480.0);
    assert_eq!(text(get(&s, "Motion", "page-curve")), "out-quad");
    assert_eq!(num(get(&s, "Motion", "scale")), 0.5);
    assert!(flag(get(&s, "Motion", "idle")) && !flag(get(&s, "Motion", "reduced")));
    push_system_words(&mut h, &m.system_words());
    all_set(&s, "System", SYSTEM_MEMBERS);
    assert_eq!(SYSTEM_MEMBERS.len(), 10);
    assert_eq!(text(get(&s, "System", "net-kind")), "");
    assert_eq!(text(get(&s, "System", "user-name")), "Ada");
    assert_eq!(text(get(&s, "System", "time-text")), "9:41 PM");
    assert!(!flag(get(&s, "System", "clock-24h")));
}

#[test]
fn the_mock_sets_every_member_of_session_dialog_and_toasts() {
    let m = MockServices;
    let (mut h, s) = host();
    push_session_words(&mut h, &m.session_words());
    all_set(&s, "Session", SESSION_MEMBERS);
    assert_eq!(SESSION_MEMBERS.len(), 4);
    assert!(flag(get(&s, "Session", "has-running")));
    assert_eq!(rows(get(&s, "Session", "running")).len(), 1);
    assert_eq!(
        text(field(&get(&s, "Session", "splash"), "line")),
        "Starting"
    );
    assert_eq!(
        text(field(&get(&s, "Session", "primary"), "name")),
        "Game One"
    );
    push_dialog_words(&mut h, &m.dialog_words());
    all_set(&s, "Dialog", DIALOG_MEMBERS);
    assert!(flag(get(&s, "Dialog", "open")));
    assert_eq!(
        text(field(&get(&s, "Dialog", "spec"), "progress-text")),
        "50%"
    );
    push_toasts_words(&mut h, &m.toasts_words());
    all_set(&s, "Toasts", TOASTS_MEMBERS);
    assert_eq!(rows(get(&s, "Toasts", "items")).len(), 1);
    assert_eq!(rows(get(&s, "Toasts", "history")).len(), 1);
    assert_eq!(num(get(&s, "Toasts", "unseen")), 1.0);
    assert!(flag(get(&s, "Toasts", "quiet")));
}

#[test]
fn a_clock_tick_sends_only_the_time_and_an_unchanged_flag_sends_nothing() {
    let (mut h, s) = host();
    push_system_words(&mut h, &SystemWords::default());
    let n = s.set_count();
    // the tick: the same clock-24h and date again, a new time
    push_system_part(&mut h, &SystemPart::Clock24h(true));
    push_system_part(&mut h, &SystemPart::DateText(String::new()));
    assert_eq!(s.set_count(), n, "unchanged members send nothing");
    push_system_part(&mut h, &SystemPart::TimeText("9:42 PM".into()));
    assert_eq!(s.set_count(), n + 1);
    assert_eq!(text(get(&s, "System", "time-text")), "9:42 PM");
}

#[test]
fn a_motion_part_sends_one_member_and_the_shell_parts_apply() {
    let (mut h, s) = host();
    push_motion_part(&mut h, &MotionPart::Idle(true));
    assert_eq!(s.set_count(), 1);
    let mut st = MotionWords::default();
    MotionPart::PageCurve("linear".into()).apply(&mut st);
    assert_eq!(st.page_curve, "linear");
    let mut se = SessionWords::default();
    SessionPart::HasRunning(true).apply(&mut se);
    assert!(se.has_running);
    assert_eq!(ToastsPart::Items(vec![]).member(), "items");
    for ms in [
        MOTION_MEMBERS,
        SYSTEM_MEMBERS,
        SESSION_MEMBERS,
        DIALOG_MEMBERS,
        TOASTS_MEMBERS,
    ] {
        let mut v = ms.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), ms.len());
    }
}

#[test]
fn no_services_hand_over_the_part_2_defaults() {
    assert_eq!(NoServices.motion_words().focus_ms, 150);
    assert_eq!(NoServices.motion_words().page_curve, "swift");
    assert!(NoServices.system_words().clock_24h);
    assert!(!NoServices.session_words().has_running);
    assert!(NoServices.session_words().running.is_empty());
    assert!(!NoServices.dialog_words().open);
    assert!(NoServices.toasts_words().items.is_empty());
    // push_all leaves them to the Hub
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    assert!(s.get_property("Toasts", "items").is_none());
    assert!(s.get_property("Motion", "idle").is_none());
}

// ---- E3-5b.2b part 3: Input, Themes, Tokens ----

#[test]
fn the_mock_sets_every_member_of_input_and_themes() {
    let m = MockServices;
    let (mut h, s) = host();
    push_input_words(&mut h, &m.input_words());
    all_set(&s, "Input", INPUT_MEMBERS);
    assert_eq!(INPUT_MEMBERS.len(), 13);
    assert_eq!(text(get(&s, "Input", "last-device")), "pad");
    assert_eq!(rows(get(&s, "Input", "hints")).len(), 1);
    assert_eq!(text(get(&s, "Input", "pad-family")), "playstation");
    assert_eq!(text(get(&s, "Input", "glyph-set")), "ps");
    assert!(flag(get(&s, "Input", "pad-connected")));
    assert_eq!(num(get(&s, "Input", "right-stick-x")), 0.25);
    assert_eq!(num(get(&s, "Input", "right-stick-y")), -0.5);
    assert_eq!(text(get(&s, "Input", "down")), "a");
    assert_eq!(num(get(&s, "Input", "pad-battery")), 80.0);
    assert_eq!(num(get(&s, "Input", "pad-battery-bars")), 3.0);
    assert_eq!(text(get(&s, "Input", "pad-battery-text")), "80 %");
    assert!(flag(get(&s, "Input", "pad-charging")));
    assert_eq!(text(get(&s, "Input", "pad-model")), "dualsense");
    push_themes_words(&mut h, &m.themes_words());
    all_set(&s, "Themes", THEMES_MEMBERS);
    assert_eq!(THEMES_MEMBERS.len(), 9);
    assert_eq!(num(get(&s, "Themes", "font-scale")), 1.1);
    assert_eq!(text(get(&s, "Themes", "active-id")), "nxe");
    assert_eq!(num(get(&s, "Themes", "active-index")), 1.0);
    assert_eq!(rows(get(&s, "Themes", "active-messages")).len(), 1);
    assert_eq!(rows(get(&s, "Themes", "installed")).len(), 1);
    assert_eq!(num(get(&s, "Themes", "motion-scale")), 0.75);
    assert_eq!(text(get(&s, "Themes", "motion-scale-text")), "75 %");
    assert_eq!(text(get(&s, "Themes", "font-scale-text")), "110 %");
    assert_eq!(rows(get(&s, "Themes", "slots")).len(), 1);
}

#[test]
fn the_mock_sets_every_token_in_the_shape_live_puts_it() {
    let (mut h, s) = host();
    let st = MockServices.tokens_state();
    push_tokens(&mut h, &st);
    assert_eq!(s.set_count(), st.items.len());
    assert!(matches!(
        get(&s, "Tokens", "background"),
        Value::Brush(slint::Brush::SolidColor(_))
    ));
    assert_eq!(text(get(&s, "Tokens", "font")), "Sans");
    assert_eq!(num(get(&s, "Tokens", "weight")), 400.0);
    // a number keeps its full width (Live sends f64)
    assert_eq!(num(get(&s, "Tokens", "radius")), 12.5);
    assert_eq!(num(get(&s, "Tokens", "lift")), 1.25);
}

#[test]
fn input_themes_and_token_parts_send_one_member_and_apply() {
    let (mut h, s) = host();
    // a stick moving 60 times: one send per member per change, nothing for a repeat
    for k in 0..60 {
        push_input_part(&mut h, &InputPart::RightStickX(k as f32 / 100.0));
        push_input_part(&mut h, &InputPart::RightStickY(0.0));
    }
    assert_eq!(s.set_count(), 61, "x moves every time, y is sent once");
    push_input_part(&mut h, &InputPart::Down("a".into()));
    push_input_part(&mut h, &InputPart::Down("a".into()));
    assert_eq!(s.set_count(), 62);
    let mut st = InputWords::default();
    InputPart::PadBattery(40).apply(&mut st);
    assert_eq!(st.pad_battery, 40);
    let mut th = ThemesWords::default();
    ThemesPart::MotionScale(0.5).apply(&mut th);
    assert_eq!(th.motion_scale, 0.5);
    assert_eq!(ThemesPart::Slots(vec![]).member(), "slots");
    // a token already in the state keeps its place
    let mut t = TokensState::default();
    let p = |n: &str, x: f64| TokenPart {
        name: n.into(),
        value: TokenValue::Number(x),
    };
    p("a", 1.0).apply(&mut t);
    p("b", 2.0).apply(&mut t);
    p("a", 3.0).apply(&mut t);
    assert_eq!(t.items.len(), 2);
    assert_eq!(t.items[0], ("a".into(), TokenValue::Number(3.0)));
    for ms in [INPUT_MEMBERS, THEMES_MEMBERS] {
        let mut v = ms.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), ms.len());
    }
}

#[test]
fn no_services_hand_over_the_part_3_defaults() {
    assert_eq!(NoServices.input_words().last_device, "keyboard");
    assert_eq!(NoServices.input_words().pad_battery, -1);
    assert_eq!(NoServices.input_words().pad_battery_bars, -1);
    assert_eq!(NoServices.input_words().pad_model, "");
    assert_eq!(NoServices.themes_words().motion_scale, 1.0);
    assert_eq!(NoServices.themes_words().font_scale_text, "100 %");
    assert!(NoServices.tokens_state().items.is_empty());
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    assert!(s.get_property("Input", "hints").is_none());
    assert!(s.get_property("Themes", "installed").is_none());
    assert!(s.get_property("Tokens", "background").is_none());
}

// ---- 1.34: the captures of the Share tab ----

#[test]
fn push_captures_sets_every_member_and_keeps_the_words() {
    let (mut h, s) = host();
    let item = |id: &str, kind: &str| crate::mirror::CaptureItem {
        id: id.into(),
        kind: kind.into(),
        title: "Game".into(),
        line: "Today 23:57".into(),
        ..Default::default()
    };
    let st = CapturesState {
        items: vec![item("a", "clip"), item("b", "shot")],
        count: 2,
        cursor: 1,
        preview_id: "a".into(),
        preview_state: "playing".into(),
        preview_progress: 0.4,
        preview_time_text: "0:12 / 0:30".into(),
        menu_open: true,
        menu_title: "Game".into(),
        trim: crate::services::TrimState {
            state: "end".into(),
            from: 0.25,
            to: 1.0,
            title: "Find the end".into(),
            ..Default::default()
        },
        preview_at_end: true,
        ..Default::default()
    };
    push_captures(&mut h, &st);
    for m in crate::dynamic_members::DYNAMIC
        .iter()
        .find(|m| m.0 == "Captures")
        .unwrap()
        .1
    {
        assert!(s.get_property("Captures", m).is_some(), "Captures.{m}");
    }
    let items = rows(get(&s, "Captures", "items"));
    assert_eq!(items.len(), 2);
    assert_eq!(text(field(&items[1], "kind")), "shot");
    assert_eq!(num(get(&s, "Captures", "cursor")), 1.0);
    assert_eq!(
        text(get(&s, "Captures", "preview-time-text")),
        "0:12 / 0:30"
    );
    assert!(flag(get(&s, "Captures", "menu-open")));
    assert_eq!(text(get(&s, "Captures", "trim-state")), "end");
    assert_eq!(num(get(&s, "Captures", "trim-from")), 0.25);
    assert_eq!(text(get(&s, "Captures", "trim-title")), "Find the end");
    assert!(!flag(get(&s, "Captures", "preview-at-start")));
    assert!(flag(get(&s, "Captures", "preview-at-end")));
    assert_eq!(s.set_count(), 25);
}

#[test]
fn push_captures_lists_are_new_models_when_rows_change() {
    let (mut h, s) = host();
    let item = |id: &str| crate::mirror::CaptureItem {
        id: id.into(),
        ..Default::default()
    };
    let mut st = CapturesState {
        items: vec![item("a")],
        count: 1,
        ..Default::default()
    };
    push_captures(&mut h, &st);
    let first = get(&s, "Captures", "items");
    push_captures(&mut h, &st);
    assert!(
        get(&s, "Captures", "items") == first,
        "same rows made a new model"
    );
    st.items = vec![item("a"), item("b")];
    push_captures(&mut h, &st);
    assert!(
        get(&s, "Captures", "items") != first,
        "changed rows were patched into the model the theme holds"
    );
    assert_eq!(rows(first).len(), 1);
}

#[test]
fn no_services_leave_the_captures_empty() {
    let st = NoServices.captures();
    assert!(st.items.is_empty() && st.preview_id.is_empty() && !st.menu_open);
    assert_eq!(st.count, 0);
}

// ---- E3-5b.2c part 1: the menu family ----

#[test]
fn the_mock_sets_every_member_of_the_menu_family() {
    let m = MockServices;
    let (mut h, s) = host();
    push_actions_words(&mut h, &m.actions_words());
    all_set(&s, "Actions", ACTIONS_MEMBERS);
    assert_eq!(rows(get(&s, "Actions", "menu")).len(), 2);
    assert_eq!(text(get(&s, "Actions", "menu-target-kind")), "game");
    assert_eq!(num(get(&s, "Actions", "menu-depth")), 2.0);
    push_guide_menu_words(&mut h, &m.guide_menu_words());
    all_set(&s, "GuideMenu", GUIDE_MENU_MEMBERS);
    assert_eq!(rows(get(&s, "GuideMenu", "controllers")).len(), 2);
    assert_eq!(rows(get(&s, "GuideMenu", "tabs")).len(), 2);
    assert_eq!(rows(get(&s, "GuideMenu", "tab-list")).len(), 3);
    assert_eq!(rows(get(&s, "GuideMenu", "tab-kinds")).len(), 3);
    assert_eq!(rows(get(&s, "GuideMenu", "tab-empty")).len(), 3);
    assert_eq!(num(get(&s, "GuideMenu", "tab-start")), 1.0);
    assert_eq!(rows(get(&s, "GuideMenu", "share-options")).len(), 2);
    assert_eq!(text(get(&s, "GuideMenu", "menu-id")), "share.save");
    assert_eq!(rows(get(&s, "GuideMenu", "menu-items")).len(), 2);
    assert_eq!(rows(get(&s, "GuideMenu", "cards")).len(), 1);
    push_text_entry_words(&mut h, &m.text_entry_words());
    all_set(&s, "TextEntry", TEXT_ENTRY_MEMBERS);
    assert_eq!(rows(get(&s, "TextEntry", "keys")).len(), 1);
    assert_eq!(rows(get(&s, "TextEntry", "side-keys")).len(), 1);
    assert_eq!(rows(get(&s, "TextEntry", "suggestions")).len(), 1);
    push_achievements_words(&mut h, &m.achievements_words());
    all_set(&s, "Achievements", ACHIEVEMENTS_MEMBERS);
    push_extensions_words(&mut h, &m.extensions_words());
    all_set(&s, "Extensions", EXTENSIONS_MEMBERS);
    assert_eq!(text(get(&s, "Extensions", "empty-text")), "No extensions");
    push_avatar_words(&mut h, &m.avatar_words());
    all_set(&s, "Avatar", AVATAR_MEMBERS);
    assert_eq!(rows(get(&s, "Avatar", "presets")).len(), 2);
    assert_eq!(rows(get(&s, "Avatar", "own")).len(), 1);
    assert_eq!(num(get(&s, "Avatar", "tick")), 7.0);
    push_channels_words(&mut h, &m.channels_words());
    all_set(&s, "Channels", CHANNELS_MEMBERS);
    assert_eq!(rows(get(&s, "Channels", "list")).len(), 2);
    assert_eq!(num(get(&s, "Channels", "current")), 1.0);
    // the Picker's and the game page's leftovers
    push_picker(&mut h, &m.picker());
    assert_eq!(text(get(&s, "Picker", "empty-text")), "no choices");
    push_game_page_words(&mut h, &m.game_page_words());
    assert_eq!(text(get(&s, "GamePage", "start-line")), "Starts in 2 min");
}

#[test]
fn the_menu_parts_apply_and_every_list_goes_out_fresh() {
    let mut a = ActionsWords::default();
    ActionsPart::MenuDepth(3).apply(&mut a);
    ActionsPart::Pause(vec![ActionItem::default()]).apply(&mut a);
    assert_eq!((a.menu_depth, a.pause.len()), (3, 1));
    assert_eq!(a.menu_target_kind, "none");
    assert_eq!(ActionsPart::Pause(vec![]).member(), "pause");
    use crate::menu_family::member_kind;
    for (g, ms) in [
        ("Actions", ACTIONS_MEMBERS),
        ("GuideMenu", GUIDE_MENU_MEMBERS),
        ("TextEntry", TEXT_ENTRY_MEMBERS),
        ("Achievements", ACHIEVEMENTS_MEMBERS),
        ("Extensions", EXTENSIONS_MEMBERS),
    ] {
        let mut v = ms.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), ms.len(), "{g}");
        for m in ms {
            let k = member_kind(g, m).unwrap_or_else(|| panic!("{g}.{m}"));
            // 1.49: a theme draws the cards and copies none; one that stays goes on moving while another comes or goes
            if (g, *m) == ("GuideMenu", "cards") {
                assert_eq!(k, "keyed");
                continue;
            }
            assert!(k == "set" || k == "fresh", "{g}.{m} is {k}");
        }
    }
    assert_eq!(member_kind("Actions", "menu"), Some("fresh"));
    assert_eq!(member_kind("TextEntry", "pad-grid"), Some("fresh"));
    assert_eq!(member_kind("Actions", "menu-state"), None);
    // part 2: the avatar's lists are only counted by the theme (`presets.length`), so they patch in place; the rest is `set`
    for m in AVATAR_MEMBERS {
        let want = if matches!(*m, "presets" | "own") {
            "list"
        } else {
            "set"
        };
        assert_eq!(member_kind("Avatar", m), Some(want), "Avatar.{m}");
    }
    // part 2c: the theme copies and watches the channel list (`changed items`), so it goes out fresh
    assert_eq!(member_kind("Channels", "list"), Some("fresh"));
    assert_eq!(member_kind("Channels", "current"), Some("set"));
    assert_eq!(member_kind("Channels", "start"), Some("set"));
    assert_eq!(
        member_kind("Channels", "sub"),
        None,
        "the group members are the groups word's"
    );
    let mut c = ChannelsWords::default();
    ChannelsPart::Current(4).apply(&mut c);
    ChannelsPart::List(vec![Default::default()]).apply(&mut c);
    assert_eq!((c.current, c.start, c.list.len()), (4, 0, 1));
}

#[test]
fn an_unchanged_actions_list_sends_nothing_again() {
    let (mut h, s) = host();
    let g = MockServices.actions_words().game;
    push_actions_part(&mut h, &ActionsPart::Game(g.clone()));
    let n = s.set_count();
    for _ in 0..60 {
        push_actions_part(&mut h, &ActionsPart::Game(g.clone()));
    }
    assert_eq!(
        s.set_count(),
        n,
        "a 60-step burst of the same rows sends nothing"
    );
}

#[test]
fn no_services_hand_over_the_menu_family_defaults() {
    assert_eq!(NoServices.actions_words().menu_target_kind, "none");
    assert!(NoServices.actions_words().main.is_empty());
    assert!(NoServices.guide_menu_words().tabs.is_empty());
    assert_eq!(NoServices.text_entry_words().layout, "text");
    assert_eq!(NoServices.text_entry_words().page, "alpha");
    assert!(NoServices.achievements_words().summary.is_empty());
    assert!(NoServices.extensions_words().empty_text.is_empty());
    assert_eq!(NoServices.avatar_words().source, "none");
    assert!(NoServices.avatar_words().presets.is_empty());
    assert_eq!(NoServices.channels_words(), ChannelsWords::default());
    let (mut h, s) = host();
    push_all(&mut h, &NoServices);
    assert!(s.get_property("Actions", "main").is_none());
    assert!(s.get_property("TextEntry", "keys").is_none());
    assert!(s.get_property("GuideMenu", "player").is_none());
}
