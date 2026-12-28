use super::*;

fn name() -> Name {
    Name::new(Named::New(None), "")
}

#[test]
fn keys_type_and_backspace() {
    let mut n = name();
    n.key("char:a");
    n.key("char:b");
    n.key("backspace");
    assert_eq!(n.entry.text(), "a");
}

#[test]
fn an_empty_name_is_not_accepted() {
    let mut n = name();
    assert_eq!(n.key("done"), Step::Nothing);
    assert_eq!(n.error, EMPTY);
    n.typed("   ");
    assert_eq!(n.commit(), Step::Nothing);
    n.typed("Racing ");
    assert_eq!(n.error, "");
    assert_eq!(n.key("done"), Step::Done("Racing".into()));
}

#[test]
fn the_name_stops_at_the_most() {
    let mut n = name();
    n.typed(&"x".repeat(NAME_MAX + 9));
    assert_eq!(n.entry.value.len(), NAME_MAX);
}

#[test]
fn a_rename_starts_on_the_old_name() {
    let n = Name::new(Named::Rename(lco_desktop::layout::SlotRef::Default), "Old");
    assert_eq!(n.entry.text(), "Old");
    assert_eq!(n.entry.cursor, 3);
}
