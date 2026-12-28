// SPDX-License-Identifier: GPL-3.0-only
// The themes page of NXE picks the backdrop, and the other themes stand under what NXE can be set to: wiring checks on the
// sources (it is only drawn by a real run).

const PICKER: &str = include_str!("../../../nxe/nxe/screens/theme-picker.slint");
const STAGE: &str = include_str!("../../../nxe/nxe/components/stage.slint");
const HOME: &str = include_str!("../../../nxe/nxe/screens/home.slint");
const DOORS: &str = include_str!("../../../nxe/nxe/components/doors.slint");

#[test]
fn the_sky_goes_through_the_host() {
    // the one under the cursor is shown by Params.preview (in Params.preview-id), A keeps it
    assert!(PICKER.contains("Params.preview(\"backdrop\""));
    assert!(PICKER.contains("Params.options(\"backdrop\")"));
    assert!(PICKER.contains("Params.set(\"backdrop\""));
}

#[test]
fn every_other_theme_has_a_row_that_changes_to_it() {
    // without them nobody gets out of NXE: a theme that is installed could not be chosen on any screen
    assert!(PICKER.contains("others: Math.max(0, Themes.installed.length - 1);"));
    assert!(PICKER.contains("count: 3 + root.own + root.others;"));
    let one = "Themes.apply(Themes.installed[root.place(rows.current)].id)";
    assert_eq!(PICKER.matches("Themes.apply").count(), 1);
    assert!(PICKER.contains(one));
    // A alone does it: LB and RB, which turn the values above, are turned away before (`!round`)
    let change = &PICKER[PICKER.find("function change(").unwrap()..];
    assert!(change.find("else if (!round) { }").unwrap() < change.find(one).unwrap());
}

#[test]
fn the_sky_preview_is_dropped_when_the_picker_is_gone() {
    // the stage does not rely on the page cleaning up (motion off removes it at once)
    assert!(STAGE.contains("Nav.route == \"theme-picker\" ? Params.shown(\"backdrop\")"));
}

#[test]
fn home_under_the_picker_stands_without_its_entry() {
    assert!(HOME.contains("behind: Nav.route == \"theme-picker\""));
    assert!(DOORS.contains("root.behind"));
}

#[test]
fn a_change_while_fading_keeps_the_whole_design_as_before() {
    assert!(STAGE.contains("if (!over.running) { root.design-before = root.design-now; }"));
}

#[test]
fn home_under_the_picker_puts_out_its_names_and_counter() {
    // the page behind has no chrome of its own while the picker stands over it; the row, orb and profile stay
    assert!(HOME.contains("property <bool> under: Nav.route == \"theme-picker\";"));
    assert!(HOME.contains("visible: !root.under;"));
    assert!(HOME.contains("Test.bare || root.under ? 0"));
}

#[test]
fn the_picker_hint_is_short_enough_for_its_slate() {
    // it fits one line at 100 % and may wrap into the two lines of its box at a bigger text size
    assert!(PICKER.contains("A keeps it. B goes back."));
    assert!(!PICKER.contains("Shown now"));
    assert!(PICKER.contains("height: 44 * Lco.px"));
}
