use super::*;
use crate::layout::{ActionSet, GyroCfg, GyroMode, MenuEntry, Remap, VirtualMenu};
use PadButton as P;
use serde::Deserialize;
use std::collections::BTreeSet;

// ---- a test-only copy of InputPlumber 0.85's profile structs (src/config/mod.rs:37 DeviceProfile, :73 ProfileMapping,
// src/config/capability_map.rs CapabilityConfig and friends), with deny_unknown_fields so that a field IP does not
// know fails the parse. Fields we never write are kept as raw values.

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpProfile {
    version: u32,
    kind: String,
    name: String,
    target_devices: Option<Vec<String>>,
    description: Option<String>,
    mapping: Vec<IpMapping>,
    /// `ProfileLayer` list of the layers branch (`config/mod.rs`).
    #[serde(default)]
    layers: Vec<IpLayer>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct IpLayer {
    name: String,
    mapping: Vec<IpMapping>,
}
/// `LayerCapability` of the layers branch (`capability_map.rs`).
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpLayerCap {
    name: String,
    mode: Option<String>,
    on_deactivation: Option<serde_json::Value>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpMapping {
    name: String,
    source_event: IpCap,
    target_events: Vec<IpCap>,
}
#[derive(Deserialize, Debug, Default)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpCap {
    gamepad: Option<IpGamepad>,
    keyboard: Option<String>,
    mouse: Option<IpMouse>,
    dbus: Option<String>,
    layer: Option<IpLayerCap>,
    touchpad: Option<serde_json::Value>,
    touchscreen: Option<serde_json::Value>,
    gyroscope: Option<serde_json::Value>,
    accelerometer: Option<serde_json::Value>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpGamepad {
    axis: Option<IpAxis>,
    button: Option<String>,
    trigger: Option<IpTrigger>,
    gyro: Option<serde_json::Value>,
    accelerometer: Option<serde_json::Value>,
    dial: Option<serde_json::Value>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpAxis {
    name: String,
    direction: Option<String>,
    deadzone: Option<f64>,
    quadratic_scaling: Option<bool>,
    invert: Option<bool>,
    inner_deadzone: Option<f64>,
    outer_limit: Option<f64>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpTrigger {
    name: String,
    deadzone: Option<f64>,
    range_min: Option<f64>,
    range_max: Option<f64>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpMouse {
    button: Option<String>,
    motion: Option<IpMotion>,
    wheel: Option<serde_json::Value>,
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct IpMotion {
    direction: Option<String>,
    speed_pps: Option<u64>,
}

// Name lists copied from InputPlumber 0.85 src/input/capability.rs (the `from_str` match arms).
/// `GamepadButton::from_str`, capability.rs:621.
const IP_GAMEPAD_BUTTONS: &[&str] = &[
    "DPadDown",
    "DPadLeft",
    "DPadRight",
    "DPadUp",
    "East",
    "Guide",
    "Keyboard",
    "LeftBumper",
    "LeftPaddle1",
    "LeftPaddle2",
    "LeftPaddle3",
    "LeftStick",
    "LeftStickTouch",
    "LeftTop",
    "LeftTrigger",
    "Mute",
    "North",
    "QuickAccess",
    "QuickAccess2",
    "RightBumper",
    "RightPaddle1",
    "RightPaddle2",
    "RightPaddle3",
    "RightStick",
    "RightStickTouch",
    "RightTop",
    "RightTrigger",
    "Screenshot",
    "Select",
    "South",
    "Start",
    "West",
];
/// `GamepadAxis::from_str`, capability.rs:686.
const IP_AXES: &[&str] = &["LeftStick", "RightStick", "Hat0", "Hat1", "Hat2", "Hat3"];
/// `GamepadTrigger::from_str`, capability.rs:725.
const IP_TRIGGERS: &[&str] = &[
    "LeftTrigger",
    "LeftTouchpadForce",
    "LeftStickForce",
    "RightTrigger",
    "RightTouchpadForce",
    "RightStickForce",
];
/// `MouseButton::from_str`, capability.rs:494.
const IP_MOUSE_BUTTONS: &[&str] = &[
    "Left",
    "Right",
    "Middle",
    "WheelUp",
    "WheelDown",
    "WheelLeft",
    "WheelRight",
    "Extra1",
    "Extra2",
];
/// Directions of `ProfileMapping::source_matches_properties`, config/mod.rs:84-96.
const IP_DIRECTIONS: &[&str] = &["up", "down", "left", "right"];
/// `Keyboard::from_str`, capability.rs:1134-1308 (175 names).
const IP_KEYS: &[&str] = &[
    "Key0",
    "Key1",
    "Key102nd",
    "Key2",
    "Key3",
    "Key4",
    "Key5",
    "Key6",
    "Key7",
    "Key8",
    "Key9",
    "KeyA",
    "KeyAgain",
    "KeyApostrophe",
    "KeyB",
    "KeyBack",
    "KeyBackslash",
    "KeyBackspace",
    "KeyBlue",
    "KeyBrightnessDown",
    "KeyBrightnessUp",
    "KeyC",
    "KeyCalc",
    "KeyCapslock",
    "KeyComma",
    "KeyCompose",
    "KeyCopy",
    "KeyCut",
    "KeyD",
    "KeyDelete",
    "KeyDot",
    "KeyDown",
    "KeyE",
    "KeyEdit",
    "KeyEjectCD",
    "KeyEnd",
    "KeyEnter",
    "KeyEqual",
    "KeyEsc",
    "KeyExit",
    "KeyF",
    "KeyF1",
    "KeyF10",
    "KeyF11",
    "KeyF12",
    "KeyF13",
    "KeyF14",
    "KeyF15",
    "KeyF16",
    "KeyF17",
    "KeyF18",
    "KeyF19",
    "KeyF2",
    "KeyF20",
    "KeyF21",
    "KeyF22",
    "KeyF23",
    "KeyF24",
    "KeyF3",
    "KeyF4",
    "KeyF5",
    "KeyF6",
    "KeyF7",
    "KeyF8",
    "KeyF9",
    "KeyFind",
    "KeyForward",
    "KeyFront",
    "KeyG",
    "KeyGrave",
    "KeyGreen",
    "KeyH",
    "KeyHanja",
    "KeyHelp",
    "KeyHenkan",
    "KeyHiragana",
    "KeyHome",
    "KeyI",
    "KeyInfo",
    "KeyInsert",
    "KeyJ",
    "KeyK",
    "KeyKatakana",
    "KeyKatakanaHiragana",
    "KeyKp0",
    "KeyKp1",
    "KeyKp2",
    "KeyKp3",
    "KeyKp4",
    "KeyKp5",
    "KeyKp6",
    "KeyKp7",
    "KeyKp8",
    "KeyKp9",
    "KeyKpAsterisk",
    "KeyKpComma",
    "KeyKpEnter",
    "KeyKpEqual",
    "KeyKpJpComma",
    "KeyKpLeftParen",
    "KeyKpMinus",
    "KeyKpPlus",
    "KeyKpRightParen",
    "KeyKpSlash",
    "KeyKpdot",
    "KeyL",
    "KeyLeft",
    "KeyLeftAlt",
    "KeyLeftBrace",
    "KeyLeftCtrl",
    "KeyLeftMeta",
    "KeyLeftShift",
    "KeyM",
    "KeyMinus",
    "KeyMuhenkan",
    "KeyMute",
    "KeyN",
    "KeyNextSong",
    "KeyNumlock",
    "KeyO",
    "KeyOk",
    "KeyOpen",
    "KeyP",
    "KeyPageDown",
    "KeyPageUp",
    "KeyPaste",
    "KeyPause",
    "KeyPlayPause",
    "KeyPower",
    "KeyPreviousSong",
    "KeyProg1",
    "KeyProg2",
    "KeyProg3",
    "KeyProg4",
    "KeyProps",
    "KeyQ",
    "KeyR",
    "KeyRecord",
    "KeyRed",
    "KeyRefresh",
    "KeyRight",
    "KeyRightAlt",
    "KeyRightBrace",
    "KeyRightCtrl",
    "KeyRightMeta",
    "KeyRightShift",
    "KeyRo",
    "KeyRootMenu",
    "KeyS",
    "KeyScrollDown",
    "KeyScrollLock",
    "KeyScrollUp",
    "KeySemicolon",
    "KeySlash",
    "KeySleep",
    "KeySpace",
    "KeyStop",
    "KeyStopCD",
    "KeySysrq",
    "KeyT",
    "KeyTab",
    "KeyU",
    "KeyUndo",
    "KeyUp",
    "KeyV",
    "KeyVolumeDown",
    "KeyVolumeUp",
    "KeyW",
    "KeyWww",
    "KeyX",
    "KeyY",
    "KeyYellow",
    "KeyYen",
    "KeyZ",
    "KeyZenkakuhankaku",
];

fn parse(g: &Generated) -> IpProfile {
    serde_json::from_str(&g.yaml)
        .unwrap_or_else(|e| panic!("IP would not parse this: {e}\n{}", g.yaml))
}

/// Every capability name in the profile is one InputPlumber's `from_str` accepts (and that capability maps to a known kind).
fn check_names(p: &IpProfile) {
    let mut caps: Vec<&IpCap> = Vec::new();
    let layer_maps = p.layers.iter().flat_map(|l| l.mapping.iter());
    for m in p.mapping.iter().chain(layer_maps) {
        caps.push(&m.source_event);
        caps.extend(m.target_events.iter());
    }
    // layers: unique non-empty names; every activation names one; a layer is never a source
    let names: Vec<&str> = p.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(
        names.iter().collect::<BTreeSet<_>>().len(),
        names.len(),
        "layer names unique"
    );
    for m in p
        .mapping
        .iter()
        .chain(p.layers.iter().flat_map(|l| l.mapping.iter()))
    {
        assert!(m.source_event.layer.is_none() && m.source_event.dbus.is_none());
        for t in &m.target_events {
            if let Some(l) = &t.layer {
                assert!(names.contains(&l.name.as_str()), "unknown layer {}", l.name);
                assert!(matches!(l.mode.as_deref(), Some("hold" | "toggle")));
            }
        }
    }
    for l in &p.layers {
        assert!(
            l.mapping
                .iter()
                .all(|m| m.target_events.iter().all(|t| t.layer.is_none())),
            "no nesting"
        );
    }
    for c in caps {
        if let Some(g) = &c.gamepad {
            assert_eq!(
                [g.axis.is_some(), g.button.is_some(), g.trigger.is_some()]
                    .iter()
                    .filter(|b| **b)
                    .count(),
                1,
                "one gamepad kind per capability"
            );
            if let Some(a) = &g.axis {
                assert!(IP_AXES.contains(&a.name.as_str()), "{}", a.name);
                if let Some(d) = &a.direction {
                    assert!(IP_DIRECTIONS.contains(&d.as_str()), "{d}");
                }
            }
            if let Some(b) = &g.button {
                assert!(IP_GAMEPAD_BUTTONS.contains(&b.as_str()), "{b}");
            }
            if let Some(t) = &g.trigger {
                assert!(IP_TRIGGERS.contains(&t.name.as_str()), "{}", t.name);
            }
        }
        if let Some(k) = &c.keyboard {
            assert!(IP_KEYS.contains(&k.as_str()), "{k}");
        }
        if let Some(d) = &c.dbus {
            assert!(
                d == "lco_ms"
                    || d == "lco_cancel"
                    || d == "lco_click"
                    || d.starts_with("lco_set_")
                    || d.starts_with("lco_open_"),
                "{d}"
            );
        }
        if let Some(m) = &c.mouse {
            assert_eq!(m.button.is_some() as u8 + m.motion.is_some() as u8, 1);
            if let Some(b) = &m.button {
                assert!(IP_MOUSE_BUTTONS.contains(&b.as_str()), "{b}");
            }
        }
    }
}

fn remap(from: P, to: Target) -> Remap {
    Remap { from, to }
}

fn layout(buttons: Vec<Remap>) -> PlayerLayout {
    PlayerLayout {
        buttons,
        ..Default::default()
    }
}

fn gen_(l: &PlayerLayout) -> Generated {
    generate(l, &[P::Guide], Caps::ALL)
}

/// `(source json, target jsons)` per entry, as compact strings, sorted.
fn flat(g: &Generated) -> Vec<(String, Vec<String>)> {
    let v: serde_json::Value = serde_json::from_str(&g.yaml).unwrap();
    let mut out: Vec<_> = v["mapping"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["source_event"].to_string(),
                m["target_events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t.to_string())
                    .collect(),
            )
        })
        .collect();
    out.sort();
    out
}

fn btn(n: &str) -> String {
    format!(r#"{{"gamepad":{{"button":"{n}"}}}}"#)
}

#[test]
fn supported_matrix_cell_by_cell() {
    use DstKind as D;
    use SrcKind as S;
    // rows: Button, Axis, Trigger, MouseButton, MouseMotion, Gyro; columns: Button, Axis, Trigger, MouseButton, Keyboard, MouseMotion
    let table: [(S, [bool; 6]); 6] = [
        (S::Button, [true, true, true, true, true, false]),
        (S::Axis, [true, true, false, true, true, true]),
        (S::Trigger, [true, true, true, true, true, false]),
        (S::MouseButton, [false; 6]),
        (S::MouseMotion, [false; 6]),
        (S::Gyro, [false; 6]),
    ];
    let cols = [
        D::Button,
        D::Axis,
        D::Trigger,
        D::MouseButton,
        D::Keyboard,
        D::MouseMotion,
    ];
    for (s, row) in table {
        for (d, want) in cols.into_iter().zip(row) {
            assert_eq!(supported(s, d), want, "{s:?} -> {d:?}");
        }
    }
}

#[test]
fn names_of_pad_buttons() {
    let want = [
        (P::A, "South"),
        (P::B, "East"),
        (P::X, "West"),
        (P::Y, "North"),
        (P::Back, "Select"),
        (P::Start, "Start"),
        (P::Guide, "Guide"),
        (P::Lb, "LeftBumper"),
        (P::Rb, "RightBumper"),
        (P::Lt, "LeftTrigger"),
        (P::Rt, "RightTrigger"),
        (P::Ls, "LeftStick"),
        (P::Rs, "RightStick"),
        (P::Up, "DPadUp"),
        (P::Down, "DPadDown"),
        (P::Left, "DPadLeft"),
        (P::Right, "DPadRight"),
    ];
    assert_eq!(want.len(), P::ALL.len());
    for (b, n) in want {
        assert_eq!(ip_button(b), n);
        assert!(IP_GAMEPAD_BUTTONS.contains(&n));
    }
    for m in [
        MouseBtn::Left,
        MouseBtn::Right,
        MouseBtn::Middle,
        MouseBtn::Side,
        MouseBtn::Extra,
    ] {
        assert!(IP_MOUSE_BUTTONS.contains(&m.ip_name()));
    }
}

#[test]
fn keys_table_is_the_ip_table() {
    assert_eq!(IP_KEYS.len(), 175);
    assert_eq!(crate::layout::KEYS, IP_KEYS);
    for k in IP_KEYS {
        assert!(is_key(k));
    }
}

#[test]
fn single_remap_is_one_entry_with_the_right_names() {
    let g = gen_(&layout(vec![remap(P::A, Target::Pad(P::B))]));
    assert!(g.refused.is_empty());
    assert_eq!(flat(&g), vec![(btn("South"), vec![btn("East")])]);
    let p = parse(&g);
    assert_eq!(
        (p.version, p.kind.as_str(), p.name.as_str()),
        (1, "DeviceProfile", g.name.as_str())
    );
    assert_eq!(p.mapping[0].name, "South -> East");
    assert!(p.target_devices.is_none() && !g.yaml.contains("target_devices"));
    check_names(&p);
}

#[test]
fn swap_is_two_entries_one_way_is_one_and_a_cycle_is_three() {
    let swap = gen_(&layout(vec![
        remap(P::A, Target::Pad(P::B)),
        remap(P::B, Target::Pad(P::A)),
    ]));
    assert_eq!(
        flat(&swap),
        vec![
            (btn("East"), vec![btn("South")]),
            (btn("South"), vec![btn("East")])
        ]
    );
    let one_way = gen_(&layout(vec![remap(P::A, Target::Pad(P::B))]));
    assert_eq!(
        parse(&one_way).mapping.len(),
        1,
        "B passes through unchanged"
    );
    let cycle = gen_(&layout(vec![
        remap(P::A, Target::Pad(P::B)),
        remap(P::B, Target::Pad(P::X)),
        remap(P::X, Target::Pad(P::A)),
    ]));
    assert_eq!(parse(&cycle).mapping.len(), 3);
    assert!(cycle.refused.is_empty());
}

#[test]
fn duplicate_source_later_wins() {
    let g = gen_(&layout(vec![
        remap(P::A, Target::Pad(P::B)),
        remap(P::A, Target::Pad(P::Y)),
    ]));
    assert_eq!(flat(&g), vec![(btn("South"), vec![btn("North")])]);
}

#[test]
fn no_identity_entries() {
    let g = gen_(&layout(vec![
        remap(P::A, Target::Pad(P::A)),
        remap(P::X, Target::Pad(P::X)),
    ]));
    assert_eq!(g, neutral(), "nothing to say: the neutral profile");
    let g = gen_(&layout(vec![
        remap(P::A, Target::Pad(P::A)),
        remap(P::B, Target::None),
    ]));
    for m in parse(&g).mapping {
        assert_ne!(
            canonical_of(&m.source_event),
            m.target_events
                .first()
                .map(canonical_of)
                .unwrap_or_default()
        );
    }
    assert_eq!(parse(&g).mapping.len(), 1);
}

fn canonical_of(c: &IpCap) -> String {
    format!("{c:?}")
}

#[test]
fn swallow_is_an_empty_target_list() {
    let g = gen_(&layout(vec![remap(P::Y, Target::None)]));
    assert_eq!(flat(&g), vec![(btn("North"), vec![])]);
    let g = gen_(&layout(vec![remap(P::Lt, Target::None)]));
    assert_eq!(parse(&g).mapping.len(), 2, "both forms of LT are swallowed");
    assert!(parse(&g).mapping.iter().all(|m| m.target_events.is_empty()));
}

#[test]
fn triggers_give_two_source_entries() {
    let g = gen_(&layout(vec![remap(P::Lt, Target::Key("KeyF".into()))]));
    let t = r#"{"gamepad":{"trigger":{"name":"LeftTrigger"}}}"#.to_string();
    let k = vec![r#"{"keyboard":"KeyF"}"#.to_string()];
    assert_eq!(flat(&g), vec![(btn("LeftTrigger"), k.clone()), (t, k)]);
    // L2 <-> R2 swap: analog to analog (button forms feed the analog target)
    let g = gen_(&layout(vec![
        remap(P::Lt, Target::Pad(P::Rt)),
        remap(P::Rt, Target::Pad(P::Lt)),
    ]));
    let p = parse(&g);
    assert_eq!(p.mapping.len(), 4);
    assert!(p.mapping.iter().all(|m| {
        m.target_events.len() == 1
            && m.target_events[0]
                .gamepad
                .as_ref()
                .unwrap()
                .trigger
                .is_some()
    }));
    assert!(g.refused.is_empty());
    check_names(&p);
    // a button onto a trigger is an analog press; a trigger onto a button is a button
    let g = gen_(&layout(vec![
        remap(P::A, Target::Pad(P::Rt)),
        remap(P::Rt, Target::Pad(P::B)),
    ]));
    let f = flat(&g);
    assert!(f.contains(&(
        btn("South"),
        vec![r#"{"gamepad":{"trigger":{"name":"RightTrigger"}}}"#.into()]
    )));
    assert!(f.contains(&(btn("RightTrigger"), vec![btn("East")])));
    assert!(g.refused.is_empty());
}

#[test]
fn key_and_mouse_targets() {
    let g = gen_(&layout(vec![
        remap(P::Lb, Target::Key("KeyF24".into())),
        remap(P::Rb, Target::Mouse(MouseBtn::Left)),
        remap(P::X, Target::Mouse(MouseBtn::Side)),
    ]));
    let f = flat(&g);
    assert!(f.contains(&(btn("LeftBumper"), vec![r#"{"keyboard":"KeyF24"}"#.into()])));
    assert!(f.contains(&(
        btn("RightBumper"),
        vec![r#"{"mouse":{"button":"Left"}}"#.into()]
    )));
    assert!(f.contains(&(btn("West"), vec![r#"{"mouse":{"button":"Extra2"}}"#.into()])));
    check_names(&parse(&g));
}

#[test]
fn stick_as_keys_mouse_and_swap() {
    let wasd = gen_(&PlayerLayout {
        left: StickMode::Wasd(0.3),
        ..Default::default()
    });
    let p = parse(&wasd);
    assert_eq!(p.mapping.len(), 4);
    let mut seen: Vec<(String, String)> = p
        .mapping
        .iter()
        .map(|m| {
            let a = m
                .source_event
                .gamepad
                .as_ref()
                .unwrap()
                .axis
                .as_ref()
                .unwrap();
            assert_eq!((a.name.as_str(), a.deadzone), ("LeftStick", Some(0.3)));
            (
                a.direction.clone().unwrap(),
                m.target_events[0].keyboard.clone().unwrap(),
            )
        })
        .collect();
    seen.sort();
    let w = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        seen,
        vec![
            w("down", "KeyS"),
            w("left", "KeyA"),
            w("right", "KeyD"),
            w("up", "KeyW")
        ]
    );
    check_names(&p);

    let arrows = gen_(&PlayerLayout {
        right: StickMode::Arrows(0.5),
        ..Default::default()
    });
    assert_eq!(parse(&arrows).mapping.len(), 4);
    assert!(arrows.yaml.contains("KeyLeft") && arrows.yaml.contains("RightStick"));

    let keys = gen_(&PlayerLayout {
        left: StickMode::Keys {
            up: "KeyI".into(),
            down: "KeyK".into(),
            left: "KeyJ".into(),
            right: "KeyL".into(),
            deadzone: 0.2,
        },
        ..Default::default()
    });
    assert_eq!(parse(&keys).mapping.len(), 4);
    check_names(&parse(&keys));

    let mouse = gen_(&PlayerLayout {
        right: StickMode::Mouse { speed_pps: 900 },
        ..Default::default()
    });
    let p = parse(&mouse);
    assert_eq!(p.mapping.len(), 1);
    let a = p.mapping[0]
        .source_event
        .gamepad
        .as_ref()
        .unwrap()
        .axis
        .as_ref()
        .unwrap();
    assert_eq!(
        (a.name.as_str(), a.direction.as_deref(), a.deadzone),
        ("RightStick", None, None)
    );
    assert_eq!(
        p.mapping[0].target_events[0]
            .mouse
            .as_ref()
            .unwrap()
            .motion
            .as_ref()
            .unwrap()
            .speed_pps,
        Some(900)
    );
    check_names(&p);

    let swap = gen_(&PlayerLayout {
        left: StickMode::Swap,
        ..Default::default()
    });
    let p = parse(&swap);
    assert_eq!(p.mapping.len(), 2);
    for m in &p.mapping {
        let s = m
            .source_event
            .gamepad
            .as_ref()
            .unwrap()
            .axis
            .as_ref()
            .unwrap();
        let t = m.target_events[0]
            .gamepad
            .as_ref()
            .unwrap()
            .axis
            .as_ref()
            .unwrap();
        assert_ne!(s.name, t.name);
        assert!(s.direction.is_none() && t.direction.is_none());
    }
    check_names(&p);
}

#[test]
fn stick_clicks_are_buttons_and_separate_from_the_stick() {
    let g = gen_(&PlayerLayout {
        buttons: vec![remap(P::Ls, Target::Pad(P::Rs))],
        left: StickMode::Wasd(0.3),
        ..Default::default()
    });
    let f = flat(&g);
    assert_eq!(f.len(), 5);
    assert!(f.contains(&(btn("LeftStick"), vec![btn("RightStick")])));
}

#[test]
fn combo_buttons_are_refused_and_revalidated_on_combo_change() {
    let l = PlayerLayout {
        buttons: vec![
            remap(P::Back, Target::Pad(P::A)),
            remap(P::A, Target::Pad(P::Start)),
            remap(P::X, Target::Pad(P::Y)),
            remap(P::Guide, Target::None),
        ],
        gyro: Some(GyroCfg {
            mode: GyroMode::Mouse,
            enable: crate::layout::Gate::Hold(P::Start),
            ..Default::default()
        }),
        ..Default::default()
    };
    let g = generate(&l, &[P::Back, P::Start], Caps::ALL);
    assert_eq!(flat(&g), vec![(btn("West"), vec![btn("North")])]);
    assert_eq!(g.refused.len(), 4, "{:?}", g.refused);
    // another combo: the same layout now keeps the entries the first combo refused
    let g2 = generate(&l, &[P::Ls, P::Rs], Caps::ALL);
    assert_eq!(flat(&g2).len(), 3);
    assert_eq!(
        g2.refused.len(),
        1,
        "only Guide is still refused: {:?}",
        g2.refused
    );
    assert_ne!(g.name, g2.name);
    // the input layout is not touched
    assert_eq!(l.buttons.len(), 4);
}

#[test]
fn missing_mouse_or_keyboard_target_refuses_those_entries_only() {
    let l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Key("KeyA".into())),
            remap(P::B, Target::Mouse(MouseBtn::Left)),
            remap(P::X, Target::Pad(P::Y)),
        ],
        left: StickMode::Wasd(0.3),
        right: StickMode::Mouse { speed_pps: 800 },
        ..Default::default()
    };
    let none = generate(
        &l,
        &[],
        Caps {
            has_mouse: false,
            has_keyboard: false,
        },
    );
    assert_eq!(flat(&none), vec![(btn("West"), vec![btn("North")])]);
    assert_eq!(none.refused.len(), 4, "{:?}", none.refused);
    assert!(
        none.refused.iter().any(|r| r.contains("keyboard"))
            && none.refused.iter().any(|r| r.contains("mouse"))
    );
    let kb = generate(
        &l,
        &[],
        Caps {
            has_mouse: false,
            has_keyboard: true,
        },
    );
    assert_eq!(parse(&kb).mapping.len(), 1 + 1 + 4);
    assert_eq!(kb.refused.len(), 2);
    let all = generate(&l, &[], Caps::ALL);
    assert_eq!(parse(&all).mapping.len(), 1 + 1 + 1 + 4 + 1);
    assert!(all.refused.is_empty());
}

#[test]
fn neutral_is_empty_and_an_empty_layout_is_neutral() {
    let n = neutral();
    assert_eq!(n.name, "lco-neutral");
    let p = parse(&n);
    assert!(p.mapping.is_empty() && p.target_devices.is_none());
    assert!(n.yaml.contains("\"mapping\": []"));
    assert_eq!(gen_(&PlayerLayout::default()), n);
    // gyro does not put anything in the profile
    let gyro = PlayerLayout {
        gyro: Some(GyroCfg {
            mode: GyroMode::Mouse,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(gen_(&gyro), n);
}

#[test]
fn name_is_stable_and_changes_with_any_entry() {
    let a = remap(P::A, Target::Pad(P::B));
    let b = remap(P::Lb, Target::Key("KeyF".into()));
    let c = remap(P::Y, Target::None);
    let l1 = layout(vec![a.clone(), b.clone(), c.clone()]);
    let l2 = layout(vec![c.clone(), a.clone(), b.clone()]);
    let g1 = gen_(&l1);
    let g2 = gen_(&l2);
    assert_eq!(g1.name, g2.name);
    assert_eq!(
        g1.yaml, g2.yaml,
        "the text is the same however the layout was built"
    );
    // pinned value: the hash is FNV-1a-64, not std's DefaultHasher; it must not change between builds
    assert_eq!(
        gen_(&layout(vec![a.clone()])).name,
        gen_(&layout(vec![a.clone()])).name
    );
    let n = |buttons: Vec<Remap>| gen_(&layout(buttons)).name;
    let base = n(vec![a.clone(), b.clone(), c.clone()]);
    assert!(
        base.starts_with("lco-")
            && base.len() == 12
            && base[4..].chars().all(|c| c.is_ascii_hexdigit()),
        "{base}"
    );
    let others = [
        n(vec![a.clone(), b.clone()]),
        n(vec![a.clone(), b.clone(), remap(P::Y, Target::Pad(P::X))]),
        n(vec![
            a.clone(),
            remap(P::Lb, Target::Key("KeyG".into())),
            c.clone(),
        ]),
        n(vec![remap(P::A, Target::Pad(P::X)), b.clone(), c.clone()]),
        n(vec![remap(P::X, Target::Pad(P::B)), b.clone(), c.clone()]),
        gen_(&PlayerLayout {
            buttons: vec![a.clone(), b.clone(), c.clone()],
            left: StickMode::Wasd(0.3),
            ..Default::default()
        })
        .name,
        gen_(&PlayerLayout {
            buttons: vec![a.clone(), b.clone(), c.clone()],
            left: StickMode::Wasd(0.4),
            ..Default::default()
        })
        .name,
    ];
    let all: BTreeSet<&String> = others.iter().chain([&base]).collect();
    assert_eq!(all.len(), others.len() + 1, "{others:?} {base}");
    assert!(!all.contains(&"lco-neutral".to_string()));
}

#[test]
fn fnv_known_values() {
    // published FNV-1a 64 test vectors
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn every_button_and_every_target_parses_and_names_exist() {
    let mut buttons = Vec::new();
    for (i, from) in P::ALL.iter().enumerate() {
        if *from == P::Guide {
            continue;
        }
        let to = match i % 4 {
            0 => Target::Pad(P::ALL[(i + 3) % 17]),
            1 => Target::Key(IP_KEYS[i * 7].to_string()),
            2 => Target::Mouse(
                [
                    MouseBtn::Left,
                    MouseBtn::Right,
                    MouseBtn::Middle,
                    MouseBtn::Side,
                    MouseBtn::Extra,
                ][i % 5],
            ),
            _ => Target::None,
        };
        buttons.push(remap(*from, to));
    }
    let l = PlayerLayout {
        buttons,
        left: StickMode::Swap,
        ..Default::default()
    };
    let g = generate(&l, &[], Caps::ALL);
    let p = parse(&g);
    check_names(&p);
    assert!(
        g.refused.iter().all(|r| !r.contains("InputPlumber cannot")),
        "{:?}",
        g.refused
    );
    // every key of the table works as a target
    for chunk in IP_KEYS.chunks(1) {
        let g = gen_(&layout(vec![remap(
            P::A,
            Target::Key(chunk[0].to_string()),
        )]));
        assert!(g.refused.is_empty(), "{chunk:?}");
        check_names(&parse(&g));
    }
}

#[test]
fn unknown_key_is_refused_not_emitted() {
    let g = gen_(&layout(vec![
        remap(P::A, Target::Key("KeyBogus".into())),
        remap(P::B, Target::None),
    ]));
    assert_eq!(g.refused.len(), 1);
    assert!(!g.yaml.contains("KeyBogus"));
    assert_eq!(parse(&g).mapping.len(), 1);
}

#[test]
fn json_is_valid_yaml_flow_style() {
    // no tabs, strings double-quoted: what serde_yaml reads as flow style
    let g = gen_(&PlayerLayout {
        buttons: vec![remap(P::A, Target::Pad(P::B))],
        left: StickMode::Wasd(0.3),
        ..Default::default()
    });
    assert!(!g.yaml.contains('\t') && g.yaml.starts_with("{\n"));
}

// ---- calibration -----------------------------------------------------------------------

#[test]
fn generate_with_none_or_identity_is_generate() {
    let l = layout(vec![remap(P::A, Target::Pad(P::B))]);
    let base = gen_(&l);
    assert_eq!(generate_with(&l, &[P::Guide], Caps::ALL, None), base);
    let id = Deadzone::default();
    assert_eq!(generate_with(&l, &[P::Guide], Caps::ALL, Some(&id)), base);
    let n = generate_with(&PlayerLayout::default(), &[P::Guide], Caps::ALL, Some(&id));
    assert_eq!(n, neutral());
}

#[test]
fn generate_with_deadzone_adds_entries_and_changes_the_name() {
    let dz = Deadzone {
        left_inner: 0.1,
        left_outer: 0.9,
        lt_min: 0.05,
        ..Deadzone::default()
    };
    let g = generate_with(&PlayerLayout::default(), &[P::Guide], Caps::ALL, Some(&dz));
    assert_ne!(g.name, "lco-neutral");
    let p = parse(&g);
    check_names(&p);
    let ax = p
        .mapping
        .iter()
        .filter_map(|m| m.target_events[0].gamepad.as_ref()?.axis.as_ref())
        .find(|a| a.name == "LeftStick")
        .expect("left stick entry");
    assert_eq!(ax.inner_deadzone, Some(0.1));
    assert_eq!(ax.outer_limit, Some(0.9));
    assert!(
        !p.mapping.iter().any(|m| m.name.contains("RightStick")),
        "identity stick has no entry"
    );
    let tr = p
        .mapping
        .iter()
        .filter_map(|m| m.target_events[0].gamepad.as_ref()?.trigger.as_ref())
        .find(|t| t.name == "LeftTrigger")
        .expect("left trigger entry");
    assert_eq!(tr.range_min, Some(0.05));
    let dz2 = Deadzone {
        left_inner: 0.2,
        ..dz
    };
    let g2 = generate_with(&PlayerLayout::default(), &[P::Guide], Caps::ALL, Some(&dz2));
    assert_ne!(g.name, g2.name);
}

const PINNED_EXAMPLE_NAME: &str = "lco-827f60fd";

// ---- action sets, layers, radial menus -------------------------------------------------

fn menu(id: &str, activation: Activation, stick: MenuStick) -> VirtualMenu {
    let entry = |label: &str, k: &str| MenuEntry {
        label: label.into(),
        chord: vec![Target::Key(k.into())],
    };
    VirtualMenu {
        id: id.into(),
        name: id.into(),
        stick,
        activation,
        entries: vec![
            entry("Heal", "KeyH"),
            entry("Map", "KeyM"),
            entry("Bag", "KeyI"),
        ],
        ..Default::default()
    }
}

fn layer(
    id: &str,
    buttons: Vec<Remap>,
    left: Option<StickMode>,
    right: Option<StickMode>,
) -> ActionLayer {
    ActionLayer {
        id: id.into(),
        name: id.into(),
        buttons,
        left,
        right,
    }
}

/// Base: Y -> set s1. Set "combat" (s1): Y -> back to base, RB radial, LB layer aim (hold), A -> E.
fn example() -> PlayerLayout {
    PlayerLayout {
        buttons: vec![remap(P::Y, Target::Set("s1".into()))],
        sets: vec![ActionSet {
            id: "s1".into(),
            name: "combat".into(),
            buttons: vec![
                remap(P::Y, Target::Set("base".into())),
                remap(P::Rb, Target::Menu("m1".into())),
                remap(
                    P::Lb,
                    Target::Layer {
                        id: "l1".into(),
                        mode: LayerMode::Hold,
                    },
                ),
                remap(P::A, Target::Key("KeyE".into())),
            ],
            layers: vec![layer(
                "l1",
                vec![],
                None,
                Some(StickMode::Mouse { speed_pps: 900 }),
            )],
            ..Default::default()
        }],
        menus: vec![menu("m1", Activation::Click, MenuStick::Left)],
        ..Default::default()
    }
}

fn gen_set(l: &PlayerLayout, set: usize, feat: &LcoFeatures) -> Generated {
    generate_set(l, set, &[P::Guide], Caps::ALL, None, feat)
}

fn json(g: &Generated) -> serde_json::Value {
    serde_json::from_str(&g.yaml).unwrap()
}

#[test]
fn set_zero_with_no_features_is_the_plain_profile() {
    let l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Pad(P::B)),
            remap(P::Lt, Target::Key("KeyQ".into())),
        ],
        left: StickMode::Wasd(0.3),
        right: StickMode::Mouse { speed_pps: 700 },
        ..Default::default()
    };
    let dz = Deadzone {
        left_inner: 0.1,
        rt_min: 0.2,
        ..Deadzone::default()
    };
    assert_eq!(gen_set(&l, 0, &LcoFeatures::NONE), gen_(&l));
    assert_eq!(
        gen_set(&l, 0, &LcoFeatures::ALL),
        gen_(&l),
        "no set/layer/menu used"
    );
    assert_eq!(
        generate_set(&l, 0, &[P::Guide], Caps::ALL, Some(&dz), &LcoFeatures::NONE),
        generate_with(&l, &[P::Guide], Caps::ALL, Some(&dz))
    );
    assert_eq!(
        gen_set(&PlayerLayout::default(), 0, &LcoFeatures::ALL),
        neutral()
    );
    let all = generate_all(&l, &[P::Guide], Caps::ALL, None, &LcoFeatures::ALL);
    assert_eq!(all, vec![gen_(&l)]);
    assert!(!gen_(&l).yaml.contains("layers"));
}

/// A JSON array of entries sorted by their `name`, for order-free comparison.
fn by_name(v: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut a = v.as_array().unwrap().clone();
    a.sort_by_key(|m| m["name"].as_str().unwrap().to_owned());
    a
}

fn pad_src(b: &str) -> serde_json::Value {
    serde_json::json!({"gamepad": {"button": b}})
}

#[test]
fn example_golden() {
    let g = gen_set(&example(), 1, &LcoFeatures::ALL);
    assert!(g.refused.is_empty(), "{:?}", g.refused);
    let v = json(&g);
    assert_eq!(v["name"], g.name);
    assert_eq!(v["version"], 1);
    assert_eq!(v["kind"], "DeviceProfile");
    assert!(v.get("target_devices").is_none());
    let expect_map = serde_json::json!([
        {"name": "North -> set base", "source_event": pad_src("North"),
         "target_events": [{"dbus": "lco_set_0"}]},
        {"name": "RightBumper -> menu m1", "source_event": pad_src("RightBumper"),
         "target_events": [{"layer": {"name": "m_m1", "mode": "hold"}}, {"dbus": "lco_open_m1"}]},
        {"name": "LeftBumper -> layer l1", "source_event": pad_src("LeftBumper"),
         "target_events": [{"layer": {"name": "l_l1", "mode": "hold"}}]},
        {"name": "South -> KeyE", "source_event": pad_src("South"),
         "target_events": [{"keyboard": "KeyE"}]},
    ]);
    assert_eq!(by_name(&v["mapping"]), by_name(&expect_map));
    let layers = v["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0]["name"], "l_l1");
    assert_eq!(layers[1]["name"], "m_m1");
    let expect_aim = serde_json::json!([
        {"name": "RightStick -> mouse motion",
         "source_event": {"gamepad": {"axis": {"name": "RightStick"}}},
         "target_events": [{"mouse": {"motion": {"speed_pps": 900}}}]},
    ]);
    assert_eq!(by_name(&layers[0]["mapping"]), by_name(&expect_aim));
    let expect_menu = serde_json::json!([
        {"name": "left stick -> menu",
         "source_event": {"gamepad": {"axis": {"name": "LeftStick"}}},
         "target_events": [{"dbus": "lco_ms"}]},
        {"name": "East -> menu cancel", "source_event": pad_src("East"),
         "target_events": [{"dbus": "lco_cancel"}]},
        {"name": "South -> menu click", "source_event": pad_src("South"),
         "target_events": [{"dbus": "lco_click"}]},
    ]);
    assert_eq!(by_name(&layers[1]["mapping"]), by_name(&expect_menu));
    // the whole thing parses with the layers branch's structs and names
    check_names(&parse(&g));
    // pinned: the name is FNV over the text, so a change of the compile shows here
    assert_eq!(g.name, PINNED_EXAMPLE_NAME);
}

#[test]
fn base_of_the_example_is_one_set_button() {
    let g = gen_set(&example(), 0, &LcoFeatures::ALL);
    let v = json(&g);
    assert_eq!(v["mapping"].as_array().unwrap().len(), 1);
    assert_eq!(
        v["mapping"][0]["target_events"],
        serde_json::json!([{"dbus": "lco_set_1"}])
    );
    assert!(v.get("layers").is_none(), "{}", g.yaml);
    let all = generate_all(&example(), &[P::Guide], Caps::ALL, None, &LcoFeatures::ALL);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0], g);
    assert_eq!(all[1], gen_set(&example(), 1, &LcoFeatures::ALL));
    // out of range is the base
    assert_eq!(gen_set(&example(), 9, &LcoFeatures::ALL), g);
}

#[test]
fn names_are_stable_and_differ_per_set() {
    let a = gen_set(&example(), 1, &LcoFeatures::ALL);
    let b = gen_set(&example(), 1, &LcoFeatures::ALL);
    assert_eq!(a, b);
    assert_ne!(a.name, gen_set(&example(), 0, &LcoFeatures::ALL).name);
    // sets with different buttons get their own names; equal text is an equal profile and an equal name
    let mut l = PlayerLayout {
        buttons: vec![remap(P::A, Target::Key("KeyE".into()))],
        sets: vec![
            ActionSet {
                id: "s1".into(),
                name: "one".into(),
                buttons: vec![remap(P::A, Target::Key("KeyF".into()))],
                ..Default::default()
            },
            ActionSet {
                id: "s2".into(),
                name: "two".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let all = generate_all(&l, &[P::Guide], Caps::ALL, None, &LcoFeatures::ALL);
    let names: BTreeSet<&String> = all.iter().map(|g| &g.name).collect();
    assert_eq!(names.len(), 2);
    assert_eq!(all[0].name, all[2].name, "s2 is the base's text");
    // a layer's content changes the name
    l = example();
    let n1 = gen_set(&l, 1, &LcoFeatures::ALL).name;
    l.sets[0].layers[0].right = Some(StickMode::Mouse { speed_pps: 901 });
    assert_ne!(n1, gen_set(&l, 1, &LcoFeatures::ALL).name);
    // a menu's stick changes the name (it is the menu layer's source)
    let mut l2 = example();
    l2.menus[0].stick = MenuStick::Right;
    assert_ne!(n1, gen_set(&l2, 1, &LcoFeatures::ALL).name);
}

#[test]
fn features_none_with_sets_present_is_the_plain_profile() {
    let l = example();
    let g = gen_set(&l, 1, &LcoFeatures::NONE);
    // what is left: the plain A -> E remap
    let plain = layout(vec![remap(P::A, Target::Key("KeyE".into()))]);
    let p = gen_(&plain);
    assert_eq!(g.yaml.replace(&g.name, "X"), p.yaml.replace(&p.name, "X"));
    assert_eq!(g.name, p.name, "same text, same name");
    assert_eq!(g.refused.len(), 3, "{:?}", g.refused);
    assert!(
        g.refused
            .iter()
            .all(|r| r.contains("needs the patched InputPlumber"))
    );
    // base: only a set button -> nothing at all
    let b = gen_set(&l, 0, &LcoFeatures::NONE);
    assert_eq!(b.name, "lco-neutral");
    assert_eq!(b.refused.len(), 1);
}

#[test]
fn each_feature_gates_its_own_target() {
    let l = example();
    let only = |f: LcoFeatures| gen_set(&l, 1, &f);
    let sets = only(LcoFeatures {
        sets: true,
        ..LcoFeatures::NONE
    });
    assert_eq!(
        sets.refused.len(),
        2,
        "layer and menu refused: {:?}",
        sets.refused
    );
    assert!(sets.yaml.contains("lco_set_0") && !sets.yaml.contains("\"layers\""));
    let layers = only(LcoFeatures {
        layers: true,
        ..LcoFeatures::NONE
    });
    assert!(layers.yaml.contains("l_l1") && !layers.yaml.contains("lco_set_0"));
    assert!(!layers.yaml.contains("m_m1"));
    // a menu needs menus and analog
    for f in [
        LcoFeatures {
            menus: true,
            layers: true,
            sets: true,
            barrier: true,
            analog: false,
            stick_calibration: true,
            quiet_menus: false,
        },
        LcoFeatures {
            analog: true,
            layers: true,
            sets: true,
            barrier: true,
            menus: false,
            stick_calibration: true,
            quiet_menus: false,
        },
    ] {
        let g = only(f);
        assert!(
            !g.yaml.contains("m_m1") && !g.yaml.contains("lco_open"),
            "{f:?}"
        );
        assert!(g.refused.iter().any(|r| r.contains("menu m1")));
    }
    for g in [&sets, &layers] {
        check_names(&parse(g));
    }
}

#[test]
fn with_the_overlay_off_a_menu_button_takes_nothing_from_the_pad() {
    let l = example();
    let g = gen_set(
        &l,
        1,
        &LcoFeatures {
            quiet_menus: true,
            ..LcoFeatures::ALL
        },
    );
    // the opener is still told (the console ignores it), no layer captures the stick, East or South
    assert!(g.yaml.contains("lco_open_m1"));
    assert!(!g.yaml.contains("m_m1") && !g.yaml.contains("lco_cancel"));
    assert!(g.refused.is_empty(), "{:?}", g.refused);
    check_names(&parse(&g));
}

#[test]
fn menu_release_has_no_click_and_right_stick_menu_uses_the_right_stick() {
    let mut l = example();
    l.menus[0] = menu("m1", Activation::Release, MenuStick::Right);
    let g = gen_set(&l, 1, &LcoFeatures::ALL);
    let v = json(&g);
    let m = &v["layers"][1];
    assert_eq!(m["name"], "m_m1");
    let text = m.to_string();
    assert!(text.contains("RightStick") && text.contains("lco_ms") && text.contains("lco_cancel"));
    assert!(!text.contains("lco_click") && !text.contains("LeftStick"));
    check_names(&parse(&g));
}

#[test]
fn two_openers_of_one_menu_make_one_menu_layer() {
    let mut l = example();
    l.sets[0]
        .buttons
        .push(remap(P::Rt, Target::Menu("m1".into())));
    let g = gen_set(&l, 1, &LcoFeatures::ALL);
    let v = json(&g);
    let n = v["layers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == "m_m1")
        .count();
    assert_eq!(n, 1);
    // RT is two source forms, both open the menu
    let opens = v["mapping"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m.to_string().contains("lco_open_m1"))
        .count();
    assert_eq!(opens, 3);
    check_names(&parse(&g));
}

/// With `LCO_DUMP_PROFILES=<dir>`: writes the generated golden profiles there (the fork's loader test
/// copies them as fixtures). Without it only checks every case still generates.
#[test]
fn dump_golden_profiles() {
    let mut toggle = example();
    toggle.sets[0].buttons[2] = remap(
        P::Lb,
        Target::Layer {
            id: "l1".into(),
            mode: LayerMode::Toggle,
        },
    );
    let mut right = example();
    right.menus[0] = menu("m1", Activation::Release, MenuStick::Right);
    let cases: Vec<(&str, Generated)> = vec![
        ("neutral", gen_(&PlayerLayout::default())),
        ("set0_base", gen_set(&example(), 0, &LcoFeatures::ALL)),
        ("set1_combat", gen_set(&example(), 1, &LcoFeatures::ALL)),
        ("set1_toggle_layer", gen_set(&toggle, 1, &LcoFeatures::ALL)),
        (
            "set1_right_release_menu",
            gen_set(&right, 1, &LcoFeatures::ALL),
        ),
    ];
    let dir = std::env::var("LCO_DUMP_PROFILES").ok();
    for (n, g) in &cases {
        assert!(!g.yaml.is_empty(), "{n}");
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(format!("{d}/{n}.yaml"), &g.yaml).unwrap();
        }
    }
}

#[test]
fn toggle_layer_and_unused_layers() {
    let mut l = example();
    l.sets[0].buttons[2] = remap(
        P::Lb,
        Target::Layer {
            id: "l1".into(),
            mode: LayerMode::Toggle,
        },
    );
    l.sets[0].layers.push(layer(
        "idle",
        vec![remap(P::X, Target::Key("KeyQ".into()))],
        None,
        None,
    ));
    let g = gen_set(&l, 1, &LcoFeatures::ALL);
    let v = json(&g);
    assert!(g.yaml.contains("\"toggle\""));
    let names: Vec<&str> = v["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["l_l1", "m_m1"],
        "a layer nothing activates is not emitted"
    );
}

#[test]
fn layers_are_sparse_and_plain_buttons_are_explicit() {
    // the set maps A -> E, Y -> Pad(B), left stick WASD; the layer: A plain, X -> mouse left, right stick keys,
    // left stick plain (so the base's WASD must be undone), LT as a key
    let l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Key("KeyE".into())),
            remap(P::Y, Target::Pad(P::B)),
            remap(
                P::Lb,
                Target::Layer {
                    id: "x".into(),
                    mode: LayerMode::Hold,
                },
            ),
        ],
        left: StickMode::Wasd(0.3),
        layers: vec![layer(
            "x",
            vec![
                remap(P::A, Target::Pad(P::A)),
                remap(P::X, Target::Mouse(MouseBtn::Left)),
                remap(P::B, Target::Pad(P::B)),
                remap(P::Lt, Target::Key("KeyQ".into())),
            ],
            Some(StickMode::Stick),
            Some(StickMode::Arrows(0.3)),
        )],
        ..Default::default()
    };
    let g = gen_set(&l, 0, &LcoFeatures::ALL);
    assert!(g.refused.is_empty(), "{:?}", g.refused);
    check_names(&parse(&g));
    let v = json(&g);
    let lay = &v["layers"][0];
    assert_eq!(lay["name"], "l_x");
    let n: Vec<String> = lay["mapping"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect();
    // A plain (the set maps A), no entry for B (the set does not map it), X -> click, LT two forms, left stick plain
    // (the set maps it), right stick as four arrows
    assert!(n.contains(&"South plain".to_string()), "{n:?}");
    assert!(!n.iter().any(|x| x.starts_with("East")), "{n:?}");
    assert!(n.contains(&"West -> Mouse Left".to_string()));
    assert!(n.contains(&"LeftTrigger trigger -> KeyQ".to_string()));
    assert!(n.contains(&"LeftStick plain".to_string()));
    assert_eq!(n.iter().filter(|x| x.starts_with("RightStick ")).count(), 4);
    assert_eq!(n.len(), 1 + 1 + 2 + 1 + 4, "{n:?}");
    let plain = lay["mapping"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "South plain")
        .unwrap();
    assert_eq!(plain["source_event"], plain["target_events"][0]);
    // Y is not touched by the layer: the set's Y -> B stays in the base profile only
    assert!(!n.iter().any(|x| x.starts_with("North")));
}

#[test]
fn layer_with_stick_overrides_only_where_the_set_differs() {
    // the set leaves both sticks alone: a layer saying "stick" has nothing to say
    let mut l = PlayerLayout {
        buttons: vec![remap(
            P::Lb,
            Target::Layer {
                id: "x".into(),
                mode: LayerMode::Hold,
            },
        )],
        layers: vec![layer(
            "x",
            vec![],
            Some(StickMode::Stick),
            Some(StickMode::Stick),
        )],
        ..Default::default()
    };
    let g = gen_set(&l, 0, &LcoFeatures::ALL);
    assert_eq!(json(&g)["layers"][0]["mapping"], serde_json::json!([]));
    // a set swap: a layer that makes the left stick a mouse also frees the right stick (plain entry)
    l.buttons.push(remap(P::A, Target::None));
    l.left = StickMode::Swap;
    l.layers[0].left = Some(StickMode::Mouse { speed_pps: 500 });
    l.layers[0].right = None;
    let g = gen_set(&l, 0, &LcoFeatures::ALL);
    let n: Vec<String> = json(&g)["layers"][0]["mapping"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        n.contains(&"LeftStick -> mouse motion".to_string()),
        "{n:?}"
    );
    assert!(n.contains(&"RightStick plain".to_string()), "{n:?}");
    check_names(&parse(&g));
    // a layer that swaps while the set does not: the swap entries cover both sticks, nothing plain
    let mut l3 = l.clone();
    l3.left = StickMode::Stick;
    l3.layers[0].left = Some(StickMode::Swap);
    let g = gen_set(&l3, 0, &LcoFeatures::ALL);
    let n: Vec<String> = json(&g)["layers"][0]["mapping"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(n.len(), 2, "{n:?}");
    assert!(n.iter().all(|x| x.contains("Stick -> ")));
}

#[test]
fn layer_calibration_rides_on_stick_entries() {
    let l = PlayerLayout {
        buttons: vec![remap(
            P::Lb,
            Target::Layer {
                id: "x".into(),
                mode: LayerMode::Hold,
            },
        )],
        left: StickMode::Wasd(0.3),
        layers: vec![layer("x", vec![], Some(StickMode::Stick), None)],
        ..Default::default()
    };
    let dz = Deadzone {
        left_inner: 0.1,
        left_outer: 0.9,
        ..Deadzone::default()
    };
    let g = generate_set(&l, 0, &[P::Guide], Caps::ALL, Some(&dz), &LcoFeatures::ALL);
    let p = parse(&g);
    check_names(&p);
    let ax = p.layers[0].mapping[0].target_events[0]
        .gamepad
        .as_ref()
        .unwrap()
        .axis
        .as_ref()
        .unwrap();
    assert_eq!((ax.inner_deadzone, ax.outer_limit), (Some(0.1), Some(0.9)));
}

#[test]
fn menu_needs_layers_too() {
    let f = LcoFeatures {
        layers: false,
        ..LcoFeatures::ALL
    };
    let g = gen_set(&example(), 1, &f);
    assert!(!g.yaml.contains("m_m1") && !g.yaml.contains("lco_open"));
    assert!(g.refused.iter().any(|r| r.contains("menu m1")));
}

#[test]
fn a_profile_never_declares_more_than_eight_layers() {
    let hold = |id: &str| Target::Layer {
        id: id.into(),
        mode: LayerMode::Hold,
    };
    let ids = ["a", "b", "c", "d", "e", "f"];
    let mut buttons: Vec<Remap> = [P::A, P::B, P::X, P::Y, P::Lb, P::Rb]
        .iter()
        .zip(ids)
        .map(|(b, id)| remap(*b, hold(id)))
        .collect();
    for (b, id) in [(P::Up, "m1"), (P::Down, "m2"), (P::Left, "m3")] {
        buttons.push(remap(b, Target::Menu(id.into())));
    }
    let l = PlayerLayout {
        sets: vec![ActionSet {
            id: "s1".into(),
            name: "s".into(),
            buttons,
            layers: ids
                .iter()
                .map(|id| layer(id, vec![], None, Some(StickMode::Mouse { speed_pps: 900 })))
                .collect(),
            ..Default::default()
        }],
        menus: ["m1", "m2", "m3"]
            .iter()
            .map(|id| menu(id, Activation::Click, MenuStick::Left))
            .collect(),
        ..Default::default()
    };
    let g = gen_set(&l, 1, &LcoFeatures::ALL);
    let p = parse(&g);
    check_names(&p);
    assert_eq!(p.layers.len(), MAX_PROFILE_LAYERS);
    assert_eq!(
        g.refused
            .iter()
            .filter(|r| r.contains("more than 8"))
            .count(),
        1
    );
    // the refused opener left no dangling reference
    assert!(!g.yaml.contains("lco_open_m3") && !g.yaml.contains("m_m3"));
}

#[test]
fn layer_keeps_trigger_calibration() {
    let l = PlayerLayout {
        buttons: vec![
            remap(
                P::Rb,
                Target::Layer {
                    id: "x".into(),
                    mode: LayerMode::Hold,
                },
            ),
            remap(P::Lt, Target::Pad(P::Rt)),
        ],
        layers: vec![ActionLayer {
            id: "x".into(),
            name: "x".into(),
            buttons: vec![remap(P::Lt, Target::Pad(P::Lt))],
            left: None,
            right: None,
        }],
        ..Default::default()
    };
    let dz = Deadzone {
        lt_min: 0.05,
        ..Deadzone::default()
    };
    let g = generate_set(&l, 0, &[P::Guide], Caps::ALL, Some(&dz), &LcoFeatures::ALL);
    let p = parse(&g);
    check_names(&p);
    let tr: Vec<_> = p.layers[0]
        .mapping
        .iter()
        .filter_map(|m| m.target_events[0].gamepad.as_ref()?.trigger.as_ref())
        .collect();
    assert!(
        !tr.is_empty() && tr.iter().all(|t| t.range_min == Some(0.05)),
        "{tr:?}"
    );
    // no calibration means no change
    let g0 = generate_set(&l, 0, &[P::Guide], Caps::ALL, None, &LcoFeatures::ALL);
    assert!(!g0.yaml.contains("range_min"));
}

#[test]
fn missing_mouse_target_is_refused_inside_a_layer_with_its_name() {
    let l = PlayerLayout {
        buttons: vec![remap(
            P::Lb,
            Target::Layer {
                id: "x".into(),
                mode: LayerMode::Hold,
            },
        )],
        layers: vec![layer(
            "x",
            vec![remap(P::X, Target::Mouse(MouseBtn::Left))],
            None,
            Some(StickMode::Mouse { speed_pps: 800 }),
        )],
        ..Default::default()
    };
    let caps = Caps {
        has_mouse: false,
        has_keyboard: true,
    };
    let g = generate_set(&l, 0, &[P::Guide], caps, None, &LcoFeatures::ALL);
    assert_eq!(g.refused.len(), 2, "{:?}", g.refused);
    assert!(g.refused.iter().all(|r| r.starts_with("layer x:")));
    assert_eq!(json(&g)["layers"][0]["mapping"], serde_json::json!([]));
}

#[test]
fn generate_all_reports_layout_warnings_once() {
    let mut l = example();
    // Guide as a source is dropped by validate (one warning), whatever the number of sets
    l.buttons.push(remap(P::Guide, Target::Key("KeyG".into())));
    let all = generate_all(&l, &[], Caps::ALL, None, &LcoFeatures::ALL);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].refused.len(), 1, "{:?}", all[0].refused);
    assert!(all[1].refused.is_empty());
}

#[test]
fn dangling_targets_never_reach_the_profile() {
    // validate turns a set/layer/menu that does not exist into "nothing" (swallow), never a dangling reference
    let l = PlayerLayout {
        buttons: vec![
            remap(P::A, Target::Set("nope".into())),
            remap(
                P::B,
                Target::Layer {
                    id: "nope".into(),
                    mode: LayerMode::Hold,
                },
            ),
            remap(P::X, Target::Menu("nope".into())),
        ],
        ..Default::default()
    };
    let g = gen_set(&l, 0, &LcoFeatures::ALL);
    let p = parse(&g);
    check_names(&p);
    assert!(p.layers.is_empty());
    assert!(!g.yaml.contains("lco_"), "{}", g.yaml);
}

#[test]
fn a_chord_is_one_entry_with_every_member() {
    let c = Target::Chord(vec![Target::Key("KeyW".into()), Target::Key("KeyA".into())]);
    let e = remap_entries(P::X, &c, Caps::ALL).unwrap();
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].target_events.len(), 2);
    assert!(e[0].name.ends_with("-> KeyW + KeyA"), "{}", e[0].name);
    let no_kb = Caps {
        has_mouse: true,
        has_keyboard: false,
    };
    assert!(remap_entries(P::X, &c, no_kb).is_err());
}

#[test]
fn a_toggle_layer_on_a_trigger_has_one_source_entry() {
    let mut l = example();
    let to = |mode| Target::Layer {
        id: "l1".into(),
        mode,
    };
    l.sets[0].buttons[2] = remap(P::Lt, to(LayerMode::Toggle));
    let y = gen_set(&l, 1, &LcoFeatures::ALL).yaml;
    assert_eq!(y.matches("LeftTrigger trigger -> layer l1").count(), 1);
    assert_eq!(y.matches("LeftTrigger -> layer l1").count(), 0);
    // hold keeps both
    l.sets[0].buttons[2] = remap(P::Lt, to(LayerMode::Hold));
    let y = gen_set(&l, 1, &LcoFeatures::ALL).yaml;
    assert_eq!(y.matches("LeftTrigger trigger -> layer l1").count(), 1);
    assert_eq!(y.matches("LeftTrigger -> layer l1").count(), 1);
}

#[test]
fn a_set_under_a_swap_emits_no_right_stick_entries() {
    // generate_set validates first, which already resets the set's own right stick
    let mut l = example();
    l.left = StickMode::Swap;
    l.sets[0].right = Some(StickMode::Wasd(0.3));
    let g = gen_set(&l, 1, &LcoFeatures::ALL);
    assert!(!g.yaml.contains("KeyW"), "{}", g.yaml);
}

#[test]
fn compile_skips_the_right_stick_under_a_swap_even_unvalidated() {
    // straight to compile(): no validation repair in front of it
    let mut l = example();
    l.left = StickMode::Swap;
    l.sets[0].right = Some(StickMode::Wasd(0.3));
    let g = compile(&l, vec![], 1, Caps::ALL, None, None, &LcoFeatures::ALL);
    assert!(!g.yaml.contains("KeyW"), "{}", g.yaml);
}

#[test]
fn a_layers_own_right_stick_under_a_swap_is_refused() {
    let view = PlayerLayout {
        left: StickMode::Swap,
        ..Default::default()
    };
    let lay = layer("l1", vec![], None, Some(StickMode::Wasd(0.3)));
    let mut refused = Vec::new();
    let e = layer_entries(&lay, &view, Caps::ALL, None, &mut refused);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].starts_with("layer l1: right stick"),
        "{refused:?}"
    );
    let text = serde_json::to_string(&e).unwrap();
    assert!(!text.contains("KeyW"), "{text}");
}

#[test]
fn the_youtube_layout_makes_a_profile_with_nothing_refused() {
    let yt = crate::layout::shipped("app:youtube").unwrap();
    let g = generate(yt, &[P::Back, P::Start], Caps::ALL);
    assert!(g.refused.is_empty(), "{:?}", g.refused);
    for k in [
        "KeyEnter",
        "KeyEsc",
        "KeyUp",
        crate::layout::YOUTUBE_PLAY_KEY,
    ] {
        assert!(g.yaml.contains(k), "{k} missing");
    }
}

fn drifting() -> StickCals {
    StickCals {
        left: Some(StickCal {
            center_x: 0.12,
            center_y: -0.03,
            left: 1.12,
            right: 0.8,
            up: 0.97,
            down: 1.03,
        }),
        right: None,
    }
}

#[test]
fn a_correction_is_a_block_of_every_sets_profile() {
    let all = |c: Option<&StickCals>, f: &LcoFeatures| {
        generate_calibrated(&example(), &[], Caps::ALL, None, c, f)
    };
    let c = drifting();
    let with = all(Some(&c), &LcoFeatures::ALL);
    assert!(with.len() > 1);
    let plain = all(None, &LcoFeatures::ALL);
    for (w, p) in with.iter().zip(&plain) {
        let v: serde_json::Value = serde_json::from_str(&w.yaml).unwrap();
        assert_eq!(
            v["calibration"],
            serde_json::json!({"left_stick": {
                "center_x": 0.12, "center_y": -0.03, "left": 1.12, "right": 0.8, "up": 0.97, "down": 1.03
            }})
        );
        assert_ne!(w.name, p.name, "a new correction is a new profile");
        assert!(!p.yaml.contains("calibration"));
    }
    // another correction is another profile; the same one is the same profile
    let mut d = c;
    d.left.as_mut().unwrap().right = 0.81;
    assert_ne!(all(Some(&d), &LcoFeatures::ALL)[0].name, with[0].name);
    assert_eq!(all(Some(&c), &LcoFeatures::ALL), with);
    // an InputPlumber that cannot correct gets the text it always got, name included
    let cannot = LcoFeatures {
        stick_calibration: false,
        ..LcoFeatures::ALL
    };
    assert_eq!(all(Some(&c), &cannot), plain);
    // so does a pad that needs no correction
    assert_eq!(all(Some(&StickCals::default()), &LcoFeatures::ALL), plain);
    let same = StickCals {
        left: Some(StickCal::default()),
        right: None,
    };
    assert_eq!(all(Some(&same), &LcoFeatures::ALL), plain);
}

#[test]
fn a_correction_alone_is_not_the_neutral_profile() {
    let l = PlayerLayout::default();
    let g = generate_calibrated(
        &l,
        &[],
        Caps::ALL,
        None,
        Some(&drifting()),
        &LcoFeatures::ALL,
    );
    assert_ne!(g[0].name, NEUTRAL_NAME);
    let v: serde_json::Value = serde_json::from_str(&g[0].yaml).unwrap();
    assert_eq!(v["mapping"], serde_json::json!([]));
    assert_eq!(v["calibration"]["left_stick"]["right"], 0.8);
}
