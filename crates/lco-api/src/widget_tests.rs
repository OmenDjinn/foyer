//! The widget library and the fillers working together: the test theme (`themes/_test-widgets`)
//! is driven with real key events through the interpreter, while a `HubLite` answers its
//! callbacks like the app will. Covers navigation, layers, forms, text entry for non-search
//! fields, theme swap, and scale (5000 games).

use super::contract_tests::{compile, themes_dir};
use super::events::ApiEvent;
use super::mock::Case;
use super::testing::{Rig, Shown, rig};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, SharedString};
use slint_interpreter::{ComponentInstance, Value};
use std::path::PathBuf;
use std::rc::Rc;

fn theme() -> PathBuf {
    themes_dir().join("_test-widgets/theme.slint")
}

impl Rig {
    fn text(&mut self, t: &str) -> Vec<ApiEvent> {
        let s = SharedString::from(t);
        self.inst
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        self.inst
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: s });
        self.settle()
    }
    fn prop(&self, g: &str, p: &str) -> Value {
        self.inst.get_global_property(g, p).unwrap()
    }
    fn s(&self, g: &str, p: &str) -> String {
        match self.prop(g, p) {
            Value::String(s) => s.to_string(),
            v => panic!("{g}.{p} is {v:?}"),
        }
    }
    fn n(&self, g: &str, p: &str) -> f64 {
        match self.prop(g, p) {
            Value::Number(n) => n,
            v => panic!("{g}.{p} is {v:?}"),
        }
    }
}

/// Compile source text with the shipped `lco` library; returns every diagnostic message.
fn diagnostics_of(
    source: &str,
) -> (
    Option<slint_interpreter::ComponentDefinition>,
    Vec<(slint_interpreter::DiagnosticLevel, String)>,
) {
    let mut c = slint_interpreter::Compiler::default();
    c.set_library_paths(
        [("lco".to_string(), themes_dir().join("lco"))]
            .into_iter()
            .collect(),
    );
    let r = super::contract_tests::block_on(
        c.build_from_source(source.to_string(), PathBuf::from("inline.slint")),
    );
    let d = r
        .diagnostics()
        .map(|d| (d.level(), d.to_string()))
        .collect();
    (r.component("Theme"), d)
}

#[test]
fn the_widget_library_and_test_theme_compile_without_warnings() {
    let src = std::fs::read_to_string(theme()).unwrap();
    // compile from the theme's own folder so relative paths resolve the same way
    let mut c = slint_interpreter::Compiler::default();
    c.set_library_paths(
        [("lco".to_string(), themes_dir().join("lco"))]
            .into_iter()
            .collect(),
    );
    let r = super::contract_tests::block_on(c.build_from_source(src, theme()));
    let bad: Vec<String> = r
        .diagnostics()
        .filter(|d| {
            d.level() != slint_interpreter::DiagnosticLevel::Note
                && !d.to_string().contains("edition")
                && !d.to_string().contains("experimental features")
        })
        .map(|d| d.to_string())
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn every_widget_compiles_and_instantiates_with_the_light_style_and_plain_data() {
    // every widget with the light style and hand-written data, no contract global involved
    crate::testing::init_platform();
    let (def, d) = diagnostics_of(
        r#"
import { WStyle, WDefaults, Tile, HRow, VGrid, ListRow, ActionList, ContextMenu, PickerList, FieldList, FormList, PanelView, HintBar, ToastStack, DialogShell, OskGrid, TextEntryBox, Glyph, Button, Toggle, Chip, Pill, ProgressRing, Skeleton, RunnerBadge, VideoSurface, HeroBackdrop, PageTransition, Marquee, ScrimGradient } from "@lco/widgets.slint";
import { Game, Field, ActionItem, Form, FormRow, Hint, ToastItem, DialogSpec, OskRow, OskKey, Panel, PanelRow, Choice } from "@lco/api.slint";
export component Theme inherits Window {
    public function lco-focus() {}
    public function lco-clear-focus() {}
    property <WStyle> st: WDefaults.light;
    property <[Game]> games: [{ key: "a", name: "A" }, { key: "b", name: "B", favourite: true, running: true }];
    HRow { games: root.games; st: root.st; }
    VGrid { games: root.games; st: root.st; }
    Tile { game: root.games[1]; focused: true; st: root.st; }
    ActionList { items: [{ id: "x", label: "X", enabled: true }]; st: root.st; }
    ContextMenu { title: "T"; items: [{ id: "x", label: "X", enabled: true }]; st: root.st; }
    PickerList { items: [{ id: "a", label: "A", enabled: true }]; st: root.st; }
    FieldList { fields: [{ key: "k", label: "K", state: "value", text: "v" }, { key: "u", label: "U", state: "unknown" }]; st: root.st; }
    FormList { form: { id: "f", title: "F", pages: [], rows: [{ id: "t", kind: "toggle", label: "T", enabled: true, visible: true }] }; st: root.st; }
    PanelView { panel: { id: "p", title: "P", source: "core", rows: [{ id: "r", kind: "kv", label: "L", text: "V" }] }; st: root.st; }
    HintBar { hints: [{ glyph: "a", label: "Select", enabled: true }]; glyph-set: "nintendo"; st: root.st; }
    ToastStack { items: [{ id: "t", text: "hi", kind: "ok", progress: 0.5 }]; st: root.st; }
    DialogShell { spec: { id: "d", kind: "confirm", title: "T", body: "B", buttons: ["No", "Yes"], default-index: 0, danger-index: 1, cancel-index: 0, progress: -1.0 }; st: root.st; }
    OskGrid { rows: [{ keys: [{ label: "a", action: "char:a", wide: 1, kind: "char", enabled: true }] }]; st: root.st; }
    TextEntryBox { value: "x"; st: root.st; }
    Glyph { glyph: "a"; set: "playstation"; }
    Pill { label: "p"; st: root.st; }
    Skeleton { }
    ProgressRing { value: 0.5; }
    RunnerBadge { runner: "wine"; label: "Wine"; st: root.st; }
    VideoSurface { }
    HeroBackdrop { }
    PageTransition { page-key: "a"; }
    Marquee { text: "m"; }
    ScrimGradient { }
}
"#,
    );
    let errs: Vec<_> = d
        .iter()
        .filter(|(l, _)| *l == slint_interpreter::DiagnosticLevel::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:#?}");
    let inst = Shown::new(def.unwrap().create().unwrap()).unwrap();
    inst.invoke("lco-focus", &[]).unwrap();
}

#[test]
fn the_test_theme_has_the_focus_functions() {
    let def = compile(&theme());
    assert!(def.functions().any(|f| f == "lco-focus"));
    assert!(def.functions().any(|f| f == "lco-clear-focus"));
}

#[test]
fn home_shelf_moves_selection_and_opens_the_game_page() {
    let mut r = rig(Case::Normal, 42);
    assert_eq!(r.s("Nav", "route"), "home");
    let first = r.hub.state.library.recent[0].key.clone();
    let second = r.hub.state.library.recent[1].key.clone();
    let ev = r.key(Key::RightArrow);
    assert!(
        ev.contains(&ApiEvent::LibrarySelectKey {
            key: second.clone()
        }),
        "{ev:?}"
    );
    let ev = r.key(Key::Return);
    assert!(
        ev.contains(&ApiEvent::NavGo {
            route: "game".into(),
            params: second.clone()
        }),
        "{ev:?}"
    );
    assert_eq!(r.s("Nav", "route"), "game");
    let _ = first;
    // focus followed the route change: Return on the game page invokes the first action (Play)
    let ev = r.key(Key::Return);
    assert!(
        matches!(ev.first(), Some(ApiEvent::ActionsInvoke { id, .. }) if id == "game.play"),
        "{ev:?}"
    );
    assert_eq!(
        r.hub.requests.last().unwrap(),
        &format!("launch {}", r.hub.state.library.selected.game.key)
    );
    // Escape goes back
    let ev = r.key(Key::Escape);
    assert!(ev.contains(&ApiEvent::NavBack {}));
    assert_eq!(r.s("Nav", "route"), "home");
}

#[test]
fn library_grid_moves_in_two_dimensions_and_writes_selected_index_back() {
    let mut r = rig(Case::Normal, 42);
    r.hub.nav.go("library", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    r.key(Key::RightArrow);
    r.key(Key::RightArrow);
    let ev = r.key(Key::DownArrow);
    assert!(ev.contains(&ApiEvent::LibrarySelect { index: 9 }), "{ev:?}");
    assert_eq!(
        r.n("Library", "selected-index"),
        9.0,
        "the two-way binding reached the global"
    );
    // edges never leave the grid
    for _ in 0..10 {
        r.key(Key::LeftArrow);
    }
    assert_eq!(
        r.n("Library", "selected-index"),
        7.0,
        "left stops at the first column of row 1"
    );
    let ev = r.key(Key::End);
    let Value::Model(games) = r.prop("Library", "games") else {
        panic!()
    };
    use slint::Model;
    let last = games.row_count() as i32 - 1;
    assert!(last > 30, "the grid shows the visible games: {last}");
    assert!(
        ev.contains(&ApiEvent::LibrarySelect { index: last }),
        "{ev:?}"
    );
    r.key(Key::Home);
    assert_eq!(r.n("Library", "selected-index"), 0.0);
    assert_eq!(r.hub.nav.recall("library"), 0);
}

#[test]
fn context_menu_opens_with_menu_key_and_escape_always_leaves() {
    let mut r = rig(Case::Normal, 42);
    let ev = r.key(Key::Menu);
    assert!(
        ev.iter()
            .any(|e| matches!(e, ApiEvent::NavOpenLayer { layer, .. } if layer == "context-menu")),
        "{ev:?}"
    );
    assert_eq!(r.s("Nav", "layer"), "context-menu");
    // the menu has the keys now: Down then Return runs the second action (6.1: Favourite)
    let ev = r.key(Key::DownArrow);
    assert!(ev.is_empty());
    let ev = r.key(Key::Return);
    assert!(
        matches!(&ev[0], ApiEvent::ActionsInvoke { id, .. } if id == "game.favourite"),
        "{ev:?}"
    );
    // reopen and leave with Escape
    r.hub.nav.close_all_layers();
    r.hub.refresh();
    r.key(Key::Menu);
    assert_eq!(r.s("Nav", "layer"), "context-menu");
    let ev = r.key(Key::Escape);
    assert_eq!(ev, vec![ApiEvent::NavCloseLayer {}]);
    assert_eq!(r.s("Nav", "layer"), "none");
}

#[test]
fn every_layer_can_be_left_with_escape() {
    for layer in [
        "main-menu",
        "context-menu",
        "power",
        "dialog",
        "picker",
        "osk",
    ] {
        let mut r = rig(Case::Normal, 12);
        match layer {
            "dialog" => r.hub.state.modal.dialog_open = true,
            "picker" => r.hub.state.modal.picker_open = true,
            "osk" => r.hub.te.open(super::textentry::OpenSpec {
                owner: "search".into(),
                ..Default::default()
            }),
            _ => {}
        }
        r.hub.nav.open_layer(layer, "").unwrap();
        r.hub.refresh();
        r.inst.invoke("lco-focus", &[]).unwrap();
        let ev = r.key(Key::Escape);
        assert!(!ev.is_empty(), "{layer}: Escape did nothing");
        assert_eq!(
            r.s("Nav", "layer"),
            "none",
            "{layer}: still open after Escape (events {ev:?})"
        );
    }
}

#[test]
fn dialog_defaults_to_cancel_and_b_cancels() {
    let mut r = rig(Case::Running, 6);
    r.hub.state.modal.dialog_open = true;
    r.hub.nav.open_layer("dialog", "stop").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    // Return answers the default button = Cancel (index 0)
    let ev = r.key(Key::Return);
    assert_eq!(ev, vec![ApiEvent::DialogRespond { index: 0 }]);
    r.hub.state.modal.dialog_open = true;
    r.hub.nav.open_layer("dialog", "stop").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    r.key(Key::RightArrow);
    let ev = r.key(Key::Return);
    assert_eq!(
        ev,
        vec![ApiEvent::DialogRespond { index: 1 }],
        "Right moves to the danger button"
    );
}

#[test]
fn text_entry_works_for_a_settings_field_not_only_search() {
    let mut r = rig(Case::Normal, 12);
    r.hub.nav.go("settings", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    // rows: show-hidden, sort, opts, api-key
    r.key(Key::DownArrow);
    r.key(Key::DownArrow);
    let ev = r.key(Key::Return);
    assert_eq!(ev, vec![ApiEvent::FormsActivate { row: "opts".into() }]);
    assert_eq!(r.s("Nav", "layer"), "osk");
    assert!(matches!(r.prop("TextEntry", "active"), Value::Bool(true)));
    assert_eq!(r.s("TextEntry", "owner"), "form:opts");
    assert_eq!(r.s("TextEntry", "title"), "Launch options");
    // physical typing
    r.text("PROTON_LOG=1 ");
    assert_eq!(r.s("TextEntry", "value"), "PROTON_LOG=1 ");
    // the console keys of a pad: End = symbols page, then Return presses the focused key (first:
    // '!'). With a keyboard, Return is Done and End is not bound (see osk_keys_follow_the_device).
    r.hub.state.input.last_device = "pad".into();
    r.hub.refresh();
    r.key(Key::End);
    assert_eq!(r.s("TextEntry", "page"), "symbols");
    r.key(Key::Return);
    assert_eq!(r.s("TextEntry", "value"), "PROTON_LOG=1 !");
    // F2 = backspace on the keyboard
    r.key(Key::F2);
    assert_eq!(r.s("TextEntry", "value"), "PROTON_LOG=1 ");
    r.text("%command%");
    // Menu = Done: commits to the form row and closes the keyboard
    r.key(Key::Menu);
    assert_eq!(r.s("Nav", "layer"), "none");
    assert!(
        r.hub
            .requests
            .contains(&"form opts = PROTON_LOG=1 %command%".to_string()),
        "{:?}",
        r.hub.requests
    );
    // the form shows the new value and is dirty
    let Value::Struct(form) = r.prop("Forms", "current") else {
        panic!()
    };
    assert_eq!(form.get_field("dirty"), Some(&Value::Bool(true)));
    // focus is back on the form: Up moves to the previous row (events carry no navigation here)
    r.key(Key::DownArrow);
    let ev = r.key(Key::Return);
    assert_eq!(
        ev,
        vec![ApiEvent::FormsActivate {
            row: "api-key".into()
        }]
    );
}

#[test]
fn secret_field_is_masked_in_the_theme_and_the_value_never_reaches_it() {
    let mut r = rig(Case::Normal, 6);
    r.hub.nav.go("settings", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    for _ in 0..3 {
        r.key(Key::DownArrow);
    }
    r.key(Key::Return);
    assert_eq!(r.s("TextEntry", "owner"), "form:api-key");
    assert!(matches!(r.prop("TextEntry", "secret"), Value::Bool(true)));
    r.text("sk-abc123");
    let shown = r.s("TextEntry", "value");
    assert!(
        !shown.contains("abc"),
        "the theme sees only bullets: {shown:?}"
    );
    assert_eq!(shown.chars().count(), 9);
    // and what the keyboard box actually draws: bullets, never the typed characters
    let drawn = visible_texts(&**r.inst);
    assert!(
        !drawn.iter().any(|t| t.contains("abc") || t.contains("sk-")),
        "{drawn:?}"
    );
    assert!(
        drawn.contains(&shown),
        "the box draws the bullets: {drawn:?}"
    );
    r.key(Key::Menu);
    assert_eq!(
        r.hub.requests.last().unwrap(),
        "form api-key = <secret 9 chars>"
    );
    let Value::Struct(form) = r.prop("Forms", "current") else {
        panic!()
    };
    let dump = format!("{form:?}");
    assert!(!dump.contains("sk-abc123"));
}

#[test]
fn form_toggle_and_step_keys_edit_through_forms_callbacks() {
    let mut r = rig(Case::Normal, 6);
    r.hub.nav.go("settings", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    let ev = r.key(Key::Return);
    assert_eq!(
        ev,
        vec![ApiEvent::FormsSetFlag {
            row: "show-hidden".into(),
            on: true
        }]
    );
    r.key(Key::DownArrow);
    let ev = r.key(Key::RightArrow);
    assert_eq!(
        ev,
        vec![ApiEvent::FormsStep {
            row: "sort".into(),
            dir: 1
        }]
    );
    let Value::Struct(form) = r.prop("Forms", "current") else {
        panic!()
    };
    assert_eq!(form.get_field("dirty"), Some(&Value::Bool(true)));
    // PageDown changes the page
    let ev = r.key(Key::PageDown);
    assert_eq!(ev, vec![ApiEvent::FormsSetPage { page: 1 }]);
}

#[test]
fn the_hint_list_has_entries_and_a_menu_layer_shrinks_it_to_select_and_close() {
    let mut r = rig(Case::Normal, 6);
    let Value::Model(m) = r.prop("Input", "hints") else {
        panic!()
    };
    use slint::Model;
    assert!(m.row_count() >= 3);
    r.key(Key::Menu);
    let Value::Model(m) = r.prop("Input", "hints") else {
        panic!()
    };
    assert_eq!(m.row_count(), 2, "a menu shows Select and Close only");
}

#[test]
fn a_theme_swap_restores_route_layer_and_focus() {
    let mut r = rig(Case::Normal, 20);
    r.hub.nav.go("library", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    r.key(Key::RightArrow);
    r.key(Key::Menu);
    assert_eq!(r.s("Nav", "layer"), "context-menu");
    // swap: a fresh instance of the same theme (a new interpreted component), same hub
    let def = compile(&theme());
    let b = def.create().unwrap();
    b.window().set_size(PhysicalSize::new(1920, 1080));
    let b = Rc::new(Shown::new(b).unwrap());
    r.hub.host.detach();
    r.hub.attach(b.clone());
    r.inst = b;
    assert_eq!(r.s("Nav", "route"), "library");
    assert_eq!(r.s("Nav", "layer"), "context-menu");
    assert_eq!(r.n("Library", "selected-index"), 1.0);
    // like the host does after a swap: focus the theme, then keys work at once
    r.inst.invoke("lco-focus", &[]).unwrap();
    let ev = r.key(Key::Return);
    assert!(
        matches!(&ev[0], ApiEvent::ActionsInvoke { id, .. } if id == "game.play"),
        "{ev:?}"
    );
}

#[test]
fn a_late_game_update_reaches_the_theme_model_row() {
    let mut r = rig(Case::Normal, 10);
    let mut g = r.hub.state.library.recent[0].clone();
    g.name = "Renamed late".into();
    let gen_ = r.hub.host.next_generation(&g.key, super::host::Data::Row);
    assert!(matches!(
        r.hub.host.patch_game(&g, gen_),
        super::host::Patch::Applied(_)
    ));
    let Value::Model(m) = r.prop("Library", "recent") else {
        panic!()
    };
    use slint::Model;
    let Some(Value::Struct(row)) = m.row_data(0) else {
        panic!()
    };
    assert_eq!(
        row.get_field("name"),
        Some(&Value::String("Renamed late".into()))
    );
}

#[test]
fn empty_library_and_one_game_do_not_break_keys() {
    for case in [Case::Empty, Case::One] {
        let mut r = rig(case, 5);
        for k in [
            Key::RightArrow,
            Key::LeftArrow,
            Key::Return,
            Key::Menu,
            Key::Escape,
            Key::DownArrow,
            Key::PageDown,
            Key::End,
            Key::Home,
        ] {
            r.key(k);
        }
        r.hub.nav.close_all_layers();
        r.hub.nav.go("library", "").unwrap();
        r.hub.refresh();
        r.inst.invoke("lco-focus", &[]).unwrap();
        for k in [
            Key::RightArrow,
            Key::DownArrow,
            Key::Return,
            Key::End,
            Key::Home,
            Key::PageUp,
        ] {
            r.key(k);
        }
    }
}

#[test]
fn five_thousand_games_are_pushed_once_and_a_key_press_rewrites_no_list_rows() {
    // counts, not wall time: the model notifications of the theme's lists are what makes a theme
    // slow, and they are the same on every machine and in every build profile
    let mut r = rig(Case::Many, 0);
    r.hub.nav.go("library", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    let Value::Model(games) = r.prop("Library", "games") else {
        panic!()
    };
    use slint::Model;
    assert_eq!(games.row_count(), 5000);
    let before = r.hub.host.list_writes();
    r.key(Key::End);
    assert_eq!(r.n("Library", "selected-index"), 4999.0);
    for _ in 0..20 {
        r.key(Key::PageUp);
    }
    let rows_touched = r.hub.host.list_writes() - before;
    eprintln!("5000 games: 21 key presses touched {rows_touched} list rows");
    // 21 presses may move the selected game and its detail lists a little, never the 5000 rows
    assert!(
        rows_touched <= 21 * 40,
        "{rows_touched} list rows rewritten by 21 key presses"
    );
    assert_eq!(games.row_count(), 5000, "the 5000 rows were not replaced");
}

#[test]
fn rtl_long_name_no_art_hidden_and_unknown_cases_take_keys_on_four_routes_without_errors() {
    for case in [
        Case::Rtl,
        Case::LongNames,
        Case::NoArt,
        Case::Hidden,
        Case::UnknownFields,
        Case::NoTrailer,
    ] {
        let mut r = rig(case, 24);
        for route in ["home", "library", "game", "settings"] {
            r.hub.nav.close_all_layers();
            r.hub.nav.go_root("home", "").unwrap();
            if route != "home" {
                r.hub.nav.go(route, "").unwrap();
            }
            r.hub.refresh();
            r.inst.invoke("lco-focus", &[]).unwrap();
            r.key(Key::DownArrow);
            r.key(Key::RightArrow);
        }
        assert!(r.hub.host.take_errors().is_empty());
    }
}

// ---- NavMath: the focus math of nav.slint against the tested Rust logic --------------------

fn navmath() -> ComponentInstance {
    crate::testing::init_platform();
    let (def, d) = diagnostics_of(
        r#"
import { NavMath } from "@lco/nav.slint";
export { NavMath }
export component Theme inherits Window {
    public function lco-focus() {}
    public function lco-clear-focus() {}
}
"#,
    );
    assert!(
        d.iter()
            .all(|(l, _)| *l != slint_interpreter::DiagnosticLevel::Error),
        "{d:?}"
    );
    def.unwrap().create().unwrap()
}

fn call(i: &ComponentInstance, f: &str, args: &[Value]) -> f64 {
    match i.invoke_global("NavMath", f, args).unwrap() {
        Value::Number(n) => n,
        v => panic!("{f} returned {v:?}"),
    }
}

fn n(v: usize) -> Value {
    Value::Number(v as f64)
}

#[test]
fn grid_move_matches_lco_input_nav_for_every_cell() {
    use lco_input::{Dir, nav};
    let i = navmath();
    for cols in 1..=7usize {
        for len in 0..=22usize {
            for idx in 0..=len.max(1) {
                for (d, name) in [
                    (Dir::Left, "left"),
                    (Dir::Right, "right"),
                    (Dir::Up, "up"),
                    (Dir::Down, "down"),
                ] {
                    let want = nav::move_index(idx, d, cols, len);
                    let got = call(
                        &i,
                        "grid-move",
                        &[n(idx), Value::String(name.into()), n(cols), n(len)],
                    );
                    assert_eq!(
                        got as usize, want,
                        "grid-move({idx}, {name}, cols {cols}, len {len})"
                    );
                }
            }
        }
    }
}

#[test]
fn page_step_and_clamp_step_match_rust() {
    use lco_input::nav;
    let i = navmath();
    for len in 0..=12usize {
        for idx in 0..len.max(1) {
            for step in [1usize, 3, 6] {
                for fwd in [true, false] {
                    let want = nav::page(idx, step, fwd, len);
                    let got = call(
                        &i,
                        "page-step",
                        &[n(idx), n(step), Value::Bool(fwd), n(len)],
                    );
                    assert_eq!(got as usize, want, "page({idx},{step},{fwd},{len})");
                }
            }
        }
    }
    let cs = |cur: f64, d: f64, count: f64, wrap: bool| {
        call(
            &i,
            "clamp-step",
            &[
                Value::Number(cur),
                Value::Number(d),
                Value::Number(count),
                Value::Bool(wrap),
            ],
        ) as i64
    };
    assert_eq!(cs(0.0, -1.0, 5.0, false), 0);
    assert_eq!(cs(4.0, 1.0, 5.0, false), 4);
    assert_eq!(cs(0.0, -1.0, 5.0, true), 4);
    assert_eq!(cs(4.0, 1.0, 5.0, true), 0);
    assert_eq!(cs(3.0, 1.0, 0.0, true), 0, "an empty list has only index 0");
}

#[test]
fn scroll_math_pins_clamps_and_centres() {
    let i = navmath();
    let px = |v: f64| Value::Number(v);
    // 10 items of 200 with gap 20, view 1000: the strip is 2180 wide, max offset 1180
    let ps = |cur: f64, slot: f64| {
        call(
            &i,
            "pinned-scroll",
            &[px(cur), px(slot), px(200.0), px(20.0), px(10.0), px(1000.0)],
        )
    };
    assert_eq!(ps(0.0, 1.0), 0.0, "before the slot: no scroll");
    assert_eq!(ps(1.0, 1.0), 0.0);
    assert_eq!(ps(3.0, 1.0), 440.0, "item 3 rests in slot 1");
    assert_eq!(ps(9.0, 1.0), 1180.0, "never scrolls past the last item");
    // content that fits needs no scroll
    assert_eq!(
        call(
            &i,
            "pinned-scroll",
            &[px(2.0), px(0.0), px(200.0), px(20.0), px(3.0), px(1000.0)]
        ),
        0.0
    );
    let cs = |cur: f64| {
        call(
            &i,
            "centered-scroll",
            &[px(cur), px(200.0), px(20.0), px(10.0), px(1000.0)],
        )
    };
    assert_eq!(cs(0.0), 0.0);
    assert_eq!(cs(5.0), 1100.0 + 100.0 - 500.0);
    assert_eq!(cs(9.0), 1180.0);
    assert_eq!(
        call(
            &i,
            "first-visible",
            &[px(440.0), px(200.0), px(20.0), px(2.0)]
        ),
        0.0
    );
    assert_eq!(
        call(
            &i,
            "first-visible",
            &[px(1100.0), px(200.0), px(20.0), px(1.0)]
        ),
        4.0
    );
}

fn action(id: &str, enabled: bool) -> super::mirror::ActionItem {
    super::mirror::ActionItem {
        id: id.into(),
        label: id.into(),
        enabled,
        ..Default::default()
    }
}

#[test]
fn next_action_skips_disabled_entries_both_ways() {
    use super::value::ToValue;
    let i = navmath();
    let items = vec![
        action("a", true),
        action("b", false),
        action("c", false),
        action("d", true),
        action("e", false),
    ];
    let v = items.to_value();
    let f = |cur: i32, dir: i32| {
        call(
            &i,
            "next-action",
            &[
                v.clone(),
                Value::Number(f64::from(cur)),
                Value::Number(f64::from(dir)),
            ],
        ) as i32
    };
    assert_eq!(f(0, 1), 3, "skips two disabled entries");
    assert_eq!(f(3, -1), 0);
    assert_eq!(f(3, 1), 3, "nothing enabled below: stay");
    assert_eq!(f(0, -1), 0, "at the top: stay");
    assert_eq!(f(-1, 1), 0, "from before the start: the first enabled one");
    assert_eq!(f(5, -1), 3, "from past the end: the last enabled one");
}

#[test]
fn next_row_skips_headings_info_and_disabled_rows() {
    use super::mirror::FormRow;
    use super::value::ToValue;
    let i = navmath();
    let row = |kind: &str, enabled: bool| FormRow {
        id: kind.into(),
        kind: kind.into(),
        enabled,
        visible: true,
        ..Default::default()
    };
    let rows = vec![
        row("section", true),
        row("toggle", true),
        row("info", true),
        row("toggle", false),
        row("text", true),
        row("readonly", true),
    ];
    let v = rows.to_value();
    let f = |cur: i32, dir: i32| {
        call(
            &i,
            "next-row",
            &[
                v.clone(),
                Value::Number(f64::from(cur)),
                Value::Number(f64::from(dir)),
            ],
        ) as i32
    };
    assert_eq!(
        call(&i, "first-row", std::slice::from_ref(&v)) as i32,
        1,
        "the heading is not focusable"
    );
    assert_eq!(f(1, 1), 4, "info and the disabled toggle are skipped");
    assert_eq!(f(4, -1), 1);
    assert_eq!(f(4, 1), 4, "read-only is not focusable");
}

#[test]
fn keyboard_column_mapping_follows_key_widths() {
    use super::mirror::OskKey;
    use super::value::ToValue;
    let i = navmath();
    let k = |w: i32| OskKey {
        wide: w,
        enabled: true,
        ..Default::default()
    };
    // a row: 1 1 1 2 1 -> unit x of each key: 0 1 2 3 5, total 6
    let row = vec![k(1), k(1), k(1), k(2), k(1)];
    let v = row.to_value();
    let ux = |c: i32| call(&i, "osk-unit-x", &[v.clone(), Value::Number(f64::from(c))]) as i32;
    assert_eq!((ux(0), ux(1), ux(3), ux(4), ux(5)), (0, 1, 3, 5, 6));
    assert_eq!(call(&i, "osk-units", std::slice::from_ref(&v)) as i32, 6);
    let at = |x2: i32| call(&i, "osk-col-at", &[v.clone(), Value::Number(f64::from(x2))]) as i32;
    assert_eq!(at(1), 0);
    assert_eq!(at(3), 1);
    assert_eq!(at(2 * 3 + 1), 3, "the middle of the wide key");
    assert_eq!(at(2 * 4 + 1), 3, "still inside the wide key");
    assert_eq!(at(2 * 5 + 1), 4);
    assert_eq!(at(999), 4, "past the end: the last key");
    // up/down keeps the horizontal position: the centre of key 3 (x2 = 7) lands on key 1 of a row of unit keys
    let unit_row = vec![k(1), k(1), k(1), k(1), k(1), k(1)];
    let uv = unit_row.to_value();
    let c = call(&i, "osk-center2", &[v.clone(), Value::Number(3.0)]) as i32;
    assert_eq!(c, 8, "2 * 3 + 2");
    assert_eq!(
        call(&i, "osk-col-at", &[uv, Value::Number(f64::from(c))]) as i32,
        4
    );
}

// ---- what the widgets draw: text and visibility read back with ElementHandle ----------------
//
// The core promise is "never an empty tile or a made-up value". These tests read the drawn
// elements (visible Text labels, element types, sizes) of the real widget library, so a widget
// that shows a zero for an unknown value, an empty rectangle for a missing picture, or lets a
// right-to-left name come out changed fails here.

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, ElementRoot};
use std::collections::BTreeSet;

fn text_of(q: ElementQuery) -> BTreeSet<String> {
    q.match_descendants()
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .into_iter()
        .filter_map(|e| e.accessible_label())
        .map(|l| l.to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Every non-empty label of a visible `Text` under the root (invisible elements are not visited).
fn visible_texts(root: &impl ElementRoot) -> BTreeSet<String> {
    text_of(ElementQuery::from_root(root))
}

fn texts_under(e: &ElementHandle) -> BTreeSet<String> {
    text_of(e.query_descendants())
}

fn typed(root: &impl ElementRoot, ty: &str) -> Vec<ElementHandle> {
    ElementQuery::from_root(root)
        .match_descendants()
        .match_type_name(ty)
        .find_all()
}

/// The same element can be reported more than once by the query, so equal boxes are one.
fn dedup(v: Vec<ElementHandle>) -> Vec<ElementHandle> {
    let mut seen = Vec::new();
    v.into_iter()
        .filter(|e| {
            let k = (
                e.absolute_position().x as i64,
                e.absolute_position().y as i64,
                e.size().width as i64,
                e.size().height as i64,
            );
            if seen.contains(&k) {
                false
            } else {
                seen.push(k);
                true
            }
        })
        .collect()
}

fn typed_under(e: &ElementHandle, ty: &str) -> Vec<ElementHandle> {
    dedup(
        e.query_descendants()
            .match_descendants()
            .match_type_name(ty)
            .find_all(),
    )
}

/// The title text of a tile: what its title strip (a `Marquee`) draws.
fn tile_title(t: &ElementHandle) -> BTreeSet<String> {
    typed_under(t, "Marquee")
        .iter()
        .flat_map(texts_under)
        .collect()
}

fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

const FIELD_ROWS: &str = r#"
import { WStyle, WDefaults, FieldList } from "@lco/widgets.slint";
import { Field } from "@lco/api.slint";
export component Theme inherits Window {
    public function lco-focus() {}
    in property <bool> hide-unknown: false;
    width: 800px; height: 600px;
    FieldList {
        hide-unknown: root.hide-unknown;
        fields: [
            { key: "g", label: "Genre", state: "value", text: "Action" },
            { key: "y", label: "Year", state: "unknown" },
            { key: "d", label: "Developer", state: "loading" },
            { key: "s", label: "Score", state: "value", text: "88", stale: true, overridden: true },
            { key: "z", label: "Playtime", state: "value", text: "0" },
        ];
    }
}
"#;

#[test]
fn field_rows_draw_unknown_as_a_dash_loading_as_a_skeleton_and_value_as_its_text() {
    crate::testing::init_platform();
    let (def, d) = diagnostics_of(FIELD_ROWS);
    assert!(def.is_some(), "{d:?}");
    let inst = Shown::new(def.unwrap().create().unwrap()).unwrap();
    let rows = typed(&*inst, "FieldRow");
    // the same row can be reported more than once: key them by their label
    let by_label = |label: &str| -> &ElementHandle {
        rows.iter()
            .find(|r| texts_under(r).contains(label))
            .unwrap_or_else(|| panic!("no row {label}"))
    };
    // value: label and text, no skeleton, no dash
    let g = by_label("Genre");
    assert_eq!(texts_under(g), set(&["Genre", "Action"]));
    assert!(typed_under(g, "Skeleton").is_empty());
    // unknown: an em dash and nothing else, never a zero, an empty string or a skeleton
    let y = by_label("Year");
    assert_eq!(texts_under(y), set(&["Year", "\u{2014}"]));
    assert!(typed_under(y, "Skeleton").is_empty());
    // loading: only the label and one skeleton block; no dash and no value yet
    let l = by_label("Developer");
    assert_eq!(texts_under(l), set(&["Developer"]));
    assert_eq!(typed_under(l, "Skeleton").len(), 1);
    // stale and overridden marks sit next to the value
    let s = by_label("Score");
    assert_eq!(texts_under(s), set(&["Score", "88", "cached", "edited"]));
    // a real zero is drawn as a zero: only unknown and loading are different
    let z = by_label("Playtime");
    assert_eq!(texts_under(z), set(&["Playtime", "0"]));
}

#[test]
fn hide_unknown_removes_the_unknown_row_from_what_is_drawn() {
    crate::testing::init_platform();
    let (def, _) = diagnostics_of(FIELD_ROWS);
    let inst = Shown::new(def.unwrap().create().unwrap()).unwrap();
    assert!(visible_texts(&*inst).contains("Year"));
    inst.set_property("hide-unknown", Value::Bool(true))
        .unwrap();
    let drawn = visible_texts(&*inst);
    assert!(
        !drawn.contains("Year") && !drawn.contains("\u{2014}"),
        "{drawn:?}"
    );
    assert!(
        drawn.contains("Genre") && drawn.contains("Developer"),
        "{drawn:?}"
    );
}

/// The test theme's own game page fed with the mock data: every field row must be drawn as its
/// state says, whatever the data is.
#[test]
fn the_game_page_draws_each_field_the_way_its_state_says() {
    let mut r = rig(Case::UnknownFields, 6);
    r.hub.nav.go("game", "").unwrap();
    r.hub.refresh();
    r.settle();
    let Value::Struct(sel) = r.prop("Library", "selected") else {
        panic!()
    };
    let Some(Value::Model(fields)) = sel.get_field("fields").cloned() else {
        panic!()
    };
    use slint::Model;
    let rows = typed(&**r.inst, "FieldRow");
    let (mut unknown, mut loading, mut value) = (0, 0, 0);
    for f in fields.iter() {
        let Value::Struct(f) = f else { panic!() };
        let get = |k: &str| match f.get_field(k) {
            Some(Value::String(s)) => s.to_string(),
            _ => String::new(),
        };
        let (label, state, text) = (get("label"), get("state"), get("text"));
        let row = rows
            .iter()
            .find(|e| texts_under(e).contains(&label))
            .unwrap_or_else(|| panic!("field {label:?} is not drawn at all"));
        let t = texts_under(row);
        match state.as_str() {
            "unknown" => {
                unknown += 1;
                assert!(t.contains("\u{2014}"), "{label}: {t:?}");
                assert!(typed_under(row, "Skeleton").is_empty(), "{label}");
            }
            "loading" => {
                loading += 1;
                assert_eq!(typed_under(row, "Skeleton").len(), 1, "{label}");
                assert!(!t.contains("\u{2014}"), "{label}: {t:?}");
            }
            _ => {
                value += 1;
                assert!(typed_under(row, "Skeleton").is_empty(), "{label}");
                assert!(!text.is_empty(), "{label}: a value field without text");
                assert!(t.contains(&text), "{label}: {t:?} lacks {text:?}");
            }
        }
    }
    assert!(
        unknown >= 1 && loading >= 1 && value >= 1,
        "the mock case must hold all three states: {unknown} {loading} {value}"
    );
}

fn tiles_on_library(case: Case, n: usize) -> Rig {
    let mut r = rig(case, n);
    r.hub.nav.go("library", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    r.settle();
    r
}

fn game_names(r: &Rig) -> Vec<String> {
    use slint::Model;
    let Value::Model(m) = r.prop("Library", "games") else {
        panic!()
    };
    m.iter()
        .map(|g| match g {
            Value::Struct(g) => match g.get_field("name") {
                Some(Value::String(s)) => s.to_string(),
                v => panic!("{v:?}"),
            },
            v => panic!("{v:?}"),
        })
        .collect()
}

/// A cover frame is never empty: it draws a picture, or without one a filled fallback block.
fn assert_cover_is_filled(cover: &ElementHandle, what: &str) {
    let (w, h) = (cover.size().width, cover.size().height);
    assert!(w > 1.0 && h > 1.0, "{what}: empty cover box {w}x{h}");
    let pictures = typed_under(cover, "Image");
    let fills = typed_under(cover, "Rectangle")
        .iter()
        .any(|f| f.size().width >= w - 0.5 && f.size().height >= h - 0.5);
    assert!(
        pictures
            .iter()
            .any(|p| p.size().width >= w - 0.5 && p.size().height >= h - 0.5)
            || fills,
        "{what}: the cover draws neither a full picture nor a full fallback"
    );
}

#[test]
fn cover_art_without_pixels_draws_a_full_fallback_and_with_pixels_a_picture() {
    crate::testing::init_platform();
    let (def, d) = diagnostics_of(
        r#"
import { CoverArt } from "@lco/widgets.slint";
export component Theme inherits Window {
    public function lco-focus() {}
    in property <image> pic;
    width: 400px; height: 400px;
    CoverArt { width: 200px; height: 300px; source: root.pic; }
}
"#,
    );
    assert!(def.is_some(), "{d:?}");
    let inst = Shown::new(def.unwrap().create().unwrap()).unwrap();
    for e in ElementQuery::from_root(&*inst)
        .match_descendants()
        .find_all()
    {
        eprintln!("{:?} {:?}", e.type_name(), e.size());
    }
    // a component used directly under the window reports no type name, so count by type and size:
    // the fallback is a Rectangle as large as the frame, and a picture replaces it
    let full = |ty: &str| {
        dedup(typed(&*inst, ty))
            .iter()
            .filter(|e| e.size().width == 200.0 && e.size().height == 300.0)
            .count()
    };
    let (rects_before, images_before) = (full("Rectangle"), full("Image"));
    assert_eq!(images_before, 0, "no pixels, no picture");
    assert!(
        rects_before >= 1,
        "no pixels: a fallback block as large as the frame"
    );
    let px = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(8, 8);
    inst.set_property("pic", Value::Image(slint::Image::from_rgba8(px)))
        .unwrap();
    assert_eq!(full("Image"), 1, "pixels are drawn as a picture");
    assert_eq!(
        full("Rectangle"),
        rects_before - 1,
        "and the fallback block is gone"
    );
}

#[test]
fn every_tile_draws_art_or_a_fallback_and_its_name_never_an_empty_tile() {
    let with = tiles_on_library(Case::Normal, 12);
    let without = tiles_on_library(Case::NoArt, 12);
    let with_tiles = typed(&**with.inst, "Tile");
    assert!(!with_tiles.is_empty());
    for (case, r) in [("normal", &with), ("no art", &without)] {
        let names = game_names(r);
        let tiles = typed(&**r.inst, "Tile");
        assert!(!tiles.is_empty(), "{case}: no tile drawn");
        let mut titled = 0;
        for t in &tiles {
            let art = typed_under(t, "CoverArt");
            assert!(!art.is_empty(), "{case}: a tile has no cover frame");
            assert_cover_is_filled(&art[0], case);
            // the grid shows a title on the focused tile only; any title drawn is a real name
            let shown = tile_title(t);
            titled += usize::from(!shown.is_empty());
            assert!(
                shown.iter().all(|s| names.contains(s)),
                "{case}: tile shows {shown:?}, not one of {names:?}"
            );
        }
        assert!(
            titled >= 1,
            "{case}: no tile drew a title, not even the focused one"
        );
    }
}

#[test]
fn right_to_left_names_are_drawn_unchanged_and_the_theme_is_told_rtl() {
    let r = tiles_on_library(Case::Rtl, 12);
    assert!(matches!(r.prop("Lco", "rtl"), Value::Bool(true)));
    let normal = tiles_on_library(Case::Normal, 12);
    assert!(matches!(normal.prop("Lco", "rtl"), Value::Bool(false)));
    let names = game_names(&r);
    let drawn = visible_texts(&**r.inst);
    let rtl_chars = |s: &String| s.chars().any(|c| ('\u{590}'..='\u{8ff}').contains(&c));
    let rtl_names: Vec<&String> = names.iter().filter(|n| rtl_chars(n)).collect();
    assert!(
        rtl_names.len() >= 2,
        "the mock has right-to-left names: {names:?}"
    );
    // some right-to-left names are on screen, byte for byte as the data has them
    let shown: Vec<_> = rtl_names.iter().filter(|n| drawn.contains(**n)).collect();
    assert!(!shown.is_empty(), "no right-to-left name drawn: {drawn:?}");
    // and the widgets add nothing: every drawn tile text is a game name from the model
    for t in typed(&**r.inst, "Tile") {
        for s in tile_title(&t) {
            assert!(names.contains(&s), "tile title {s:?} is not a game name");
        }
    }
}

#[test]
fn the_busy_toast_ring_draws_with_no_percent_text() {
    // A ProgressRing of -1 is a spinning arc, not 0 percent. The arc is a Path and its commands
    // cannot be read back, so what is asserted here is that the busy toast draws a ring element
    // of the full size and no number; the arc itself is covered by the gallery goldens.
    crate::testing::init_platform();
    let (def, d) = diagnostics_of(
        r#"
import { WStyle, WDefaults, ToastStack } from "@lco/widgets.slint";
export component Theme inherits Window {
    public function lco-focus() {}
    width: 800px; height: 600px;
    ToastStack { items: [{ id: "t", text: "Working", kind: "busy", progress: -1.0 }]; }
}
"#,
    );
    assert!(def.is_some(), "{d:?}");
    let inst = Shown::new(def.unwrap().create().unwrap()).unwrap();
    let rings = typed(&*inst, "ProgressRing");
    assert_eq!(rings.iter().map(|r| r.size().width as i32).max(), Some(24));
    assert_eq!(visible_texts(&*inst), set(&["Working"]));
}
