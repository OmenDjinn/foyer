//! Tests for the hardening pass of the widget library (round h3): focus and index handling of the
//! lists, forms, dialogs and the keyboard, the text floor, the timers. Most tests compile a tiny
//! inline theme around one widget and press real keys. The tests of the base theme are in
//! `base_theme_tests`, the licence audit in `licence_tests`.

use super::contract_tests::{block_on, themes_dir};
use super::events::ApiEvent;
use super::mock::Case;
use super::testing::{Shown, advance, press, rig};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, PhysicalSize};
use slint_interpreter::{ComponentInstance, Value};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const HEAD: &str = r#"
import { WStyle, WDefaults, Tile, HRow, VGrid, ListRow, ActionList, ContextMenu, PickerList, FieldList, FieldRow, FormList, PanelView, HintBar, ToastStack, DialogShell, OskGrid, TextEntryBox, Glyph, Button, Toggle, Chip, Pill, ProgressRing, Skeleton, RunnerBadge, Marquee, Focusable, RingFrame, ProgressBar } from "@lco/widgets.slint";
import { Game, Field, ActionItem, Form, FormRow, DialogSpec, OskRow, OskKey, Panel, PanelRow, Choice } from "@lco/api.slint";
"#;

/// Compile `HEAD + body` (which must define `export component Theme inherits Window`).
pub fn inline(body: &str) -> Shown {
    super::testing::init_platform();
    let mut c = slint_interpreter::Compiler::default();
    c.set_library_paths(
        [("lco".to_string(), themes_dir().join("lco"))]
            .into_iter()
            .collect(),
    );
    let src = format!("{HEAD}{body}");
    let r = block_on(c.build_from_source(src, PathBuf::from("inline.slint")));
    let errs: Vec<String> = r
        .diagnostics()
        .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
        .map(|d| d.to_string())
        .collect();
    assert!(errs.is_empty(), "{errs:#?}");
    let inst = r.component("Theme").expect("Theme").create().unwrap();
    inst.window().set_size(PhysicalSize::new(1000, 800));
    let inst = Shown::new(inst).unwrap();
    inst.invoke("lco-focus", &[]).unwrap();
    inst
}

pub fn num(i: &ComponentInstance, p: &str) -> f64 {
    match i.get_property(p).unwrap() {
        Value::Number(n) => n,
        v => panic!("{p} is {v:?}"),
    }
}
pub fn text(i: &ComponentInstance, p: &str) -> String {
    match i.get_property(p).unwrap() {
        Value::String(s) => s.to_string(),
        v => panic!("{p} is {v:?}"),
    }
}
pub fn set(i: &ComponentInstance, p: &str, v: f64) {
    i.set_property(p, Value::Number(v)).unwrap();
    advance(1);
}

pub fn items(n: usize, enabled: impl Fn(usize) -> bool) -> String {
    let v: Vec<String> = (0..n)
        .map(|k| {
            format!(
                "{{ id: \"i{k}\", label: \"Item {k}\", enabled: {} }}",
                enabled(k)
            )
        })
        .collect();
    format!("[{}]", v.join(", "))
}

pub fn num_g(i: &ComponentInstance, g: &str, p: &str) -> f64 {
    match i.get_global_property(g, p).unwrap() {
        Value::Number(n) => n,
        v => panic!("{g}.{p} is {v:?}"),
    }
}
pub fn str_g(i: &ComponentInstance, g: &str, p: &str) -> String {
    match i.get_global_property(g, p).unwrap() {
        Value::String(s) => s.to_string(),
        v => panic!("{g}.{p} is {v:?}"),
    }
}

/// (x, y, width, height, label) of every text whose label contains `part`.
pub fn texts_with(i: &ComponentInstance, part: &str) -> Vec<(f64, f64, f64, f64, String)> {
    use i_slint_backend_testing::ElementHandle;
    ElementHandle::find_by_element_type_name(i, "Text")
        .filter_map(|e| {
            let l = e.accessible_label()?.to_string();
            if !l.contains(part) {
                return None;
            }
            let p = e.absolute_position();
            let s = e.size();
            Some((
                f64::from(p.x),
                f64::from(p.y),
                f64::from(s.width),
                f64::from(s.height),
                l,
            ))
        })
        .collect()
}

// ---- r10-WS-1: VGrid edge fires from the row the key was pressed in -----------------------

#[test]
fn up_from_the_second_row_stays_in_the_grid_and_up_from_the_first_leaves_it() {
    let mut r = rig(Case::Normal, 42);
    r.go_library();
    assert_eq!(r.owner(), "grid");
    r.key(Key::DownArrow); // row 1
    r.key(Key::UpArrow); // row 0: must NOT leave the grid yet
    assert_eq!(
        r.owner(),
        "grid",
        "Up that lands in row 0 does not fire edge"
    );
    r.key(Key::UpArrow); // Up in row 0: the tab zone
    assert_eq!(r.owner(), "tabs");
    r.key(Key::DownArrow);
    assert_eq!(r.owner(), "grid");
    // Down into the last row stays; Down in the last row is the edge (nothing wired: stays)
    for _ in 0..5 {
        r.key(Key::DownArrow);
    }
    assert_eq!(r.owner(), "grid");
}

// ---- r10-WS-7 / r12-BT-3 style: a shrinking list never leaves a stale focus ----------------

#[test]
fn a_shorter_library_clamps_the_focus_and_never_opens_an_empty_key() {
    let mut r = rig(Case::Normal, 42);
    r.go_library();
    r.key(Key::End);
    // the end of the games the page shows (the grid takes a window of the library)
    let far = r.hub.state.library.selected_index;
    assert!(far > 30, "End went to the last shown game: {far}");
    r.hub.state.library.games.truncate(5);
    let last = r.hub.state.library.games[4].key.clone();
    r.hub.refresh();
    let ev = r.key(Key::Return);
    // the theme clamped the index it holds to the games that are left (it was `far` before)
    assert_eq!(
        num_g(&r.inst, "Library", "selected-index"),
        4.0,
        "Library.selected-index after the shrink and a key: {ev:?}"
    );
    assert!(
        ev.contains(&ApiEvent::NavGo {
            route: "game".into(),
            params: last
        }),
        "Return opens the last game that is left, not index {far}: {ev:?}"
    );
}

// ---- r10-WS-7: ActionList, PickerList, ContextMenu ----------------------------------------

fn action_list_theme(open: &str, shut: &str) -> String {
    format!(
        r#"
export component Theme inherits Window {{
    in-out property <int> variant: 0;
    in-out property <int> picked: -1;
    in-out property <string> last;
    out property <int> cur: l.cur;
    out property <length> lh: l.height;
    public function lco-focus() {{ l.take-focus(); }}
    public function lco-clear-focus() {{}}
    property <WStyle> st: WDefaults.dracula;
    l := ActionList {{
        items: root.variant == 0 ? {open} : {shut};
        st: root.st;
        invoked(id) => {{ root.last = id; }}
    }}
}}"#
    )
}

#[test]
fn a_menu_reused_with_fewer_entries_keeps_a_visible_enabled_focus() {
    let t = action_list_theme(&items(12, |_| true), &items(3, |_| true));
    let i = inline(&t);
    for _ in 0..9 {
        press(&i, Key::DownArrow);
    }
    assert_eq!(num(&i, "cur"), 9.0);
    set(&i, "variant", 1.0); // the submenu: 3 entries, `current` is still 9
    assert_eq!(
        num(&i, "cur"),
        2.0,
        "the focus is clamped onto the last entry"
    );
    press(&i, Key::Return);
    assert_eq!(
        text(&i, "last"),
        "i2",
        "Return runs the visible entry, not nothing"
    );
    press(&i, Key::UpArrow);
    assert_eq!(
        num(&i, "cur"),
        1.0,
        "Up moves one entry, it does not jump to row 1 from 9"
    );
}

#[test]
fn a_list_starts_on_its_first_enabled_entry() {
    let t = action_list_theme(&items(5, |k| k >= 2), &items(1, |_| true));
    let i = inline(&t);
    assert_eq!(num(&i, "cur"), 2.0);
    press(&i, Key::Return);
    assert_eq!(text(&i, "last"), "i2");
}

#[test]
fn thirty_entries_scroll_inside_a_capped_height() {
    let t = action_list_theme(&items(30, |_| true), &items(1, |_| true));
    let i = inline(&t);
    // 16 px font: the cap is 30 fonts = 480 px, 30 rows would be 1296 px
    assert!(num(&i, "lh") <= 480.0 + 0.5, "height {}", num(&i, "lh"));
    for _ in 0..29 {
        press(&i, Key::DownArrow);
    }
    assert_eq!(num(&i, "cur"), 29.0);
    press(&i, Key::Return);
    assert_eq!(
        text(&i, "last"),
        "i29",
        "the last entry is reachable and runs"
    );
}

#[test]
fn a_picker_with_thirty_rows_is_capped_and_a_stale_current_is_corrected() {
    let rows = |n: usize| {
        let v: Vec<String> = (0..n)
            .map(|k| format!("{{ id: \"c{k}\", label: \"Choice {k}\", enabled: true }}"))
            .collect();
        format!("[{}]", v.join(", "))
    };
    let t = format!(
        r#"
export component Theme inherits Window {{
    in-out property <int> variant: 0;
    in-out property <int> picked: -1;
    out property <int> cur: p.cur;
    out property <length> ph: p.height;
    public function lco-focus() {{ p.take-focus(); }}
    public function lco-clear-focus() {{}}
    p := PickerList {{
        items: root.variant == 0 ? {} : {};
        st: WDefaults.dracula;
        picked(i) => {{ root.picked = i; }}
    }}
}}"#,
        rows(30),
        rows(4)
    );
    let i = inline(&t);
    assert!(num(&i, "ph") <= 480.5);
    press(&i, Key::End);
    assert_eq!(num(&i, "cur"), 29.0);
    set(&i, "variant", 1.0);
    press(&i, Key::Return);
    assert_eq!(num(&i, "picked"), 3.0, "picks the last of 4, not index 29");
}

// ---- r10-WS-4 / r10-WS-5: FormList --------------------------------------------------------

fn form_theme(can_save: bool, rows: &str) -> String {
    format!(
        r#"
export component Theme inherits Window {{
    in-out property <int> saves: 0;
    in-out property <int> reverts: 0;
    in-out property <string> flag;
    out property <int> cur: f.cur;
    public function lco-focus() {{ f.take-focus(); }}
    public function lco-clear-focus() {{}}
    f := FormList {{
        form: {{ id: "f", title: "F", pages: [], dirty: true, can-save: {can_save}, can-revert: true, errors: {errs},
            rows: {rows} }};
        st: WDefaults.dracula;
        save => {{ root.saves += 1; }}
        revert => {{ root.reverts += 1; }}
        flag-set(id, on) => {{ root.flag = id; }}
    }}
}}"#,
        errs = if can_save { 0 } else { 1 }
    )
}

const ROWS: &str = r#"[
    { id: "s", kind: "section", label: "Section", enabled: true, visible: true },
    { id: "i", kind: "info", label: "Info", enabled: true, visible: true },
    { id: "t", kind: "toggle", label: "Toggle", enabled: true, visible: true },
    { id: "r", kind: "readonly", label: "Read", text: "x", enabled: true, visible: true }
]"#;

#[test]
fn a_disabled_save_button_does_not_save() {
    let i = inline(&form_theme(false, ROWS));
    assert_eq!(
        num(&i, "cur"),
        2.0,
        "the first editable row, not the heading"
    );
    // Down from the toggle: the read-only row is skipped, Save is next
    press(&i, Key::DownArrow);
    press(&i, Key::Return);
    assert_eq!(
        num(&i, "saves"),
        0.0,
        "Save is shown disabled: Return does nothing"
    );
    press(&i, Key::DownArrow);
    press(&i, Key::Return);
    assert_eq!(num(&i, "reverts"), 1.0, "Revert is enabled and runs");
}

#[test]
fn an_enabled_save_button_saves() {
    let i = inline(&form_theme(true, ROWS));
    press(&i, Key::DownArrow);
    press(&i, Key::Return);
    assert_eq!(num(&i, "saves"), 1.0);
}

#[test]
fn headings_info_and_read_only_rows_are_never_the_focus_or_activated() {
    let rows = r#"[
        { id: "r", kind: "readonly", label: "Read", text: "x", enabled: true, visible: true },
        { id: "t", kind: "toggle", label: "T", enabled: true, visible: true }
    ]"#;
    let i = inline(&form_theme(true, rows));
    // `current` starts at 0, a read-only row: the focus is on the toggle
    assert_eq!(num(&i, "cur"), 1.0);
    press(&i, Key::Return);
    assert_eq!(text(&i, "flag"), "t");
}

// ---- r10-WS-14: a replaced dialog restarts on its own default ------------------------------

#[test]
fn a_progress_dialog_replaced_by_a_confirm_starts_on_the_confirms_default() {
    let t = r#"
export component Theme inherits Window {
    in-out property <int> variant: 0;
    in-out property <int> answer: -1;
    out property <int> sel: d.sel;
    public function lco-focus() { d.take-focus(); }
    public function lco-clear-focus() {}
    d := DialogShell {
        spec: root.variant == 0
            ? { id: "p", kind: "progress", title: "Working", body: "", buttons: ["Hide"], default-index: 0, danger-index: -1, cancel-index: 0, progress: 0.3 }
            : { id: "c", kind: "confirm", title: "Stop?", body: "", buttons: ["Cancel", "Stop"], default-index: 0, danger-index: 1, cancel-index: 0, progress: -1.0 };
        st: WDefaults.dracula;
        responded(i) => { root.answer = i; }
    }
}"#;
    let i = inline(t);
    set(&i, "variant", 1.0);
    // before the fix `selected` was left at whatever the progress dialog had
    assert_eq!(num(&i, "sel"), 0.0);
    press(&i, Key::RightArrow);
    assert_eq!(num(&i, "sel"), 1.0);
    // a third dialog (back to variant 0 then 1 again) restarts on the default
    set(&i, "variant", 0.0);
    set(&i, "variant", 1.0);
    press(&i, Key::Return);
    assert_eq!(
        num(&i, "answer"),
        0.0,
        "the default Cancel answers, the old Stop choice is gone"
    );
}

#[test]
fn a_dialog_whose_default_is_the_second_button_starts_on_it_and_restarts_there() {
    // `default-index: 1` (a "Yes" default): an index of 0 would also be what a stale selection of
    // the first button looks like, so the earlier test with default 0 could not tell
    let t = r#"
export component Theme inherits Window {
    in-out property <int> variant: 0;
    in-out property <int> answer: -1;
    out property <int> sel: d.sel;
    public function lco-focus() { d.take-focus(); }
    public function lco-clear-focus() {}
    d := DialogShell {
        spec: root.variant == 0
            ? { id: "p", kind: "progress", title: "Working", body: "", buttons: ["Hide"], default-index: 0, danger-index: -1, cancel-index: 0, progress: 0.3 }
            : { id: "c" + root.variant, kind: "confirm", title: "Keep?", body: "", buttons: ["No", "Yes"], default-index: 1, danger-index: -1, cancel-index: 0, progress: -1.0 };
        st: WDefaults.dracula;
        responded(i) => { root.answer = i; }
    }
}"#;
    let i = inline(t);
    set(&i, "variant", 1.0);
    assert_eq!(
        num(&i, "sel"),
        1.0,
        "starts on the default, the second button"
    );
    press(&i, Key::LeftArrow);
    assert_eq!(num(&i, "sel"), 0.0);
    // another question with the same default: back on the second button, not on the moved one
    set(&i, "variant", 2.0);
    assert_eq!(
        num(&i, "sel"),
        1.0,
        "the next dialog restarts on its default"
    );
    press(&i, Key::Return);
    assert_eq!(num(&i, "answer"), 1.0, "Return answers the default, Yes");
}

// ---- r10-AN-3 / r10-WS-11 / r18-EU-5: the keyboard ----------------------------------------

fn osk_theme() -> String {
    // row 0: 10 unit keys; row 1: 8 unit keys (centred, so offset by one unit); row 2: one wide done key
    let key = |l: &str, w: i32, kind: &str| {
        format!(
            "{{ label: \"{l}\", action: \"char:{l}\", wide: {w}, kind: \"{kind}\", enabled: true }}"
        )
    };
    let row = |ks: Vec<String>| format!("{{ keys: [{}] }}", ks.join(", "));
    let r0 = row("abcdefghij"
        .chars()
        .map(|c| key(&c.to_string(), 1, "char"))
        .collect());
    let r1 = row("klmnopqr"
        .chars()
        .map(|c| key(&c.to_string(), 1, "char"))
        .collect());
    let r2 = row(vec![
        key("s", 2, "char"),
        key("t", 6, "char"),
        key("u", 2, "char"),
    ]);
    let r3 = row(vec![key("v", 10, "char")]);
    let r4 = row(vec![key("w", 10, "char")]);
    let r5 = row(vec![key("x", 10, "char")]);
    format!(
        r#"
export component Theme inherits Window {{
    in-out property <string> device: "pad";
    in-out property <string> pressed;
    in-out property <string> typed;
    out property <int> krow: o.key-row;
    out property <int> kcol: o.key-col;
    public function lco-focus() {{ o.take-focus(); }}
    public function lco-clear-focus() {{}}
    o := OskGrid {{
        rows: [{r0}, {r1}, {r2}, {r3}, {r4}, {r5}];
        device: root.device;
        st: WDefaults.dracula;
        pressed(a) => {{ root.pressed = a; }}
        typed(t) => {{ root.typed = t; }}
    }}
}}"#
    )
}

#[test]
fn on_a_keyboard_return_is_done_and_home_end_are_not_bound() {
    let i = inline(&osk_theme());
    i.set_property("device", Value::String("keyboard".into()))
        .unwrap();
    press(&i, Key::Return);
    assert_eq!(text(&i, "pressed"), "done");
    i.set_property("pressed", Value::String("".into())).unwrap();
    press(&i, Key::Home);
    press(&i, Key::End);
    assert_eq!(
        text(&i, "pressed"),
        "",
        "Home and End do not press shift or symbols on a keyboard"
    );
    // with a pad they do, and Return presses the focused key
    i.set_property("device", Value::String("pad".into()))
        .unwrap();
    press(&i, Key::Home);
    assert_eq!(text(&i, "pressed"), "shift");
    press(&i, Key::Return);
    assert_eq!(text(&i, "pressed"), "char:a");
}

#[test]
fn special_keys_are_not_typed_but_letters_are() {
    let i = inline(&osk_theme());
    for k in [Key::F9, Key::Insert, Key::F12, Key::Delete, Key::ScrollLock] {
        i.set_property("typed", Value::String("".into())).unwrap();
        press(&i, k);
        assert_eq!(text(&i, "typed"), "", "{k:?} must not be typed");
    }
    press(&i, "q");
    assert_eq!(text(&i, "typed"), "q");
}

#[test]
fn up_and_down_keep_the_horizontal_position_across_rows_of_different_width() {
    let i = inline(&osk_theme());
    // row 1 is 8 keys wide, centred in the 10 unit width: its key 0 ('k') starts at unit 1.
    press(&i, Key::DownArrow);
    assert_eq!((num(&i, "krow"), num(&i, "kcol")), (1.0, 0.0));
    // from row 1 key 0 (centre at unit 1.5 of the keyboard) Down lands on row 2: keys 'wide 2,6,2'
    // start at 0 (units 0-2), so unit 1.5 is the first key; the old math (no row offset) used 0.5
    press(&i, Key::DownArrow);
    assert_eq!((num(&i, "krow"), num(&i, "kcol")), (2.0, 0.0));
    // from the last key of row 1 ('r', unit 8 to 9 of the keyboard; centre 8.5) Down is the wide
    // third key (units 8-10), the old math (7.5) landed on the wide middle key
    press(&i, Key::UpArrow);
    for _ in 0..7 {
        press(&i, Key::RightArrow);
    }
    assert_eq!((num(&i, "krow"), num(&i, "kcol")), (1.0, 7.0));
    press(&i, Key::DownArrow);
    assert_eq!((num(&i, "krow"), num(&i, "kcol")), (2.0, 2.0));
}

// ---- r10-WS-10 / r10-AN-14: Focusable --------------------------------------------------------

#[test]
fn focusable_reports_guide_slash_ctrl_f_and_typed_text() {
    let t = r#"
export component Theme inherits Window {
    in-out property <int> guides: 0;
    in-out property <int> searches: 0;
    in-out property <string> typed;
    public function lco-focus() { f.take-focus(); }
    public function lco-clear-focus() {}
    f := Focusable {
        guide => { root.guides += 1; }
        search => { root.searches += 1; }
        typed(t) => { root.typed = t; }
    }
}"#;
    let i = inline(t);
    press(&i, Key::F1);
    assert_eq!(num(&i, "guides"), 1.0);
    press(&i, "/");
    assert_eq!(num(&i, "searches"), 1.0, "'/' opens the search");
    assert_eq!(text(&i, "typed"), "", "and is not typed into the query");
    press(&i, Key::F3);
    assert_eq!(num(&i, "searches"), 2.0);
    // Ctrl+F: the Control key goes down, then 'f' (the modifier is part of the key event)
    let w = i.window();
    w.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    w.dispatch_event(WindowEvent::KeyPressed { text: "f".into() });
    w.dispatch_event(WindowEvent::KeyReleased { text: "f".into() });
    assert_eq!(num(&i, "searches"), 3.0, "Ctrl+F opens the search");
    assert_eq!(text(&i, "typed"), "", "and is not typed");
    w.dispatch_event(WindowEvent::KeyPressed { text: "z".into() });
    w.dispatch_event(WindowEvent::KeyReleased { text: "z".into() });
    w.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    assert_eq!(text(&i, "typed"), "", "Ctrl+Z is a shortcut, not text");
    // without Control, 'f' is typed
    press(&i, "f");
    assert_eq!(text(&i, "typed"), "f");
    i.set_property("typed", Value::String("".into())).unwrap();
    press(&i, "z");
    assert_eq!(text(&i, "typed"), "z");
    i.set_property("typed", Value::String("".into())).unwrap();
    press(&i, Key::F9);
    press(&i, " ");
    assert_eq!(
        text(&i, "typed"),
        "",
        "a function key and space are not typed text"
    );
}

// ---- r10-WS-6: next-action across a long run of disabled entries -------------------------

#[test]
fn the_search_for_the_next_enabled_entry_passes_ten_and_more_disabled_ones() {
    let t = action_list_theme(
        &items(40, |k| k == 0 || k == 25 || k == 39),
        &items(1, |_| true),
    );
    let i = inline(&t);
    press(&i, Key::DownArrow);
    assert_eq!(num(&i, "cur"), 25.0, "24 disabled entries are skipped");
    press(&i, Key::DownArrow);
    assert_eq!(num(&i, "cur"), 39.0);
    press(&i, Key::UpArrow);
    assert_eq!(num(&i, "cur"), 25.0);
    press(&i, Key::Home);
    assert_eq!(num(&i, "cur"), 0.0);
    press(&i, Key::End);
    assert_eq!(num(&i, "cur"), 39.0);
}

// ---- r10-WS-13: a big jump does not glide through tiles that are not there ---------------

#[test]
fn a_page_jump_of_a_row_snaps_and_a_single_step_glides() {
    let games: Vec<String> = (0..200)
        .map(|k| format!("{{ key: \"g{k}\", name: \"G{k}\" }}"))
        .collect();
    let t = format!(
        r#"
export component Theme inherits Window {{
    out property <bool> snapping: r.snapping;
    out property <int> cur: r.cur;
    public function lco-focus() {{ r.take-focus(); }}
    public function lco-clear-focus() {{}}
    width: 1000px; height: 400px;
    r := HRow {{ games: [{}]; width: 1000px; st: WDefaults.dracula; }}
}}"#,
        games.join(", ")
    );
    let i = inline(&t);
    press(&i, Key::RightArrow);
    assert!(!text_bool(&i, "snapping"), "one step glides");
    press(&i, Key::PageDown);
    assert!(
        text_bool(&i, "snapping"),
        "a page is more than the rendered margin"
    );
    assert!(num(&i, "cur") > 4.0);
    press(&i, Key::End);
    assert!(text_bool(&i, "snapping"));
    assert_eq!(num(&i, "cur"), 199.0);
    press(&i, Key::LeftArrow);
    assert!(!text_bool(&i, "snapping"));
}

pub fn text_bool(i: &ComponentInstance, p: &str) -> bool {
    match i.get_property(p).unwrap() {
        Value::Bool(b) => b,
        v => panic!("{p} is {v:?}"),
    }
}

// ---- r10-WS-2: loops stop; no per-frame clock; motion 0 is still ----------------------------

/// The animation components of the library (theme API 1.9 merge): their `animation-tick()` runs only while something moves
/// (Spring and Timeline ask for no frame at rest, Ambient stops with Motion.idle and reduced motion). Policy question for the
/// next phase: keep them here, or give the widgets a clock that is not per frame.
const ANIMATION_TICK_ALLOWED: &[&str] = &["lco/motion.slint", "lco/page.slint"];

#[test]
fn no_widget_or_theme_reads_the_per_frame_clock() {
    // `animation-tick()` keeps the renderer drawing every frame, even on an idle screen
    let mut bad = vec![];
    for dir in ["lco", "_test-widgets", "_golden-api1"] {
        let mut stack = vec![themes_dir().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "slint")
                    && !ANIMATION_TICK_ALLOWED.iter().any(|a| p.ends_with(a))
                    && std::fs::read_to_string(&p)
                        .unwrap()
                        .contains("animation-tick")
                {
                    bad.push(p.display().to_string());
                }
            }
        }
    }
    assert!(bad.is_empty(), "animation-tick() in {bad:?}");
}

#[test]
fn a_marquee_scrolls_three_cycles_then_rests_and_never_moves_with_motion_zero() {
    let t = r#"
export component Theme inherits Window {
    in-out property <float> motion: 1.0;
    in-out property <bool> on: true;
    out property <length> shift: m.shift;
    out property <bool> moving: m.moving;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    width: 400px; height: 100px;
    m := Marquee { width: 100px; text: "A title that is much too long for its box"; active: root.on; motion: root.motion; }
}"#;
    let i = inline(t);
    assert!(text_bool(&i, "moving"));
    advance(2000);
    assert!(num(&i, "shift") > 0.0, "it scrolls while active");
    // three 7 s cycles, then it rests at the start and the timer stops
    advance(25_000);
    assert!(!text_bool(&i, "moving"), "rests after its cycles");
    assert_eq!(num(&i, "shift"), 0.0);
    // inactive then active again: a new run
    i.set_property("on", Value::Bool(false)).unwrap();
    advance(10);
    i.set_property("on", Value::Bool(true)).unwrap();
    advance(10);
    assert!(text_bool(&i, "moving"));
    // reduced motion: never moves
    set(&i, "motion", 0.0);
    advance(3000);
    assert!(!text_bool(&i, "moving"));
    assert_eq!(num(&i, "shift"), 0.0);
}

#[test]
fn the_caret_does_not_blink_with_motion_zero_and_long_text_keeps_its_end_visible() {
    let t = r#"
export component Theme inherits Window {
    in-out property <float> motion: 1.0;
    in-out property <int> n: 0;
    out property <bool> caret: b.caret-on;
    out property <length> shift: b.shift;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    width: 400px; height: 200px;
    property <WStyle> st: { text: #fff, text-dim: #888, text-on-accent: #000, surface: #111, surface-raised: #222, surface-pill: #333, accent: #f0f, accent-2: #0ff, ring-from: #f0f, ring-to: #0ff, danger: #f00, success: #0f0, warning: #ff0, scrim: #000a, radius: 8px, radius-panel: 6px, radius-button: 6px, font: 16px, u: 1px, min-text: 12px, motion: root.motion };
    b := TextEntryBox { width: 300px; value: root.n == 0 ? "short" : "a really quite long value that cannot fit in the box at all, no way"; st: root.st; }
}"#;
    let i = inline(t);
    assert_eq!(num(&i, "shift"), 0.0);
    set(&i, "n", 1.0);
    assert!(
        num(&i, "shift") > 100.0,
        "long text slides left: {}",
        num(&i, "shift")
    );
    // blinks with motion on
    let a = text_bool(&i, "caret");
    advance(600);
    assert_ne!(a, text_bool(&i, "caret"));
    set(&i, "motion", 0.0);
    for _ in 0..3 {
        advance(600);
        assert!(text_bool(&i, "caret"), "steady with motion 0");
    }
}

/// Phase 6a gate ("no shipped theme animates forever", spec 6 item 5): the caret blinks after the
/// box opens and after each change of its text or cursor, and stops about 10 s later with the
/// caret on (GTK's cursor-blink-timeout), so an open box that nobody types in stops waking the app.
#[test]
fn the_caret_stops_blinking_10_s_after_the_last_change() {
    let i = caret_box();
    advance(5);
    let blinks = |i: &ComponentInstance, what: &str| {
        let a = text_bool(i, "caret");
        advance(600);
        assert_ne!(a, text_bool(i, "caret"), "{what}: the caret blinks");
    };
    let steady = |i: &ComponentInstance, what: &str| {
        for _ in 0..8 {
            assert!(text_bool(i, "caret"), "{what}: the caret is on and still");
            advance(250);
        }
    };
    blinks(&i, "the box opened");
    advance(11_000);
    steady(&i, "11 s after the box opened");
    // the user types: the blink starts again, and stops again
    i.set_property("value", Value::String("hello world again!".into()))
        .unwrap();
    advance(5);
    blinks(&i, "a new character");
    advance(11_000);
    steady(&i, "11 s after the new character");
    // the cursor moves
    set(&i, "cursor", 3.0);
    i.set_property("before", Value::String("hel".into()))
        .unwrap();
    advance(5);
    blinks(&i, "the cursor moved");
    // closed and opened again
    advance(11_000);
    i.set_property("shown", Value::Bool(false)).unwrap();
    advance(5);
    i.set_property("shown", Value::Bool(true)).unwrap();
    advance(5);
    blinks(&i, "opened again");
}

const ST: &str = r#"property <WStyle> st: { text: #fff, text-dim: #888, text-on-accent: #000, surface: #111, surface-raised: #222, surface-pill: #333, accent: #f0f, accent-2: #0ff, ring-from: #f0f, ring-to: #0ff, danger: #f00, success: #0f0, warning: #ff0, scrim: #000a, radius: 8px, radius-panel: 6px, radius-button: 6px, font: 16px, u: 1px, min-text: 12px, motion: 1.0 };"#;

fn caret_box() -> Shown {
    let t = format!(
        r#"
export component Theme inherits Window {{
    in-out property <string> value: "hello world again";
    in-out property <int> cursor: -1;
    in-out property <string> before: "";
    in-out property <bool> shown: true;
    out property <bool> caret: b.caret-on;
    out property <length> caret-x: b.caret-x;
    out property <length> shift: b.shift;
    out property <length> clip-w: b.clip-w;
    out property <length> caret-right: b.caret-right;
    public function lco-focus() {{}}
    public function lco-clear-focus() {{}}
    width: 400px; height: 200px;
    {ST}
    b := TextEntryBox {{ width: 300px; value: root.value; cursor: root.cursor; before-cursor: root.before; shown: root.shown; st: root.st; }}
}}"#
    );
    inline(&t)
}

#[test]
fn the_caret_is_drawn_at_the_cursor_not_at_the_end() {
    let i = caret_box();
    advance(5);
    let end = num(&i, "caret-x");
    assert!(end > 50.0, "cursor -1 puts the caret at the end: {end}");
    // the host says the cursor is after "hello"
    set(&i, "cursor", 5.0);
    i.set_property("before", Value::String("hello".into()))
        .unwrap();
    advance(5);
    let mid = num(&i, "caret-x");
    assert!(mid > 10.0 && mid < end - 20.0, "mid {mid}, end {end}");
    // a trailing space counts (Slint may drop it when it measures)
    i.set_property("before", Value::String("hello ".into()))
        .unwrap();
    advance(5);
    assert!(num(&i, "caret-x") > mid + 2.0, "a space moves the caret");
    // cursor 0: the caret is at the start
    set(&i, "cursor", 0.0);
    i.set_property("before", Value::String("".into())).unwrap();
    advance(5);
    assert_eq!(num(&i, "caret-x"), 0.0);
    // long text with the cursor at the start: no slide, the start stays visible
    i.set_property(
        "value",
        Value::String("a really quite long value that cannot fit in the box at all, no way".into()),
    )
    .unwrap();
    advance(5);
    assert_eq!(num(&i, "shift"), 0.0);
    // cursor at the end of the long text: slides so the caret is inside the box
    set(&i, "cursor", -1.0);
    assert!(num(&i, "shift") > 100.0);
}

#[test]
fn the_caret_timer_runs_only_while_the_box_is_shown() {
    let i = caret_box();
    i.set_property("shown", Value::Bool(false)).unwrap();
    advance(10);
    let a = text_bool(&i, "caret");
    for _ in 0..6 {
        advance(600);
        assert_eq!(text_bool(&i, "caret"), a, "a hidden box must not blink");
    }
    i.set_property("shown", Value::Bool(true)).unwrap();
    advance(10);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..6 {
        advance(300);
        seen.insert(text_bool(&i, "caret"));
    }
    assert_eq!(seen.len(), 2, "a shown box blinks");
}

#[test]
fn the_context_menu_rows_stay_inside_the_panel() {
    let t = format!(
        r#"
export component Theme inherits Window {{
    out property <length> rows-right: m.rows-right;
    out property <length> panel-w: m.width;
    public function lco-focus() {{}}
    public function lco-clear-focus() {{}}
    width: 800px; height: 600px;
    {ST}
    m := ContextMenu {{ title: "Actions"; items: [{{ id: "a", label: "Play", enabled: true }}, {{ id: "b", label: "Remove", enabled: true }}]; st: root.st; }}
}}"#
    );
    let i = inline(&t);
    advance(5);
    assert!(
        num(&i, "rows-right") <= num(&i, "panel-w") - 8.0,
        "the rows end at {} but the panel is {} wide and padded",
        num(&i, "rows-right"),
        num(&i, "panel-w")
    );
}

// ---- fields ---------------------------------------------------------------------------------

fn field_theme(text: &str, label: &str, kind: &str, width: u32) -> String {
    format!(
        r#"
export component Theme inherits Window {{
    out property <bool> repeated: f.label-repeated;
    out property <length> h: f.natural-h;
    public function lco-focus() {{}}
    public function lco-clear-focus() {{}}
    width: {width}px; height: 400px;
    f := FieldRow {{
        width: parent.width;
        field: {{ key: "k", label: "{label}", kind: "{kind}", state: "value", text: "{text}", provenance: "Steam, today" }};
        show-provenance: true;
        st: WDefaults.dracula;
    }}
}}"#
    )
}

#[test]
fn a_field_whose_value_repeats_its_label_drops_the_label() {
    let i = inline(&field_theme(
        "Last played today",
        "Last played",
        "text",
        600,
    ));
    assert!(text_bool(&i, "repeated"));
    let i = inline(&field_theme("today", "Last played", "text", 600));
    assert!(!text_bool(&i, "repeated"));
}

#[test]
fn a_long_description_field_wraps_and_grows_instead_of_being_cut() {
    let long = "word ".repeat(56); // 280 characters
    let wrapped = inline(&field_theme(long.trim(), "Description", "text", 600));
    let short = inline(&field_theme("short", "Description", "text", 600));
    assert!(
        num(&wrapped, "h") > 3.0 * num(&short, "h"),
        "{} vs {}",
        num(&wrapped, "h"),
        num(&short, "h")
    );
    // a non-wrapping kind stays one line however long its text
    let number = inline(&field_theme(long.trim(), "Size", "number", 600));
    let number_short = inline(&field_theme("5", "Size", "number", 600));
    assert_eq!(num(&number, "h"), num(&number_short, "h"));
}

// ---- the text floor and the light style ---------------------------------------------------------

/// The tokens that are the text floor: a drawn size is safe when one of the top-level arguments of
/// its `Math.max(` is exactly one of these.
const FLOOR_TOKENS: [&str; 4] = ["root.st.min-text", "st.min-text", "Tk.u", "Lco.min-text()"];

/// The top-level arguments of an expression that is one `Math.max(...)` call (`None` otherwise:
/// something is added or multiplied outside the call, or the closing bracket is not the last).
fn math_max_args(expr: &str) -> Option<Vec<&str>> {
    let inner = expr.strip_prefix("Math.max(")?.strip_suffix(')')?;
    let (mut depth, mut start, mut args) = (0i32, 0usize, vec![]);
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return None; // the call closed before the end: `Math.max(a, b) * 0.5)`
                }
            }
            ',' if depth == 0 => {
                args.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim());
    (depth == 0).then_some(args)
}

/// Does the expression make a size smaller than its base: a number below 1 next to a `*`, a `/`
/// by anything but 1, or a bare `px` literal (which is the same on every screen, so it cannot be
/// the couch floor of 1 u = screen height / 50).
fn shrinks_text(expr: &str) -> bool {
    let b = expr.as_bytes();
    let mut j = 0;
    while j < b.len() {
        if b[j].is_ascii_digit() || b[j] == b'.' {
            let st = j;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            let before = expr[..st].trim_end();
            let after = expr[j..].trim_start();
            let ident_before = before
                .chars()
                .last()
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
            let Ok(v) = expr[st..j].parse::<f64>() else {
                continue;
            };
            if ident_before {
                continue;
            }
            if after.starts_with("px") || after.starts_with("pt") {
                return true;
            }
            if (before.ends_with('*') || after.starts_with('*')) && v < 1.0 {
                return true;
            }
            if before.ends_with('/') && v != 1.0 {
                return true;
            }
        } else {
            if b[j] == b'/' && !expr[..j].trim_end().is_empty() {
                // `a / b` with a divisor that is not a plain number: it can be any size
                let rest = expr[j + 1..].trim_start();
                if !rest.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
                    return true;
                }
            }
            j += 1;
        }
    }
    false
}

/// Every `font-size:` expression of a source that can draw below the floor: it shrinks its base
/// (see `shrinks_text`) and is not exactly a `Math.max(` that has the floor token as one of its
/// top-level arguments. A property declaration (`in property <length> font-size: 16px;`) and
/// `default-font-size` are not drawn sizes and are not looked at.
fn text_sizes_below_the_floor(src: &str) -> Vec<String> {
    let mut bad = vec![];
    let mut at = 0;
    while let Some(k) = src[at..].find("font-size:") {
        let k = at + k;
        let value_start = k + "font-size:".len();
        at = value_start;
        let line_start = src[..k].rfind('\n').map_or(0, |i| i + 1);
        let line_end = src[k..].find('\n').map_or(src.len(), |i| k + i);
        let line = &src[line_start..line_end];
        // a declaration (`in property <length> font-size: 16px;`) and `default-font-size` are not
        // drawn sizes
        if line.contains("property <") || src[..k].ends_with("default-") {
            continue;
        }
        // a Text that is not shown and has no size draws nothing: the probe of lco/text.slint that measures a font
        if line.contains("visible: false") && line.contains("width: 0px") {
            continue;
        }
        // the expression runs to the first `;` or closing brace, over as many lines as it takes
        let end = src[value_start..]
            .find([';', '}'])
            .map_or(src.len(), |i| value_start + i);
        let expr = src[value_start..end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let mut bads = size_expr_is_small(&expr);
        // `font-size: root.tiny`: look at what the property is set to in this source
        if !bads
            && let Some(name) = expr
                .strip_prefix("root.")
                .or_else(|| expr.strip_prefix("self."))
                .filter(|n| {
                    n.chars()
                        .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                })
                .filter(|n| *n != "font-size")
        {
            bads = property_defaults(src, name)
                .iter()
                .any(|d| size_expr_is_small(d));
        }
        if bads {
            let n = src[..k].matches('\n').count() + 1;
            bad.push(format!("line {n}: {}", line.trim()));
        }
    }
    bad
}

/// Can this size expression draw below the floor: it shrinks its base and is not a `Math.max(`
/// with the floor token as a top-level argument.
fn size_expr_is_small(expr: &str) -> bool {
    let floored =
        math_max_args(expr).is_some_and(|args| args.iter().any(|a| FLOOR_TOKENS.contains(a)));
    shrinks_text(expr) && !floored
}

/// The expressions a property of this name is given in the source: its default
/// (`property <length> name: expr;`) and any `name: expr;` binding.
fn property_defaults(src: &str, name: &str) -> Vec<String> {
    let mut v = vec![];
    let pat = format!("{name}:");
    let mut at = 0;
    while let Some(k) = src[at..].find(&pat) {
        let k = at + k;
        at = k + pat.len();
        let before_ok = src[..k]
            .chars()
            .last()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_'));
        if !before_ok {
            continue;
        }
        let end = src[at..].find([';', '}']).map_or(src.len(), |i| at + i);
        v.push(
            src[at..end]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    v
}

#[test]
fn the_text_size_lint_catches_what_it_should() {
    let bad =
        |s: &str| !text_sizes_below_the_floor(&format!("Text {{ font-size: {s}; }}")).is_empty();
    // a ratio below 1
    assert!(bad("root.st.font * 0.9"));
    assert!(bad("root.st.font * .5"));
    assert!(bad("0.95 * u"));
    assert!(bad("Tk.u * 0.8"));
    // a division, by a number or by something else
    assert!(bad("root.st.font / 2"));
    assert!(bad("root.st.font / root.k"));
    assert!(bad("Tk.u / 1.8"));
    // a bare length: the same on every screen
    assert!(bad("8px"));
    assert!(bad("12px"));
    assert!(bad("cond ? 14px : root.st.font"));
    // a Math.max that is not the floor: the floor is only in a product, or in a nested call, or
    // something is multiplied outside the call, or the other argument is the small one
    assert!(bad("Math.max(root.st.min-text * 0.5, root.st.font * 0.9)"));
    assert!(bad("Math.max(root.st.font * 0.9, root.st.min-text * 0.5)"));
    assert!(bad("Math.max(root.st.min-text, root.st.font * 0.9) * 0.5"));
    assert!(bad(
        "Math.max(root.st.font * 0.5, Math.min(root.st.min-text, 3px))"
    ));
    assert!(bad("Math.max(root.st.font * 0.5, 10px)"));
    assert!(bad("Math.min(root.st.min-text, root.st.font * 0.9)"));
    // allowed: the floor is a whole argument of the Math.max, in either place
    assert!(!bad("Math.max(root.st.min-text, root.st.font * 0.9)"));
    assert!(!bad("Math.max(root.st.font * 0.9, root.st.min-text)"));
    assert!(!bad("Math.max(Tk.u, 1 * cu)"));
    assert!(!bad("Math.max(Lco.min-text(), root.st.font * 0.5)"));
    assert!(!bad("Math.max(root.st.min-text, root.size / 2)"));
    // allowed: at or above the base
    assert!(!bad("1 * u"));
    assert!(!bad("1.15 * u"));
    assert!(!bad("root.st.font * 1.2"));
    assert!(!bad("root.st.font / 1"));
    assert!(!bad("root.title-size"));
    // not drawn sizes: a declaration's default and the window's default
    assert!(text_sizes_below_the_floor("in property <length> font-size: 16px;").is_empty());
    assert!(text_sizes_below_the_floor("default-font-size: 16px;").is_empty());
    // the expression over several lines, the value on the next line, and a property that holds
    // the small size
    let many = |s: &str| text_sizes_below_the_floor(s).len();
    assert_eq!(
        many(
            "Text {\n font-size: Math.max(\n root.st.min-text * 0.5,\n root.st.font * 0.5\n );\n}"
        ),
        1
    );
    assert_eq!(many("Text {\n font-size:\n root.st.font * 0.5;\n}"), 1);
    assert_eq!(many("Text { font-size: root.st.font * 0.5 }"), 1);
    assert_eq!(
        many("property <length> tiny: 5px;\nText { font-size: root.tiny; }"),
        1
    );
    assert_eq!(
        many("property <length> ok: root.st.font * 1.2;\nText { font-size: root.ok; }"),
        0
    );
    assert_eq!(
        many("Text {\n font-size: Math.max(\n root.st.min-text,\n root.st.font * 0.5\n );\n}"),
        0
    );
}

/// In a file that declares a scaled unit (`property <length> cu: Tk.u * zoom`), every `font-size:`
/// that uses that unit must be wrapped in `Math.max(Tk.u, ...)`: the literal is 1 or more, but the
/// scale is below 1 on a zoomed card.
fn scaled_text_sizes_without_floor(src: &str) -> Vec<String> {
    let names: Vec<&str> = src
        .lines()
        .filter(|l| l.contains("property <length>") && l.contains(": Tk.u *"))
        .filter_map(|l| l.split("property <length>").nth(1)?.split(':').next())
        .map(str::trim)
        .collect();
    let mut bad = vec![];
    for (n, line) in src.lines().enumerate() {
        let mut rest = line;
        while let Some(k) = rest.find("font-size:") {
            rest = &rest[k + "font-size:".len()..];
            let expr = rest.split(';').next().unwrap_or("").trim();
            let word = |c: u8| c.is_ascii_alphanumeric() || c == b'-' || c == b'_';
            let uses = names.iter().any(|name| {
                expr.match_indices(name).any(|(j, _)| {
                    let b = expr.as_bytes();
                    let end = j + name.len();
                    (j == 0 || !(word(b[j - 1]) || b[j - 1] == b'.'))
                        && (end == b.len() || !word(b[end]))
                })
            });
            if uses && !expr.starts_with("Math.max(Tk.u,") {
                bad.push(format!("line {}: {}", n + 1, line.trim()));
            }
        }
    }
    bad
}

#[test]
fn the_scaled_unit_lint_catches_what_it_should() {
    let head = "property <length> cu: Tk.u * zoom;\n";
    assert!(
        !scaled_text_sizes_without_floor(&format!("{head}Text {{ font-size: 1 * cu; }}"))
            .is_empty()
    );
    assert!(
        !scaled_text_sizes_without_floor(&format!("{head}Text {{ font-size: 1.5 * cu; }}"))
            .is_empty()
    );
    assert!(
        scaled_text_sizes_without_floor(&format!(
            "{head}Text {{ font-size: Math.max(Tk.u, 1 * cu); }}"
        ))
        .is_empty()
    );
    assert!(
        scaled_text_sizes_without_floor(&format!("{head}Text {{ font-size: root.badge-size; }}"))
            .is_empty()
    );
    // a file whose u is the plain Tk.u is not scaled
    assert!(
        scaled_text_sizes_without_floor("property <length> u: Tk.u;\nText { font-size: 1 * u; }")
            .is_empty()
    );
}

fn slint_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            slint_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "slint") {
            out.push(p);
        }
    }
}

// `Lco.revision` bumps now (r4-TA-15), so the old guard against docs saying it does is gone; the
// hub test `lco_revision_bumps_when_a_pure_callback_would_answer_differently` proves the claim.

#[test]
fn no_widget_draws_text_below_the_floor() {
    // every text size in the widget library (and the glyphs) derived by a ratio below 1 must be
    // clamped to WStyle.min-text
    let mut bad = vec![];
    for f in [
        "widgets-core",
        "widgets-data",
        "widgets-lists",
        "widgets-media",
        "widgets-overlay",
        "glyphs",
    ] {
        let src = std::fs::read_to_string(themes_dir().join(format!("lco/{f}.slint"))).unwrap();
        for b in text_sizes_below_the_floor(&src) {
            // the letter on a pad button (A, B, SEL, L3) is part of the drawn glyph and scales
            // with it; the theme sets the glyph size (the base theme draws its own Glyph, whose
            // letters are 1u and are covered by no_base_theme_text_is_below_one_u)
            if f == "glyphs" && b.contains("font-size: root.size *") {
                continue;
            }
            bad.push(format!("{f}.slint {b}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn no_text_size_in_any_shipped_theme_can_shrink_below_the_floor() {
    // the same line scan over every `.slint` file under themes/ (the base theme, the test and
    // golden themes, the widget library's other files), not only the files the two tests above
    // name: a file added later is covered without editing a list
    let mut files = vec![];
    slint_files(&themes_dir(), &mut files);
    assert!(files.len() > 30, "found {} files", files.len());
    let mut bad = vec![];
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        let name = f.strip_prefix(themes_dir()).unwrap().display().to_string();
        for b in text_sizes_below_the_floor(&src) {
            // the letter on a pad button is part of the glyph and scales with it (see above)
            if name.ends_with("glyphs.slint") && b.contains("font-size: root.size *") {
                continue;
            }
            bad.push(format!("{name} {b}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

fn luminance(c: slint::Color) -> f64 {
    let ch = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.red()) + 0.7152 * ch(c.green()) + 0.0722 * ch(c.blue())
}

fn contrast(a: slint::Color, b: slint::Color) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn the_light_and_dracula_styles_keep_readable_contrast() {
    super::testing::init_platform();
    let inst = inline(
        r#"
export { WDefaults }
export component Theme inherits Window {
    public function lco-focus() {}
    public function lco-clear-focus() {}
}"#,
    );
    for style in ["light", "dracula"] {
        let v = inst.get_global_property("WDefaults", style).unwrap();
        let Value::Struct(s) = v else {
            panic!("{style}: {v:?}")
        };
        let col = |k: &str| match s.get_field(k).unwrap() {
            Value::Brush(slint::Brush::SolidColor(c)) => *c,
            v => panic!("{k}: {v:?}"),
        };
        let pairs = [
            ("text", "surface", 7.0),
            ("text", "surface-raised", 7.0),
            ("text-dim", "surface", 4.5),
            ("text-on-accent", "accent", 4.5),
            ("text-on-accent", "accent-2", 3.0),
            ("danger", "surface", 3.0),
            ("success", "surface", 3.0),
            ("warning", "surface", 3.0),
            ("accent", "surface", 3.0),
        ];
        for (a, b, min) in pairs {
            let c = contrast(col(a), col(b));
            assert!(
                c >= min,
                "{style}: {a} on {b} has contrast {c:.2}, wants {min}"
            );
        }
        assert!(
            matches!(s.get_field("min-text"), Some(Value::Number(n)) if *n > 0.0),
            "{style} has a text floor"
        );
    }
}

// ---- r10-AD-10 / r18-A1-8 / r26-AG-1 / r26-AG-2 / r26-AG-5: the contract says what the host does ------

#[test]
fn the_description_is_reserved_the_sort_direction_is_read_only_and_the_comments_tell_the_truth() {
    let api = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    assert!(
        api.contains("in property <bool> sort-desc: false;")
            && !api.contains("in-out property <bool> sort-desc"),
        "the host never reads a theme's write of sort-desc"
    );
    assert!(
        api.contains("RESERVED and always empty"),
        "description is reserved"
    );
    // phase 4 (M4 ui merge, the ui row's contract note on `Library.tabs`): the categories are on
    // the strip now, so the comment names them and no longer promises them
    assert!(
        api.contains(
            "tab strip of the library page: All, Favourites, Recent, then the user's categories that are\n    /// on the strip"
        ),
        "the tab strip comment names what exists today"
    );
    assert!(
        !api.contains("are added in\n    /// phase 4"),
        "no promise of a later phase is left"
    );
    assert!(
        api.contains("/// 1.1: the smallest text size"),
        "min-text carries its tag"
    );
    assert!(
        !api.contains("then the user's categories are"),
        "the old promise is gone"
    );
    for case in [super::mock::Case::Normal, super::mock::Case::UnknownFields] {
        let g = &super::mock::games(case, 3)[0];
        assert!(super::mock::detail(case, g).description.is_empty());
    }
}

// ---- r4-TA-15, r26-AG-4: Lco.revision makes a binding that calls a pure callback run again ----

#[test]
fn mixing_lco_revision_into_a_pure_call_makes_the_binding_answer_again() {
    let inst = inline(
        r#"
import { Library, Lco } from "@lco/api.slint";
export { Library, Lco }
export component Theme inherits Window {
    out property <int> plain: Library.find-index("b");
    out property <int> mixed: Lco.revision >= 0 ? Library.find-index("b") : -9;
    public function lco-focus() {}
    public function lco-clear-focus() {}
}"#,
    );
    let at = Rc::new(std::cell::Cell::new(1.0f64));
    let a2 = at.clone();
    inst.set_global_callback("Library", "find-index", move |_| Value::Number(a2.get()))
        .unwrap();
    // set up: the first read of each binding
    inst.set_global_property("Lco", "revision", Value::Number(1.0))
        .unwrap();
    assert_eq!(num(&inst, "plain"), 1.0);
    assert_eq!(num(&inst, "mixed"), 1.0);
    // the list was re-sorted: the answer is now 4, and the host bumps the revision
    at.set(4.0);
    assert_eq!(
        num(&inst, "plain"),
        1.0,
        "a pure call alone is not run again"
    );
    inst.set_global_property("Lco", "revision", Value::Number(2.0))
        .unwrap();
    assert_eq!(num(&inst, "mixed"), 4.0, "mixed with the revision it is");
}

// ---- r10-AT-10: a push of unchanged data never rebuilds the rows a theme drew ---------------------

#[test]
fn an_unchanged_push_and_a_one_row_change_keep_every_delegate() {
    use crate::host::ApiHost;
    use crate::mirror::Game;
    let inst = Rc::new(inline(
        r#"
export * from "@lco/api.slint";
import { Library } from "@lco/api.slint";
export component Theme inherits Window {
    in-out property <int> built: 0;
    out property <string> third: Library.games[2].name;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    VerticalLayout {
        for g in Library.games : Rectangle {
            init => { root.built += 1; }
            height: 4px;
        }
    }
}"#,
    ));
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let games: Vec<Game> = (0..50).map(|i| Game::new(&format!("g{i}"), "N")).collect();
    h.set_games("Library", "games", &games);
    let built = |i: &ComponentInstance| num(i, "built");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(10));
    let first = built(&inst);
    assert_eq!(first, 50.0, "one delegate per game to start with");
    // the same list again: nothing is rebuilt
    h.set_games("Library", "games", &games);
    h.set_games("Library", "games", &games);
    assert_eq!(
        built(&inst),
        first,
        "an unchanged push built delegates again"
    );
    // one game renamed: its row is rewritten in place, no delegate is made again
    let mut changed = games.clone();
    changed[2].name = "Renamed".into();
    h.set_games("Library", "games", &changed);
    assert_eq!(text(&inst, "third"), "Renamed", "the row did change");
    assert_eq!(built(&inst), first, "a one-row change rebuilt delegates");
    // a game added at the end builds exactly one more
    changed.push(Game::new("g50", "New"));
    h.set_games("Library", "games", &changed);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(10));
    slint::platform::update_timers_and_animations();
    assert_eq!(built(&inst), first + 1.0);
}

// ================================================================================================
// Hardening round 2, themes fix round 1 (h4 themes)
// ================================================================================================

// ---- r26-WL-2 / r26-WL-6: the keyboard keys of the on-screen keyboard ---------------------------

#[test]
fn space_on_a_keyboard_and_a_pad_presses_space() {
    for device in ["keyboard", "pad"] {
        let i = inline(&osk_theme());
        i.set_property("device", Value::String(device.into()))
            .unwrap();
        press(&i, " ");
        assert_eq!(text(&i, "pressed"), "space", "{device}: Space");
        assert_eq!(text(&i, "typed"), "", "{device}: Space is not `typed`");
    }
}

#[test]
fn on_a_keyboard_the_arrows_move_the_text_cursor_and_delete_goes_forward() {
    let i = inline(&osk_theme());
    i.set_property("device", Value::String("keyboard".into()))
        .unwrap();
    for (k, want) in [
        (Key::LeftArrow, "left"),
        (Key::RightArrow, "right"),
        (Key::Delete, "delete"),
    ] {
        i.set_property("pressed", Value::String("".into())).unwrap();
        press(&i, k);
        assert_eq!(text(&i, "pressed"), want, "{k:?} on a keyboard");
    }
    assert_eq!(num(&i, "kcol"), 0.0, "the key focus did not move");
    // a pad keeps the arrows for the key focus
    i.set_property("device", Value::String("pad".into()))
        .unwrap();
    i.set_property("pressed", Value::String("".into())).unwrap();
    press(&i, Key::RightArrow);
    assert_eq!(num(&i, "kcol"), 1.0);
    assert_eq!(text(&i, "pressed"), "", "a pad's Right moves the key focus");
    press(&i, Key::Delete);
    assert_eq!(text(&i, "pressed"), "", "Delete does nothing on a pad");
}

#[test]
fn left_then_typing_inserts_in_the_middle_and_delete_removes_the_next_character() {
    let mut r = rig(Case::Normal, 6);
    r.hub.te.open(super::textentry::OpenSpec {
        owner: "search".into(),
        value: "abc".into(),
        ..Default::default()
    });
    r.hub.nav.open_layer("osk", "").unwrap();
    r.hub.refresh();
    r.inst.invoke("lco-focus", &[]).unwrap();
    assert_eq!(str_g(&r.inst, "Input", "last-device"), "keyboard");
    r.key(Key::LeftArrow);
    r.key(Key::LeftArrow);
    press(&r.inst, "X");
    r.settle();
    assert_eq!(
        r.hub.te.value(),
        "aXbc",
        "typing after two Lefts is in the middle"
    );
    r.key(Key::Delete);
    assert_eq!(
        r.hub.te.value(),
        "aXc",
        "Delete removes the character after the caret"
    );
}

// ---- r26-WL-3: the caret is drawn whole inside the clip -----------------------------------------

#[test]
fn the_caret_is_never_clipped_at_the_end_or_in_the_middle_of_long_text() {
    let i = caret_box();
    let long = "a really quite long value that cannot fit in the box at all, no way";
    i.set_property("value", Value::String(long.into())).unwrap();
    advance(5);
    let clip = num(&i, "clip-w");
    // cursor at the end
    assert!(num(&i, "shift") > 100.0);
    let right = num(&i, "caret-right");
    assert!(
        right <= clip + 0.01 && right > clip - 6.0,
        "end: the caret's right edge is {right}, the clip is {clip} wide"
    );
    // cursor in the middle, far enough in that the text slides
    set(&i, "cursor", 50.0);
    i.set_property("before", Value::String(long[..50].into()))
        .unwrap();
    advance(5);
    assert!(num(&i, "shift") > 0.0, "the slide is on");
    let right = num(&i, "caret-right");
    assert!(
        right <= clip + 0.01 && right > clip - 6.0,
        "middle: the caret's right edge is {right}, the clip is {clip} wide"
    );
}

// ---- r26-WL-4 / r26-TT-6: Glyph and Keycap get the style; ink on fixed faces is fixed dark ------

fn instance_blocks(src: &str, widget: &str) -> Vec<String> {
    // the text of every `Widget { ... }` instance (not `component Widget`), braces matched
    let nocomment: String = src
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let src = nocomment.as_str();
    let mut out = Vec::new();
    let pat = format!("{widget} {{");
    let mut from = 0;
    while let Some(p) = src[from..].find(&pat) {
        let at = from + p;
        from = at + pat.len();
        let before = src[..at].trim_end();
        if before.ends_with("component") || before.ends_with("global") {
            continue;
        }
        // an instance starts a line, follows `:` (`if ... : Glyph {`), `=` or `{`/`}`/`;`
        let mut depth = 1;
        let mut end = from;
        for (k, c) in src[from..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = from + k;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(src[at..end].to_string());
    }
    out
}

fn glyph_keycap_without_st(src: &str) -> Vec<String> {
    let mut bad = Vec::new();
    for w in ["Glyph", "Keycap"] {
        for b in instance_blocks(src, w) {
            // nested widgets inside an instance would be found on their own; look at the instance's
            // own properties only (everything up to the first nested `{`)
            let head = b.split('{').nth(1).unwrap_or("");
            if !head.contains("st:") && !head.contains("st :") {
                bad.push(b.lines().next().unwrap_or("").to_string());
            }
        }
    }
    bad
}

#[test]
fn every_glyph_and_keycap_instance_gets_the_style() {
    let mut files = Vec::new();
    for d in ["lco", "_test-widgets"] {
        slint_files(&themes_dir().join(d), &mut files);
    }
    let mut seen = 0;
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        // the base theme has a private Glyph of its own (parts.slint); only files that import the
        // library's Glyph or Keycap are checked there
        let in_base = f.components().any(|c| c.as_os_str() == "base");
        let imports_lib = src.lines().any(|l| {
            l.trim_start().starts_with("import")
                && l.contains("@lco/")
                && (l.contains("Glyph") || l.contains("Keycap"))
        });
        if in_base && !imports_lib {
            continue;
        }
        seen += instance_blocks(&src, "Glyph").len() + instance_blocks(&src, "Keycap").len();
        let bad = glyph_keycap_without_st(&src);
        assert!(bad.is_empty(), "{}: no `st` on {bad:?}", f.display());
    }
    assert!(seen >= 6, "the lint saw {seen} instances");
    // the lint can fail
    assert_eq!(
        glyph_keycap_without_st("x: Glyph { glyph: \"a\"; size: 4px; }").len(),
        1
    );
    assert!(glyph_keycap_without_st("x: Keycap { st: root.st; label: \"K\"; }").is_empty());
}

#[test]
fn the_face_button_ink_and_the_runner_badge_ink_read_on_their_fixed_faces_in_both_styles() {
    for style in ["light", "dracula"] {
        let mut src = String::new();
        for (set, g) in [
            ("xbox", "a"),
            ("xbox", "b"),
            ("xbox", "x"),
            ("xbox", "y"),
            ("playstation", "a"),
            ("playstation", "b"),
            ("playstation", "x"),
            ("playstation", "y"),
            ("nintendo", "a"),
            ("nintendo", "b"),
            ("nintendo", "x"),
            ("nintendo", "y"),
        ] {
            let id = format!("{set}-{g}");
            src += &format!(
                "        g-{id} := Glyph {{ glyph: \"{g}\"; set: \"{set}\"; st: WDefaults.{style}; }}\n"
            );
        }
        for r in ["wine", "steam", "linux", "libretro", "dosbox", "scummvm"] {
            src += &format!(
                "        r-{r} := RunnerBadge {{ runner: \"{r}\"; label: \"R\"; st: WDefaults.{style}; }}\n"
            );
        }
        let mut props = String::new();
        for (set, g) in [
            ("xbox", "a"),
            ("xbox", "b"),
            ("xbox", "x"),
            ("xbox", "y"),
            ("playstation", "a"),
            ("playstation", "b"),
            ("playstation", "x"),
            ("playstation", "y"),
            ("nintendo", "a"),
            ("nintendo", "b"),
            ("nintendo", "x"),
            ("nintendo", "y"),
        ] {
            let id = format!("{set}-{g}");
            props += &format!(
                "    out property <color> ink-{id}: g-{id}.text-color;\n    out property <color> face-{id}: g-{id}.face-color;\n"
            );
        }
        for r in ["wine", "steam", "linux", "libretro", "dosbox", "scummvm"] {
            props += &format!(
                "    out property <color> ink-{r}: r-{r}.ink;\n    out property <color> face-{r}: r-{r}.face;\n"
            );
        }
        let i = inline(&format!(
            "export component Theme inherits Window {{\n{props}    public function lco-focus() {{}}\n    public function lco-clear-focus() {{}}\n    VerticalLayout {{\n{src}    }}\n}}"
        ));
        let col = |p: &str| match i.get_property(p).unwrap() {
            Value::Brush(slint::Brush::SolidColor(c)) => c,
            v => panic!("{p}: {v:?}"),
        };
        let mut n = 0;
        for id in [
            "xbox-a",
            "xbox-b",
            "xbox-x",
            "xbox-y",
            "playstation-a",
            "playstation-b",
            "playstation-x",
            "playstation-y",
            "nintendo-a",
            "nintendo-b",
            "nintendo-x",
            "nintendo-y",
            "wine",
            "steam",
            "linux",
            "libretro",
            "dosbox",
            "scummvm",
        ] {
            let c = contrast(col(&format!("ink-{id}")), col(&format!("face-{id}")));
            assert!(
                c >= 4.5,
                "{style}: ink on the {id} face has contrast {c:.2}"
            );
            n += 1;
        }
        assert_eq!(n, 18);
    }
}

// ---- r10-WS-2: timers rest; the progress bar follows motion -----------------------------------

#[test]
fn the_skeleton_the_pulse_ring_and_the_running_dot_stop_their_timers_after_a_few_cycles() {
    let t = format!(
        r#"
export component Theme inherits Window {{
    in-out property <float> motion: 1.0;
    in-out property <bool> on: true;
    out property <bool> shim: s.shimmering;
    out property <bool> ring: r.pulsing;
    out property <bool> dot: t.dot-pulsing;
    public function lco-focus() {{}}
    public function lco-clear-focus() {{}}
    width: 600px; height: 400px;
    {ST}
    property <WStyle> st2: {{ text: #fff, text-dim: #888, text-on-accent: #000, surface: #111, surface-raised: #222, surface-pill: #333, accent: #f0f, accent-2: #0ff, ring-from: #f0f, ring-to: #0ff, danger: #f00, success: #0f0, warning: #ff0, scrim: #000a, radius: 8px, radius-panel: 6px, radius-button: 6px, font: 16px, u: 1px, min-text: 12px, motion: root.motion }};
    s := Skeleton {{ x: 0px; width: 80px; height: 20px; active: root.on; motion: root.motion; }}
    r := RingFrame {{ x: 100px; width: 80px; height: 80px; active: root.on; pulse: true; motion: root.motion; }}
    t := Tile {{ x: 200px; width: 100px; height: 150px; game: {{ key: "k", name: "G", running: root.on }}; st: root.st2; }}
}}"#
    );
    let i = inline(&t);
    advance(500);
    for p in ["shim", "ring", "dot"] {
        assert!(text_bool(&i, p), "{p} runs at the start");
    }
    advance(30_000);
    for p in ["shim", "ring", "dot"] {
        assert!(!text_bool(&i, p), "{p} rests after a few cycles");
    }
    // going inactive and active again starts a new run
    i.set_property("on", Value::Bool(false)).unwrap();
    advance(50);
    i.set_property("on", Value::Bool(true)).unwrap();
    advance(300);
    for p in ["shim", "ring", "dot"] {
        assert!(text_bool(&i, p), "{p} runs again after it was off");
    }
    // motion 0: none of them ever runs
    set(&i, "motion", 0.0);
    advance(300);
    for p in ["shim", "ring", "dot"] {
        assert!(!text_bool(&i, p), "{p} does not run with motion 0");
    }
}

#[test]
fn the_progress_bar_glides_with_motion_and_jumps_with_motion_zero() {
    let t = r#"
export component Theme inherits Window {
    in-out property <float> value: 0.0;
    in-out property <float> motion: 1.0;
    out property <length> w: p.fill-w;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    width: 400px; height: 100px;
    p := ProgressBar { width: 200px; value: root.value; motion: root.motion; }
}"#;
    let i = inline(t);
    advance(300);
    // a binding is first evaluated when it is read, and its first value never glides
    assert_eq!(num(&i, "w"), 0.0);
    i.set_property("value", Value::Number(1.0)).unwrap();
    // reading starts the animation (a property is evaluated when it is read)
    let start = num(&i, "w");
    advance(60);
    let mid = num(&i, "w");
    assert!(
        start < 199.0 && mid > start && mid < 199.0,
        "it glides: {start} then {mid}"
    );
    advance(300);
    assert_eq!(num(&i, "w"), 200.0);
    set(&i, "motion", 0.0);
    i.set_property("value", Value::Number(0.25)).unwrap();
    assert_eq!(num(&i, "w"), 50.0, "motion 0 jumps at once");
}

// ---- r26-WL-8: a panel row replaced under the focus -------------------------------------------

#[test]
fn return_on_a_panel_whose_rows_were_replaced_activates_nothing_stale() {
    let t = r#"
export component Theme inherits Window {
    in-out property <int> variant: 0;
    in-out property <string> got;
    out property <int> cur: p.cur;
    public function lco-focus() { p.take-focus(); }
    public function lco-clear-focus() {}
    width: 400px; height: 400px;
    p := PanelView {
        panel: root.variant == 0
            ? { id: "p", title: "T", source: "s", rows: [{ id: "h", kind: "heading", label: "H", enabled: true }, { id: "b1", kind: "button", label: "One", enabled: true }, { id: "b2", kind: "button", label: "Two", enabled: true }, { id: "b3", kind: "button", label: "Three", enabled: true }] }
            : { id: "p", title: "T", source: "s", rows: [{ id: "h", kind: "heading", label: "H", enabled: true }, { id: "t", kind: "text", label: "x", text: "just text", enabled: true }, { id: "d", kind: "button", label: "Off", enabled: false }, { id: "t2", kind: "text", label: "y", text: "more", enabled: true }] };
        activated(id) => { root.got = id; }
    }
}"#;
    let i = inline(t);
    press(&i, Key::DownArrow);
    press(&i, Key::DownArrow);
    assert_eq!(num(&i, "cur"), 3.0, "row 3 is focused");
    i.set_property("variant", Value::Number(1.0)).unwrap();
    advance(5);
    assert_eq!(num(&i, "cur"), -1.0, "no row can take focus any more");
    press(&i, Key::Return);
    assert_eq!(
        text(&i, "got"),
        "",
        "Return activates nothing: row 3 is text now"
    );
}

// ---- r26-WL-5 / r26-RS-1: a long menu's rows end inside the panel -----------------------------

#[test]
fn a_menu_of_thirty_entries_keeps_its_rows_inside_the_panel_in_pill_and_plain_modes() {
    let entries = items(30, |_| true);
    for pill in [false, true] {
        for title in ["Actions", ""] {
            let t = format!(
                r#"
export component Theme inherits Window {{
    out property <length> rows-bottom: m.rows-bottom;
    out property <length> panel-h: m.height;
    public function lco-focus() {{}}
    public function lco-clear-focus() {{}}
    width: 800px; height: 700px;
    {ST}
    m := ContextMenu {{ title: "{title}"; items: {entries}; pill: {pill}; max-h: 420px; st: root.st; }}
}}"#
            );
            let i = inline(&t);
            advance(5);
            let (bottom, h) = (num(&i, "rows-bottom"), num(&i, "panel-h"));
            assert_eq!(h, 420.0, "the panel is capped");
            assert!(
                bottom <= h - 4.0,
                "pill {pill}, title {title:?}: the rows end at {bottom}, the panel at {h}"
            );
            assert!(
                bottom > h * 0.6,
                "the list still uses the room: {bottom} of {h}"
            );
        }
    }
}

// ---- r26-WL-11: the test theme's grid follows the focus owner -----------------------------------

#[test]
fn the_test_theme_draws_the_ring_on_the_grid_only_while_the_grid_owns_the_focus() {
    let mut r = rig(Case::Normal, 42);
    r.go_library();
    assert_eq!(r.owner(), "grid");
    assert!(text_bool(&r.inst, "grid-ring"));
    r.key(Key::UpArrow);
    assert_eq!(r.owner(), "tabs");
    assert!(
        !text_bool(&r.inst, "grid-ring"),
        "no ring while the tabs have the focus"
    );
    r.key(Key::DownArrow);
    assert_eq!(r.owner(), "grid");
    assert!(text_bool(&r.inst, "grid-ring"));
    // a context menu open: the menu owns the keys and the focused tile keeps its ring
    r.key(Key::Menu);
    assert_eq!(r.owner(), "context-menu");
    assert!(text_bool(&r.inst, "grid-ring"));
}

// ---- r10-WS-16: long names stay inside their box --------------------------------------------------

#[test]
fn a_long_name_in_a_marquee_is_elided_inside_its_box_until_it_is_active() {
    let t = r#"
export component Theme inherits Window {
    in-out property <bool> on: false;
    out property <length> text-w: m.text-w;
    out property <length> box-w: m.width;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    width: 400px; height: 100px;
    m := Marquee { width: 100px; text: "A title that is much too long for its box, and then some more words"; active: root.on; }
}"#;
    let i = inline(t);
    advance(5);
    assert!(
        num(&i, "text-w") <= num(&i, "box-w") + 0.01,
        "an inactive name is elided to its box ({} of {})",
        num(&i, "text-w"),
        num(&i, "box-w")
    );
    i.set_property("on", Value::Bool(true)).unwrap();
    advance(5);
    assert!(
        num(&i, "text-w") > num(&i, "box-w") * 2.0,
        "an active name is laid out whole so it can scroll"
    );
}

// ---- r26-RS-5: the Select symbol is drawn large enough to read ---------------------------------------

#[test]
fn the_select_symbol_is_two_rectangles_that_fill_most_of_the_plate() {
    let t = r#"
export component Theme inherits Window {
    out property <length> mark-w: g.view-mark-w;
    out property <length> mark-h: g.view-mark-h;
    out property <length> size: g.size;
    out property <length> plate-w: g.width;
    out property <length> x1: g.view-mark-x1;
    out property <length> y1: g.view-mark-y1;
    out property <length> x2: g.view-mark-x2;
    out property <length> y2: g.view-mark-y2;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    width: 200px; height: 100px;
    g := Glyph { glyph: "select"; set: "xbox"; size: 40px; }
}"#;
    let i = inline(t);
    advance(3);
    let (w, h, s) = (num(&i, "mark-w"), num(&i, "mark-h"), num(&i, "size"));
    assert!(
        w >= 0.4 * s && h >= 0.32 * s,
        "the View marks are {w}x{h} on a {s} px glyph"
    );
    // the two rectangles overlap, stay inside the plate (0.78 of the size tall) and span most of its
    // width
    let (x1, y1, x2, y2) = (num(&i, "x1"), num(&i, "y1"), num(&i, "x2"), num(&i, "y2"));
    let (pw, ph) = (num(&i, "plate-w"), 0.78 * s);
    assert!(x1 >= 0.0 && y1 >= 0.0, "first mark inside: {x1} {y1}");
    assert!(
        x2 + w <= pw && y2 + h <= ph,
        "second mark inside the plate {pw}x{ph}: ends at {} {}",
        x2 + w,
        y2 + h
    );
    assert!(x2 < x1 + w && y2 < y1 + h, "the rectangles overlap");
    assert!(
        (x2 + w - x1) >= 0.6 * s,
        "together they span most of the symbol: {}",
        x2 + w - x1
    );
}

// ---- r26-BS-1: a Glyph given `lb+rb` draws both shoulders instead of a text label -----------------

#[test]
fn a_glyph_given_the_shoulder_pair_draws_both_plates_side_by_side() {
    let t = |set: &str, device: &str| {
        format!(
            r#"
export component Theme inherits Window {{
    public function lco-focus() {{}}
    public function lco-clear-focus() {{}}
    width: 300px; height: 100px;
    Glyph {{ glyph: "lb+rb"; set: "{set}"; device: "{device}"; size: 40px; }}
}}"#
        )
    };
    for (set, l, r) in [
        ("xbox", "LB", "RB"),
        ("playstation", "L1", "R1"),
        ("nintendo", "L", "R"),
    ] {
        let i = inline(&t(set, "pad"));
        advance(3);
        let (a, b) = (texts_with(&i, l), texts_with(&i, r));
        assert_eq!(
            (a.len(), b.len()),
            (1, 1),
            "{set}: {l} and {r} drawn once each"
        );
        assert!(
            b[0].0 > a[0].0 + a[0].2,
            "{set}: the second plate is right of the first: {a:?} {b:?}"
        );
        assert!(
            texts_with(&i, "lb+rb").is_empty(),
            "{set}: the raw value is never drawn as text"
        );
    }
    // on a keyboard the pair is one keycap
    let i = inline(&t("xbox", "keyboard"));
    advance(3);
    assert_eq!(texts_with(&i, "PgUp/PgDn").len(), 1);
    assert!(texts_with(&i, "lb+rb").is_empty());
}
