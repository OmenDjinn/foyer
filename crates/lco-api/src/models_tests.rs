//! Phase 4 spec 9 and 7.1: keyed list pushes and the persistent section models, seen from a
//! theme instance (the delegates its repeaters build) and from the host's write counters.

use super::host::{ApiHost, ListCounts, Patch};
use super::mirror::{Game, Section};
use super::testing::advance;
use super::widget_fix_tests::{inline, num};
use slint::{Model, ModelRc};
use slint_interpreter::{ComponentInstance, Value};
use std::rc::Rc;

/// A theme that draws every group with its games and counts the delegates it builds.
const GROUPS: &str = r#"
export * from "@lco/api.slint";
import { Library } from "@lco/api.slint";
export component Theme inherits Window {
    in-out property <int> built: 0;
    in-out property <int> headers: 0;
    public function lco-focus() {}
    public function lco-clear-focus() {}
    VerticalLayout {
        for s in Library.groups : VerticalLayout {
            Rectangle { init => { root.headers += 1; } height: 2px; }
            for g in s.games : Rectangle { init => { root.built += 1; } height: 2px; }
        }
    }
}"#;

fn section(id: &str, keys: &[&str]) -> Section {
    Section {
        id: id.into(),
        title: id.into(),
        kind: "group".into(),
        count: keys.len() as i32,
        games: keys.iter().map(|k| Game::new(k, k)).collect(),
        ..Default::default()
    }
}

/// The games model of outer row `i` of `Library.groups`.
fn inner(h: &ApiHost, i: usize) -> ModelRc<Value> {
    let Some(Value::Model(m)) = h.last_value("Library", "groups") else {
        panic!("no groups list")
    };
    let Some(Value::Struct(s)) = m.row_data(i) else {
        panic!("no row {i}")
    };
    let Some(Value::Model(g)) = s.get_field("games").cloned() else {
        panic!("row {i} has no games model")
    };
    g
}

fn name_at(m: &ModelRc<Value>, i: usize) -> String {
    let Some(Value::Struct(s)) = m.row_data(i) else {
        panic!("no game {i}")
    };
    match s.get_field("name") {
        Some(Value::String(n)) => n.to_string(),
        v => panic!("{v:?}"),
    }
}

fn counts(h: &ApiHost) -> ListCounts {
    h.list_counts("Library", "groups").expect("groups pushed")
}

fn built(i: &ComponentInstance) -> (f64, f64) {
    advance(20);
    (num(i, "built"), num(i, "headers"))
}

#[test]
fn ui_group_model_stability() {
    let inst = Rc::new(inline(GROUPS));
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let a = ["a1", "a2", "a3", "a4", "a5", "a6"];
    let b = ["b1", "b2", "b3", "b4"];
    h.set_sections("Library", "groups", &[section("A", &a), section("B", &b)]);
    assert_eq!(
        built(&inst),
        (10.0, 2.0),
        "one delegate per game and per header"
    );
    let (ma, mb) = (inner(&h, 0), inner(&h, 1));
    let c0 = counts(&h);
    assert_eq!(c0, ListCounts::default(), "the first push writes no rows");

    // the same result again: nothing is written
    h.set_sections("Library", "groups", &[section("A", &a), section("B", &b)]);
    assert_eq!(counts(&h), c0);

    // a late row update of one game: one row inside B's model, the outer list is not written
    let mut b2 = Game::new("b2", "b2 renamed");
    b2.playtime_text = "3 h".into();
    let g = h.next_generation("b2", super::host::Data::Row);
    assert_eq!(h.patch_game(&b2, g), Patch::Applied(1));
    let c = counts(&h);
    assert_eq!((c.writes, c.inner_writes), (0, 1), "patch_game: {c:?}");
    assert!(inner(&h, 1) == mb, "B keeps its games model");
    assert_eq!(name_at(&mb, 1), "b2 renamed");
    assert_eq!(
        built(&inst),
        (10.0, 2.0),
        "a patched game builds no delegate"
    );

    // a game leaves A: its header (count) is written once, one row is removed inside A's model
    let a_less = ["a1", "a2", "a4", "a5", "a6"];
    let mut b_now = section("B", &b);
    b_now.games[1] = b2.clone();
    h.set_sections("Library", "groups", &[section("A", &a_less), b_now.clone()]);
    let c = counts(&h);
    assert_eq!((c.writes, c.inner_writes), (1, 2), "a removal: {c:?}");
    assert!(
        inner(&h, 0) == ma,
        "A keeps its games model when its count changes"
    );
    assert!(inner(&h, 1) == mb, "B was not touched");
    assert_eq!(ma.row_count(), 5);
    assert_eq!(built(&inst), (10.0, 2.0), "a removal builds no delegate");

    // a game joins A at the front: the header again, one insert, exactly one new delegate
    let a_more = ["a0", "a1", "a2", "a4", "a5", "a6"];
    h.set_sections("Library", "groups", &[section("A", &a_more), b_now.clone()]);
    let c = counts(&h);
    assert_eq!((c.writes, c.inner_writes), (2, 3), "an insert: {c:?}");
    assert!(inner(&h, 0) == ma);
    assert_eq!(name_at(&ma, 0), "a0");
    assert_eq!(
        built(&inst),
        (11.0, 2.0),
        "only the new game's delegate is built"
    );

    // a new group between them: one outer insert, the other two keep their models and rows
    h.set_sections(
        "Library",
        "groups",
        &[section("A", &a_more), section("AB", &["c1", "c2"]), b_now],
    );
    let c = counts(&h);
    assert_eq!((c.writes, c.inner_writes), (3, 3), "a new group: {c:?}");
    assert!(inner(&h, 0) == ma && inner(&h, 2) == mb);
    assert_eq!(
        built(&inst),
        (13.0, 3.0),
        "the new group's header and two games"
    );
    assert_eq!(c.resets, 0, "no model was reset");
    assert_eq!(h.list_resets(), 0);
}

/// `bench_group_push`'s case: the same games in the same order with one name changed is one
/// row write inside that group's model, and the host's copy follows (the same push again
/// writes nothing).
#[test]
fn a_renamed_game_in_a_push_is_one_row_of_its_group() {
    let inst = Rc::new(inline(GROUPS));
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let a = ["a1", "a2", "a3"];
    let b = ["b1", "b2"];
    h.set_sections("Library", "groups", &[section("A", &a), section("B", &b)]);
    assert_eq!(built(&inst), (5.0, 2.0));
    let (ma, mb) = (inner(&h, 0), inner(&h, 1));
    let mut a_now = section("A", &a);
    a_now.games[2].name = "a3 renamed".into();
    h.set_sections("Library", "groups", &[a_now.clone(), section("B", &b)]);
    let c = counts(&h);
    assert_eq!((c.writes, c.inner_writes, c.resets), (0, 1, 0), "{c:?}");
    assert!(inner(&h, 0) == ma && inner(&h, 1) == mb, "the models stay");
    assert_eq!(name_at(&ma, 2), "a3 renamed");
    assert_eq!(name_at(&ma, 1), "a2");
    assert_eq!(
        built(&inst),
        (5.0, 2.0),
        "a renamed game builds no delegate"
    );
    h.set_sections("Library", "groups", &[a_now, section("B", &b)]);
    assert_eq!(counts(&h), c, "the same push again writes nothing");
    h.set_sections("Library", "groups", &[section("A", &a), section("B", &b)]);
    assert_eq!(
        counts(&h).inner_writes,
        2,
        "the old name back is one row again"
    );
    assert_eq!(name_at(&ma, 2), "a3");
}

#[test]
fn a_sort_inside_a_group_is_one_reset_of_that_groups_model_only() {
    let mut h = ApiHost::new();
    let a = ["a1", "a2", "a3", "a4"];
    let b = ["b1", "b2", "b3"];
    h.set_sections("Library", "groups", &[section("A", &a), section("B", &b)]);
    let (ma, mb) = (inner(&h, 0), inner(&h, 1));
    let mut sorted = a;
    sorted.reverse();
    h.set_sections(
        "Library",
        "groups",
        &[section("A", &sorted), section("B", &b)],
    );
    let c = counts(&h);
    assert_eq!(c.resets, 1, "{c:?}");
    assert_eq!(c.writes, 0, "the headers did not change");
    assert!(inner(&h, 0) == ma && inner(&h, 1) == mb, "the models stay");
    assert_eq!(name_at(&ma, 0), "a4");
}

#[test]
fn games_lists_follow_the_key_an_insert_at_the_front_is_one_write() {
    let mut h = ApiHost::new();
    let games: Vec<Game> = (1..=50).map(|i| Game::new(&format!("g{i}"), "N")).collect();
    h.set_games("Library", "games", &games);
    let mut more = vec![Game::new("g0", "New")];
    more.extend(games.iter().cloned());
    h.set_games("Library", "games", &more);
    assert_eq!(
        h.list_writes(),
        1,
        "one insert, not 50 rewritten rows and a push"
    );
    // hiding the game in the middle is one removal
    more.remove(25);
    h.set_games("Library", "games", &more);
    assert_eq!(h.list_writes(), 2);
    assert_eq!(h.list_resets(), 0);
}
