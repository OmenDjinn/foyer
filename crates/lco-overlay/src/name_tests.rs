use super::*;

fn name() -> Name {
    Name::new(For::Profile(Named::New(None)), "")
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
    let old = Named::Rename(lco_desktop::layout::SlotRef::Default);
    let n = Name::new(For::Profile(old), "Old");
    assert_eq!(n.entry.text(), "Old");
    assert_eq!(n.entry.cursor, 3);
}

#[test]
fn a_message_is_longer_than_a_name_and_may_be_empty() {
    let what = For::Message {
        who: "7".into(),
        name: "Ann".into(),
    };
    let mut n = Name::new(what, "Hel");
    assert_eq!(n.entry.owner, "chat:7");
    n.typed(&"o".repeat(NAME_MAX * 3));
    assert_eq!(n.entry.value.len(), NAME_MAX * 3 + 3);
    n.key("clear");
    // nothing is sent then: who has it says so
    assert_eq!(n.key("done"), Step::Done(String::new()));
}
