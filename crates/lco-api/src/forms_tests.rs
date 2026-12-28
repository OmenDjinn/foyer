/// v2 defects-3: a rebuilt list carries a dirty one-of or multichoice row by choice id; an
/// Organize choice that is gone is not carried onto another one, a Lutris row (ids are
/// indexes) keeps its index.
#[test]
fn carry_from_maps_choices_by_id() {
    use super::*;
    let mut old = FormState::new("f", "F", &["One"]);
    old.choice(
        0,
        "org.status",
        "Status",
        &[("a", "A"), ("b", "B"), ("c", "C")],
        0,
    );
    old.choice(0, "org.custom.e", "E", &[("x", "X"), ("y", "Y")], 0);
    old.choice(0, "runner.v", "V", &[("0", "GE"), ("1", "Sys")], 0);
    old.multichoice(
        0,
        "org.tags",
        "Tags",
        &[
            ("1", "Aa", false),
            ("2", "Cafe", false),
            ("3", "Zed", false),
        ],
    );
    old.choose("org.status", 2).unwrap();
    old.choose("org.custom.e", 1).unwrap();
    old.choose("runner.v", 1).unwrap();
    old.toggle_choice("org.tags", 2).unwrap();
    let mut new = FormState::new("f", "F", &["One"]);
    new.choice(0, "org.status", "Status", &[("b", "B"), ("c", "C")], 0);
    new.choice(0, "org.custom.e", "E", &[("x", "X")], 0);
    new.choice(0, "runner.v", "V", &[("0", "GE"), ("1", "Sys")], 0);
    new.multichoice(
        0,
        "org.tags",
        "Tags",
        &[("2", "Cafe", false), ("3", "Zed", false)],
    );
    new.add_choice("org.tags", Choice::new("pending:New", "New"));
    new.carry_from(&old);
    assert_eq!(
        new.get("org.status"),
        Some(Val::Text("c".into())),
        "C by its id"
    );
    assert_eq!(
        new.get("org.custom.e"),
        Some(Val::Text("x".into())),
        "Y is gone: not carried"
    );
    assert_eq!(new.get("runner.v"), Some(Val::Text("1".into())));
    assert_eq!(
        new.get("org.tags"),
        Some(Val::Multi(vec![false, true, false])),
        "Zed by its id"
    );
}

/// D83 (v1 defects-1): a sent row's saved state is what was sent, so an edit made after the
/// send stays dirty, also one back to the old value. A read-only form refuses every edit.
#[test]
fn mark_written_keeps_a_later_edit_dirty() {
    let mut f = FormState::new("f", "F", &["One"]);
    f.toggle(0, "a", "A", false);
    f.toggle(0, "b", "B", false);
    f.toggle(0, "c", "C", false);
    f.set_flag("a", true).unwrap();
    f.set_flag("b", true).unwrap();
    f.set_flag("c", true).unwrap();
    let sent = f.sent(&["a".into(), "b".into()]);
    assert_eq!(sent.ids(), vec!["a", "b"]);
    f.set_read_only(true);
    assert!(f.set_flag("a", false).is_none(), "read-only refuses edits");
    assert!(f.reset_row("b").is_none());
    assert!(f.text_target("a").is_none());
    assert!(f.to_form().rows.iter().all(|r| !r.enabled));
    f.set_read_only(false);
    // edits that slipped past: a back to its old value, b off and on again
    f.set_flag("a", false).unwrap();
    f.set_flag("b", false).unwrap();
    f.set_flag("b", true).unwrap();
    f.mark_written(&sent);
    let left: Vec<String> = f.changes().into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        left,
        vec!["a", "c"],
        "a differs from what was written; c was not sent"
    );
}
use super::*;

fn sample() -> FormState {
    let mut f = FormState::new("settings", "Settings", &["General", "Display"]);
    f.toggle(0, "show-hidden", "Show hidden games", false)
        .choice(
            0,
            "sort",
            "Sort",
            &[
                ("name", "Name"),
                ("played", "Last played"),
                ("time", "Play time"),
            ],
            0,
        )
        .number(1, "scale", "UI scale", false, 1.0, 0.5, 2.0, 0.25, "x")
        .number(1, "vol", "Volume", true, 50.0, 0.0, 100.0, 5.0, "%")
        .text(
            0,
            "opts",
            "Launch options",
            "text",
            "",
            "e.g. %command%",
            Rule::None,
        )
        .secret(0, "key", "API key", false)
        .section(1, "adv", "Advanced");
    f.toggle(1, "debug", "Debug", false);
    f.text(
        1,
        "debug-path",
        "Debug log",
        "path",
        "/tmp/x",
        "",
        Rule::NonEmpty,
    )
    .visible_if("debug", Val::Flag(true));
    f
}

#[test]
fn rows_are_split_into_pages() {
    let mut f = sample();
    let g = f.to_form();
    assert_eq!(g.pages, ["General", "Display"]);
    assert_eq!(
        g.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["show-hidden", "sort", "opts", "key"]
    );
    f.set_page(1);
    assert_eq!(f.to_form().rows[0].id, "scale");
    f.set_page(9);
    f.set_page(-1);
    assert_eq!(f.page(), 1);
}

#[test]
fn toggles_choices_and_dirty_tracking() {
    let mut f = sample();
    assert!(!f.dirty());
    assert_eq!(
        f.set_flag("show-hidden", true),
        Some(Change {
            row: "show-hidden".into(),
            value: Val::Flag(true)
        })
    );
    assert!(f.dirty());
    assert!(f.to_form().can_save && f.to_form().can_revert);
    assert!(f.to_form().rows[0].dirty);
    f.choose("sort", 2);
    let r = f
        .to_form()
        .rows
        .into_iter()
        .find(|r| r.id == "sort")
        .unwrap();
    assert_eq!((r.selected, r.text.as_str()), (2, "Play time"));
    assert!(r.choices[2].checked && !r.choices[0].checked);
    assert_eq!(f.get("sort"), Some(Val::Text("time".into())));
    // reverting restores both
    let rev = f.revert();
    assert_eq!(rev.len(), 2);
    assert!(!f.dirty());
    assert_eq!(f.get("sort"), Some(Val::Text("name".into())));
    assert!(!f.to_form().rows[0].flag);
}

#[test]
fn numbers_clamp_and_snap_to_the_step() {
    let mut f = sample();
    f.set_page(1);
    assert_eq!(f.set_num("scale", 9.0).unwrap().value, Val::Num(2.0));
    assert_eq!(f.set_num("scale", 1.1).unwrap().value, Val::Num(1.0));
    assert_eq!(f.set_num("scale", 1.2).unwrap().value, Val::Num(1.25));
    assert_eq!(f.set_num("scale", f32::NAN), None);
    assert_eq!(f.step("scale", 1).unwrap().value, Val::Num(1.5));
    assert_eq!(f.step("scale", -1).unwrap().value, Val::Num(1.25));
    let r = f
        .to_form()
        .rows
        .into_iter()
        .find(|r| r.id == "scale")
        .unwrap();
    assert_eq!(r.text, "1.25x");
    assert_eq!(f.step("vol", 1).unwrap().value, Val::Num(55.0));
    assert_eq!(
        f.to_form()
            .rows
            .iter()
            .find(|r| r.id == "vol")
            .unwrap()
            .text,
        "55%"
    );
}

#[test]
fn step_on_a_choice_wraps_and_skips_disabled() {
    let mut f = FormState::new("f", "F", &[]);
    f.choice(0, "c", "C", &[("a", "A"), ("b", "B"), ("c", "C")], 0);
    f.rows[0].spec.choices[1].enabled = false;
    assert_eq!(f.step("c", 1).unwrap().value, Val::Text("c".into()));
    assert_eq!(f.step("c", 1).unwrap().value, Val::Text("a".into()));
    assert_eq!(f.step("c", -1).unwrap().value, Val::Text("c".into()));
    assert_eq!(f.choose("c", 1), None, "a disabled choice cannot be chosen");
    assert_eq!(f.choose("c", 7), None);
}

#[test]
fn step_on_a_toggle_flips_it() {
    let mut f = sample();
    assert_eq!(f.step("show-hidden", 1).unwrap().value, Val::Flag(true));
    assert_eq!(f.step("show-hidden", 1).unwrap().value, Val::Flag(false));
    assert_eq!(f.step("show-hidden", 0), None);
}

#[test]
fn visible_if_hides_and_shows_rows() {
    let mut f = sample();
    f.set_page(1);
    let ids = |f: &FormState| {
        f.to_form()
            .rows
            .into_iter()
            .map(|r| r.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&f), ["scale", "vol", "adv", "debug"]);
    f.set_flag("debug", true);
    assert_eq!(ids(&f), ["scale", "vol", "adv", "debug", "debug-path"]);
    f.set_flag("debug", false);
    assert_eq!(ids(&f), ["scale", "vol", "adv", "debug"]);
}

#[test]
fn a_hidden_row_with_an_error_does_not_count_or_block_saving() {
    let mut f = sample();
    f.set_page(1);
    f.set_flag("debug", true);
    assert_eq!(f.commit_text("debug-path", " "), None);
    assert_eq!(f.errors(), 1);
    f.set_flag("debug", false);
    assert_eq!(f.errors(), 0, "the row is hidden now");
    let form = f.to_form();
    assert_eq!(form.errors, 0);
    assert!(!form.can_save, "nothing changed");
    f.set_num("scale", 1.5);
    assert!(
        f.to_form().can_save,
        "a visible change saves; the hidden error does not block"
    );
}

#[test]
fn revert_and_reset_clear_row_errors() {
    let mut f = sample();
    f.set_page(1);
    f.set_flag("debug", true);
    f.commit_text("debug-path", " ");
    assert_eq!(f.errors(), 1);
    f.revert();
    assert_eq!(f.errors(), 0);
    f.set_flag("debug", true);
    f.commit_text("debug-path", " ");
    f.reset_row("debug-path");
    assert_eq!(f.errors(), 0);
}

#[test]
fn a_typed_secret_is_handed_over_once_and_never_kept() {
    let mut f = sample();
    assert!(!f.dirty());
    let c = f.commit_text("key", "sk-1").unwrap();
    assert_eq!(
        c.value,
        Val::Text("sk-1".into()),
        "the owner gets it at commit"
    );
    // applied at once: nothing pending, nothing for save() or revert() to hand over again
    assert!(!f.dirty(), "no pending secret");
    assert!(f.save().is_empty(), "save() never returns a secret");
    assert!(f.revert().is_empty());
    assert_eq!(f.reset_row("key"), None, "a revert has no value to send");
    let r = f
        .to_form()
        .rows
        .into_iter()
        .find(|r| r.id == "key")
        .unwrap();
    assert!(r.secret_set && !r.dirty && r.text.is_empty());
    // a second secret replaces the first the same way
    let c = f.commit_text("key", "sk-2").unwrap();
    assert_eq!(c.value, Val::Text("sk-2".into()));
    assert!(f.save().is_empty());
    // no value that save or revert can return carries text
    f.commit_text("opts", "-x");
    for c in f.save().into_iter().chain(f.revert()) {
        assert_ne!(c.row, "key");
    }
}

#[test]
fn a_rejected_secret_row_error_is_cleared_by_reset_without_a_change() {
    let mut f = sample();
    f.commit_text("key", "sk-1").unwrap();
    f.find("key").unwrap().spec.error = "x".into();
    assert_eq!(f.reset_row("key"), None);
    assert_eq!(f.errors(), 0);
}

#[test]
fn a_min_above_the_max_does_not_panic_and_raises_the_max() {
    // an extension gives `min: 2000000` and the host defaults the max to 1e6
    let mut f = FormState::new("f", "F", &[]);
    f.number(0, "n", "N", false, 5.0, 2_000_000.0, 1_000_000.0, 1.0, "");
    assert_eq!(f.get("n"), Some(Val::Num(2_000_000.0)));
    assert_eq!(f.set_num("n", 9.0).unwrap().value, Val::Num(2_000_000.0));
    assert_eq!(
        f.set_num("n", 3_000_000.0).unwrap().value,
        Val::Num(2_000_000.0)
    );
    f.number(
        0,
        "m",
        "M",
        true,
        f32::NAN,
        f32::NAN,
        f32::INFINITY,
        0.0,
        "",
    );
    assert_eq!(f.set_num("m", 4.0).unwrap().value, Val::Num(0.0));
}

#[test]
fn a_typed_number_is_parsed_clamped_and_snapped() {
    let mut f = sample();
    f.set_page(1);
    assert_eq!(f.commit_number("scale", "9").unwrap().value, Val::Num(2.0));
    assert_eq!(
        f.commit_number("scale", " 1.3 ").unwrap().value,
        Val::Num(1.25)
    );
    assert_eq!(f.commit_number("scale", "abc"), None);
    assert_eq!(f.errors(), 1);
    assert_eq!(f.commit_number("scale", "NaN"), None);
    assert!(f.commit_number("scale", "1").is_some());
    assert_eq!(f.errors(), 0);
    assert_eq!(f.commit_number("nope", "1"), None);
}

#[test]
fn a_number_row_takes_back_what_the_keyboard_was_given() {
    let mut f = sample();
    f.set_page(1);
    // the keyboard opens on the bare number and Done without editing is accepted
    let spec = f.text_target("scale").unwrap();
    assert_eq!(spec.value, "1", "no unit in the keyboard");
    assert!(f.commit_number("scale", &spec.value).is_some());
    assert_eq!(f.errors(), 0);
    // the display text with its unit is accepted as well
    assert_eq!(
        f.commit_number("scale", "1.5x").unwrap().value,
        Val::Num(1.5)
    );
    assert_eq!(
        f.commit_number("scale", "1.5 x").unwrap().value,
        Val::Num(1.5)
    );
    let spec = f.text_target("scale").unwrap();
    assert_eq!(spec.value, "1.5");
    // the round trip through the real keyboard
    let mut te = super::super::textentry::TextEntry::new();
    te.open(spec);
    assert_eq!(te.value(), "1.5");
    assert!(f.commit_number("scale", &te.value()).is_some());
    assert_eq!(f.errors(), 0);
}

#[test]
fn text_rows_validate_and_block_saving_while_in_error() {
    let mut f = sample();
    f.set_page(1);
    f.set_flag("debug", true);
    assert_eq!(f.commit_text("debug-path", "  "), None);
    assert_eq!(f.errors(), 1);
    let form = f.to_form();
    assert!(!form.can_save, "an error blocks Save");
    assert_eq!(form.errors, 1);
    assert_eq!(
        form.rows
            .iter()
            .find(|r| r.id == "debug-path")
            .unwrap()
            .error,
        "This cannot be empty"
    );
    assert_eq!(
        f.commit_text("debug-path", "/var/log/x").unwrap().value,
        Val::Text("/var/log/x".into())
    );
    assert_eq!(f.errors(), 0);
    assert!(f.to_form().can_save);
}

#[test]
fn save_refuses_while_a_row_has_an_error() {
    let mut f = sample();
    f.set_page(1);
    f.set_flag("debug", true);
    assert_eq!(f.commit_text("debug-path", "  "), None);
    assert!(f.dirty());
    assert!(
        f.save().is_empty(),
        "nothing is committed while a row is in error"
    );
    assert!(f.dirty(), "and the form stays dirty");
    f.commit_text("debug-path", "/var/log/x").unwrap();
    assert!(!f.save().is_empty());
}

#[test]
fn a_refused_save_says_why_once() {
    let mut f = sample();
    f.set_page(1);
    f.set_flag("debug", true);
    f.commit_text("debug-path", "  ");
    f.set_num("scale", 1.0);
    f.find("scale").unwrap().spec.error = "bad".into();
    assert!(f.save().is_empty());
    let m = f.take_refusal().unwrap();
    assert!(m.starts_with("Not saved") && m.contains('2'), "{m}");
    assert_eq!(f.take_refusal(), None, "once");
    f.revert();
    f.save();
    assert_eq!(f.take_refusal(), None, "a good save has no refusal");
}

#[test]
fn secrets_never_come_back_to_the_theme() {
    let mut f = sample();
    let c = f.commit_text("key", "sk-123456").unwrap();
    assert_eq!(
        c.value,
        Val::Text("sk-123456".into()),
        "the owner gets it once, to store"
    );
    let r = f
        .to_form()
        .rows
        .into_iter()
        .find(|r| r.id == "key")
        .unwrap();
    assert!(r.secret_set);
    assert_eq!(r.text, "");
    // nothing in the exposed form contains the secret
    let dump = format!("{:?}", f.to_form());
    assert!(!dump.contains("sk-123456"));
    assert_eq!(
        f.commit_text("key", "   "),
        None,
        "an empty secret is refused"
    );
    // the keyboard opens empty, masked
    let spec = f.text_target("key").unwrap();
    assert!(spec.secret && spec.value.is_empty());
}

#[test]
fn text_target_maps_row_kinds_to_keyboard_layouts() {
    use super::super::textentry::Layout;
    let mut f = sample();
    f.set_page(1);
    f.set_flag("debug", true);
    assert_eq!(f.text_target("debug-path").unwrap().layout, Layout::Path);
    assert_eq!(
        f.text_target("debug-path").unwrap().owner,
        "form:debug-path"
    );
    assert!(
        f.text_target("debug").is_none(),
        "toggles do not open the keyboard"
    );
    assert!(f.text_target("nope").is_none());
    f.set_page(0);
    assert_eq!(f.text_target("opts").unwrap().placeholder, "e.g. %command%");
}

#[test]
fn multichoice_toggles_and_summarises() {
    let mut f = FormState::new("f", "F", &[]);
    f.multichoice(
        0,
        "m",
        "M",
        &[
            ("a", "Alpha", false),
            ("b", "Beta", true),
            ("c", "Gamma", false),
        ],
    );
    assert_eq!(f.to_form().rows[0].text, "Beta");
    f.toggle_choice("m", 0);
    assert_eq!(f.to_form().rows[0].text, "Alpha, Beta");
    f.toggle_choice("m", 2);
    assert_eq!(f.to_form().rows[0].text, "3 selected");
    assert_eq!(f.toggle_choice("m", 9), None);
    assert!(f.dirty());
    f.revert();
    assert_eq!(f.to_form().rows[0].text, "Beta");
}

#[test]
fn choices_are_chosen_and_toggled_by_id_too() {
    let mut f = sample();
    assert_eq!(
        f.choose_id("sort", "time").map(|c| c.value),
        Some(Val::Text("time".into()))
    );
    assert_eq!(f.to_form().rows[1].text, "Play time");
    assert_eq!(
        f.choose_id("sort", "nope"),
        None,
        "an unknown id is refused"
    );
    assert_eq!(f.choose_id("nope", "time"), None, "so is an unknown row");
    assert_eq!(
        f.toggle_id("sort", "time"),
        None,
        "a single choice is not toggled"
    );
    f.multichoice(0, "m", "M", &[("a", "Alpha", false), ("b", "Beta", true)]);
    f.toggle_id("m", "a").unwrap();
    assert_eq!(f.to_form().rows.last().unwrap().text, "Alpha, Beta");
    assert_eq!(f.toggle_id("m", "zz"), None);
}

#[test]
fn save_returns_changed_rows_and_clears_dirty() {
    let mut f = sample();
    f.set_flag("show-hidden", true);
    f.commit_text("opts", "-x");
    let ch = f.save();
    assert_eq!(ch.len(), 2);
    assert!(!f.dirty());
    assert!(f.save().is_empty());
    assert_eq!(
        f.reset_row("show-hidden").unwrap().value,
        Val::Flag(true),
        "reset goes back to the saved value"
    );
}

#[test]
fn disabled_rows_refuse_edits() {
    let mut f = FormState::new("f", "F", &[]);
    f.toggle(0, "t", "T", false).disabled();
    assert_eq!(f.set_flag("t", true), None);
    assert!(!f.to_form().rows[0].enabled);
}

#[test]
fn wrong_kind_edits_are_refused() {
    let mut f = sample();
    assert_eq!(f.set_num("show-hidden", 1.0), None);
    assert_eq!(f.set_flag("sort", true), None);
    assert_eq!(f.choose("show-hidden", 0), None);
    assert_eq!(f.commit_text("show-hidden", "x"), None);
    assert_eq!(f.set_flag("missing", true), None);
}

#[test]
fn format_num_examples() {
    assert_eq!(format_num(12.0, 1.0, ""), "12");
    assert_eq!(format_num(1.5, 0.25, "x"), "1.5x");
    assert_eq!(format_num(0.25, 0.05, ""), "0.25");
    assert_eq!(format_num(2.0, 0.25, "x"), "2x");
}

/// 6.2: Rust owns the current page by id. A rebuilt form keeps the page when it is still
/// there (at another index), moves to the next page and names it when it is gone, and the
/// dirty rows of the pages that stay are carried; `changes` lists them and `mark_saved`
/// cleans only the rows it is given.
#[test]
fn forms_page_vanishes() {
    let build = |ids: &[&str]| {
        let labels: Vec<String> = ids
            .iter()
            .map(|i| {
                let mut c = i.chars();
                c.next().unwrap().to_uppercase().collect::<String>() + c.as_str()
            })
            .collect();
        let l: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut f = FormState::new("properties:k", "Game", &l).with_page_ids(ids);
        for (p, id) in ids.iter().enumerate() {
            f.toggle(p, &format!("{id}.flag"), "Flag", false);
        }
        f
    };
    let mut old = build(&["launch", "runner", "system", "organize"]);
    old.set_flag("organize.flag", true).unwrap();
    old.set_flag("runner.flag", true).unwrap();
    assert!(old.set_page_id("system"));
    // the same pages plus one before: the page stays by id at its new index
    let mut grown = build(&["launch", "runner", "advanced", "system", "organize"]);
    assert_eq!(grown.carry_from(&old), None, "the page is still there");
    assert_eq!(grown.page_id(), "system");
    assert_eq!(grown.page(), 3);
    assert_eq!(grown.dirty_count(), 2, "both edits carried");
    // the current page goes: the next page that stays, named for the toast
    let mut shrunk = build(&["launch", "organize"]);
    assert_eq!(shrunk.carry_from(&old).as_deref(), Some("Organize"));
    assert_eq!(shrunk.page_id(), "organize");
    let ch = shrunk.changes();
    assert_eq!(
        ch,
        vec![("organize.flag".to_string(), Some(Val::Flag(true)))]
    );
    assert_eq!(shrunk.to_form().page_icons, vec!["", "dirty"]);
    assert_eq!(shrunk.to_form().save_label, "Save (1 change)");
    // only the rows the writer wrote turn clean
    let mut two = build(&["launch", "runner", "organize"]);
    two.carry_from(&old);
    assert_eq!(two.to_form().save_label, "Save (2 changes)");
    two.mark_saved(&["runner.flag".to_string()]);
    assert_eq!(two.changes().len(), 1);
    assert_eq!(two.changes()[0].0, "organize.flag");
    // a page id the form does not have is ignored
    assert_eq!(two.page_id(), "organize", "System is gone: the next page");
    assert!(!two.set_page_id("nope"));
    assert_eq!(two.page_id(), "organize");
}

/// R1-3: X clears a row in the form only. An Organize row turns `unset` (no control
/// position), a Lutris row shows the inherited value dimmed; both are dirty, `changes`
/// reports `None` for them, the first step of an unset rating sets 1 (Right) or 0 (Left),
/// and a revert brings the value back.
#[test]
fn forms_clear_row_unset_and_inherited() {
    let mut f = FormState::new("properties:k", "G", &["Runner", "Organize"])
        .with_page_ids(&["runner", "organize"]);
    f.toggle(0, "runner.esync", "Esync", true)
        .inherit("runner", "On", false);
    f.number(1, "org.rating", "Rating", false, 7.0, 0.0, 10.0, 1.0, "")
        .organize(false);
    assert!(f.can_clear("org.rating"));
    assert!(f.clear_row("org.rating").is_some());
    assert!(
        !f.can_clear("org.rating"),
        "an unset row has nothing to clear"
    );
    assert!(f.clear_row("org.rating").is_none());
    f.set_page_id("organize");
    let row = f.to_form().rows[0].clone();
    assert!(row.unset && row.dirty, "{row:?}");
    assert!(f.clear_row("runner.esync").is_some());
    f.set_page_id("runner");
    let row = f.to_form().rows[0].clone();
    assert!(row.inherited && row.dirty && row.text == "On", "{row:?}");
    let mut ch = f.changes();
    ch.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        ch,
        vec![("org.rating".into(), None), ("runner.esync".into(), None)]
    );
    // the first step of an unset rating: Right sets 1, Left sets 0 (a real rating)
    let mut g = f.clone();
    g.step("org.rating", 1).unwrap();
    assert_eq!(g.get("org.rating"), Some(Val::Num(1.0)));
    let mut g = f.clone();
    g.step("org.rating", -1).unwrap();
    assert_eq!(g.get("org.rating"), Some(Val::Num(0.0)));
    g.set_page_id("organize");
    assert!(!g.to_form().rows[0].unset, "0 is a known value");
    // Discard brings both back
    f.revert();
    assert!(!f.dirty());
    assert!(f.changes().is_empty());
}
