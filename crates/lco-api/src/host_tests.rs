use super::*;
use crate::mirror::{Choice, Collection};

fn game(key: &str, name: &str) -> Game {
    Game::new(key, name)
}

/// E3-5b.2c.2b: `Forms.current` keeps its list models when only the scalars of the form change (a level re-put: the theme's
/// `changed rows` does not fire), and gets new ones when the rows change; the scalars update either way.
#[test]
fn a_form_re_put_keeps_its_rows_model_and_new_rows_make_a_new_one() {
    use crate::mirror::{Form, FormRow};
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let part = |s: &Value, f: &str| match s {
        Value::Struct(s) => s.get_field(f).cloned().unwrap(),
        _ => panic!("not a struct"),
    };
    let row = |id: &str| FormRow {
        id: id.into(),
        ..Default::default()
    };
    let mut f = Form {
        id: "a".into(),
        pages: vec!["One".into()],
        rows: vec![row("r1"), row("r2")],
        sub_row: 1,
        ..Default::default()
    };
    h.set_form(&f);
    let first = sink.get_property("Forms", "current").unwrap();
    // a level re-put: scalars change, rows equal
    f.level = "sub".into();
    f.direct = true;
    f.sub_row = 2;
    h.set_form(&f);
    let second = sink.get_property("Forms", "current").unwrap();
    assert!(
        part(&second, "rows") == part(&first, "rows"),
        "equal rows were handed over as a new model"
    );
    assert!(part(&second, "pages") == part(&first, "pages"));
    assert_eq!(text_of(&part(&second, "level")), "sub");
    assert_eq!(part(&second, "sub-row"), Value::Number(2.0));
    assert_eq!(part(&second, "direct"), Value::Bool(true));
    // new rows: a new model, the pages stay
    f.rows.push(row("r3"));
    h.set_form(&f);
    let third = sink.get_property("Forms", "current").unwrap();
    assert!(
        part(&third, "rows") != part(&second, "rows"),
        "changed rows kept the old model"
    );
    assert_eq!(model_len(&part(&third, "rows")), 3);
    assert_eq!(model_len(&part(&second, "rows")), 2);
    assert!(part(&third, "pages") == part(&second, "pages"));
    // the same form again sends nothing new
    h.set_form(&f);
    assert!(sink.get_property("Forms", "current").unwrap() == third);
}

/// E3-5b.2c.2b F1: `Library.selected` keeps ONE `shots` and ONE `screenshots` model, patched in place (a picture that
/// arrives is a changed or added row, not a new list), also for another game; lists with equal rows keep their model; the
/// struct is sent again when anything but the two picture lists changed.
#[test]
fn library_selected_keeps_its_picture_models_and_equal_lists() {
    use crate::mirror::{Field, MediaItem};
    use slint::Image;
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let part = |s: &Value, f: &str| match s {
        Value::Struct(s) => s.get_field(f).cloned().unwrap(),
        _ => panic!("not a struct"),
    };
    let pic = |w: u32| Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(w, 2));
    let shot = |role: &str, w: Option<u32>| MediaItem {
        role: role.into(),
        image: w.map(pic).unwrap_or_default(),
        has: w.is_some(),
        ..Default::default()
    };
    let mut d = GameDetail::default();
    d.game = game("g1", "One");
    d.fields = vec![Field {
        key: "k".into(),
        label: "L".into(),
        text: "t".into(),
        ..Default::default()
    }];
    d.shots = vec![shot("a", None), shot("b", Some(3))];
    d.screenshots = vec![pic(5), pic(6)];
    h.set_selected(&d, true);
    let first = sink.get_property("Library", "selected").unwrap();
    let (shots1, screens1) = (part(&first, "shots"), part(&first, "screenshots"));
    assert_eq!(model_len(&shots1), 2);
    assert_eq!(h.selected_key(), Some("g1"));
    // a late detail: a third shot, a new hero, the first shot arrived
    let mut d2 = d.clone();
    d2.shots = vec![shot("a", Some(4)), shot("b", Some(3)), shot("c", Some(7))];
    d2.screenshots.push(pic(8));
    d2.media.hero = pic(9);
    d2.media.has_hero = true;
    assert_eq!(h.patch_detail(&d2, 1), Patch::Applied(1));
    let second = sink.get_property("Library", "selected").unwrap();
    assert!(part(&second, "shots") == shots1, "shots is a new model");
    assert!(
        part(&second, "screenshots") == screens1,
        "screenshots is a new model"
    );
    assert_eq!(model_len(&shots1), 3, "the first model holds the third row");
    assert_eq!(model_len(&screens1), 3);
    assert!(
        part(&second, "fields") == part(&first, "fields"),
        "equal fields were handed over as a new model"
    );
    assert!(part(&second, "versions") == part(&first, "versions"));
    assert!(part(&part(&second, "media"), "extra") == part(&part(&first, "media"), "extra"));
    assert!(part(&part(&second, "game"), "badges") == part(&part(&first, "game"), "badges"));
    assert_eq!(part(&part(&second, "media"), "has-hero"), Value::Bool(true));
    assert!(part(&part(&second, "media"), "hero") != part(&part(&first, "media"), "hero"));
    // other fields: a new model for them only
    let mut d3 = d2.clone();
    d3.fields.push(Field {
        key: "k2".into(),
        ..Default::default()
    });
    assert_eq!(h.patch_detail(&d3, 2), Patch::Applied(1));
    let third = sink.get_property("Library", "selected").unwrap();
    assert!(part(&third, "fields") != part(&second, "fields"));
    assert!(part(&third, "shots") == shots1);
    // a put whose only change is a picture list sends no struct, the model carries it
    let sets_of_selected = || {
        sink.sets
            .borrow()
            .iter()
            .filter(|(k, _)| k.0 == "Library" && k.1 == "selected")
            .count()
    };
    let before = sets_of_selected();
    let mut d4 = d3.clone();
    d4.shots.pop();
    assert_eq!(h.patch_detail(&d4, 3), Patch::Applied(1));
    assert_eq!(model_len(&shots1), 2);
    assert!(sink.get_property("Library", "selected").unwrap() == third);
    assert_eq!(
        sets_of_selected(),
        before,
        "a picture-only put sent the struct again"
    );
    // another game: the same two models
    let mut e = GameDetail::default();
    e.game = game("g2", "Two");
    e.shots = vec![shot("z", Some(2))];
    h.set_selected(&e, true);
    let other = sink.get_property("Library", "selected").unwrap();
    assert!(part(&other, "shots") == shots1);
    assert!(part(&other, "screenshots") == screens1);
    assert_eq!(model_len(&shots1), 1);
    assert_eq!(model_len(&screens1), 0);
    assert_eq!(h.selected_key(), Some("g2"));
}

/// E3-5b.2c.2c carry-over: `patch_game` keeps the held detail (with the patched game row), so what follows is compared
/// with what the sink really has. (a) patch_game then patch_detail, (b) has-selected false then true, (c) hero-only change.
#[test]
fn library_selected_after_patch_game_has_selected_and_hero_only() {
    use crate::mirror::{Field, MediaItem};
    use slint::Image;
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let part = |s: &Value, f: &str| match s {
        Value::Struct(s) => s.get_field(f).cloned().unwrap(),
        _ => panic!("not a struct"),
    };
    let sets = || {
        sink.sets
            .borrow()
            .iter()
            .filter(|(k, _)| k.0 == "Library" && k.1 == "selected")
            .count()
    };
    let pic = |w: u32| Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(w, 2));
    let mut d = GameDetail::default();
    d.game = game("g1", "One");
    d.fields = vec![Field {
        key: "k".into(),
        label: "L".into(),
        text: "t".into(),
        ..Default::default()
    }];
    d.shots = vec![MediaItem {
        role: "a".into(),
        image: pic(3),
        has: true,
        ..Default::default()
    }];
    h.set_selected(&d, true);
    let first = sink.get_property("Library", "selected").unwrap();

    // a patch whose row equals the held row changes nothing the theme sees (same game values, same picture models)
    h.patch_game(&d.game, 1);
    let same = sink.get_property("Library", "selected").unwrap();
    assert_eq!(
        part(&part(&same, "game"), "name"),
        part(&part(&first, "game"), "name")
    );
    assert!(part(&same, "shots") == part(&first, "shots"));
    assert!(part(&same, "fields") == part(&first, "fields"));
    // and the equal detail put after it sends nothing
    let n = sets();
    assert_eq!(h.patch_detail(&d, 1), Patch::Applied(1));
    assert_eq!(sets(), n, "an equal detail was sent after an equal patch");

    // (a) patch_game, then patch_detail with the same fields: the struct goes out, `fields` keeps its model
    let mut g2 = d.game.clone();
    g2.name = "Renamed".into();
    h.patch_game(&g2, 2);
    let patched = sink.get_property("Library", "selected").unwrap();
    assert!(part(&part(&patched, "game"), "name") != part(&part(&first, "game"), "name"));
    let mut d2 = d.clone();
    d2.game = g2.clone();
    d2.description = "text".into();
    let n = sets();
    assert_eq!(h.patch_detail(&d2, 1), Patch::Applied(1));
    assert_eq!(sets(), n + 1, "the changed detail was not sent");
    let a = sink.get_property("Library", "selected").unwrap();
    assert!(
        part(&a, "fields") == part(&first, "fields"),
        "equal fields lost their model"
    );
    // the same detail again changes nothing: the held detail is the one the sink has
    let n = sets();
    assert_eq!(h.patch_detail(&d2, 2), Patch::Applied(1));
    assert_eq!(sets(), n);

    // (b) has-selected false then true on the same detail: the struct is sent, the picture models are the host's own
    let shots = part(&a, "shots");
    h.set_selected(&d2, false);
    h.set_selected(&d2, true);
    let b = sink.get_property("Library", "selected").unwrap();
    assert!(part(&b, "shots") == shots, "shots became another model");
    assert!(part(&b, "screenshots") == part(&a, "screenshots"));

    // (c) hero only, same shots: the struct goes out, the shots model stays
    let mut d3 = d2.clone();
    d3.media.hero = pic(9);
    d3.media.has_hero = true;
    let n = sets();
    assert_eq!(h.patch_detail(&d3, 3), Patch::Applied(1));
    assert_eq!(sets(), n + 1, "a hero-only change was not sent");
    let c = sink.get_property("Library", "selected").unwrap();
    assert!(part(&c, "shots") == shots);
}

fn model_len(v: &Value) -> usize {
    match v {
        Value::Model(m) => m.row_count(),
        _ => panic!("not a model"),
    }
}

fn row_name(v: &Value, i: usize) -> String {
    let Value::Model(m) = v else { panic!() };
    let Some(Value::Struct(s)) = m.row_data(i) else {
        panic!()
    };
    match s.get_field("name") {
        Some(Value::String(n)) => n.to_string(),
        _ => panic!(),
    }
}

fn field_text(v: &Value, i: usize, f: &str) -> String {
    let Value::Model(m) = v else {
        panic!("not a model")
    };
    let Some(Value::Struct(s)) = m.row_data(i) else {
        panic!("no row {i}")
    };
    match s.get_field(f) {
        Some(Value::String(n)) => n.to_string(),
        _ => panic!("no text field {f}"),
    }
}

/// Phase perf: a plain or keyed list pushed from the rows of its last push builds no values
/// and compares none (the tab strip and the collections of 200 categories cost about 1 ms a
/// push); a changed row still reaches the model the theme holds, also a change back.
#[test]
fn a_list_pushed_from_its_last_rows_is_skipped_and_a_change_still_lands() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let tabs: Vec<Collection> = (0..200)
        .map(|i| Collection {
            id: format!("cat:{i}"),
            name: format!("Cat {i}"),
            ..Default::default()
        })
        .collect();
    let sorts = vec![
        Choice::new("name", "Name"),
        Choice::new("playtime", "Playtime"),
    ];
    h.set_keyed_list("Library", "tabs", &tabs, |c| c.id.clone());
    h.set_list("Library", "sorts", &sorts);
    let (w0, s0) = (h.list_writes(), h.source_skips());
    h.set_keyed_list("Library", "tabs", &tabs, |c| c.id.clone());
    h.set_list("Library", "sorts", &sorts);
    assert_eq!(
        h.source_skips(),
        s0 + 2,
        "the same rows again were not skipped"
    );
    assert_eq!(h.list_writes(), w0);
    let (tv, sv) = (
        sink.get_property("Library", "tabs").unwrap(),
        sink.get_property("Library", "sorts").unwrap(),
    );
    // one changed row of each: written once, seen in the models the theme holds
    let mut t2 = tabs.clone();
    t2[7].name = "Renamed".into();
    h.set_keyed_list("Library", "tabs", &t2, |c| c.id.clone());
    let mut s2 = sorts.clone();
    s2[1].label = "Time played".into();
    h.set_list("Library", "sorts", &s2);
    assert_eq!(field_text(&tv, 7, "name"), "Renamed");
    assert_eq!(field_text(&sv, 1, "label"), "Time played");
    assert_eq!(h.list_writes(), w0 + 2);
    assert_eq!(h.source_skips(), s0 + 2);
    // and back: the last push was the changed rows, so the first rows are a change again
    h.set_keyed_list("Library", "tabs", &tabs, |c| c.id.clone());
    h.set_list("Library", "sorts", &sorts);
    assert_eq!(field_text(&tv, 7, "name"), "Cat 7");
    assert_eq!(field_text(&sv, 1, "label"), "Playtime");
    assert_eq!(h.list_writes(), w0 + 4);
    assert_eq!(h.source_skips(), s0 + 2);
}

/// E3-4c: a plain list whose model was edited in place (Live's `at` in `Channels.sub`) is still skipped for its last
/// rows; after `forget` the same rows are compared with the model and the edited row is written back.
#[test]
fn forget_makes_a_plain_list_compare_with_its_model() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let sorts = vec![
        Choice::new("name", "Name"),
        Choice::new("playtime", "Playtime"),
    ];
    h.set_list("Library", "sorts", &sorts);
    let sv = sink.get_property("Library", "sorts").unwrap();
    let Value::Model(m) = &sv else { panic!() };
    let mut edited = sorts[1].clone();
    edited.label = "Edited".into();
    m.set_row_data(1, edited.to_value());
    h.set_list("Library", "sorts", &sorts);
    assert_eq!(field_text(&sv, 1, "label"), "Edited", "skipped as before");
    let w0 = h.list_writes();
    h.forget("Library", "sorts");
    h.set_list("Library", "sorts", &sorts);
    assert_eq!(field_text(&sv, 1, "label"), "Playtime");
    assert_eq!(h.list_writes(), w0 + 1, "one row written, not the list");
}

#[test]
fn unchanged_scalars_are_not_pushed_twice() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    h.set("Lco", "locale", &"en".to_string());
    h.set("Lco", "locale", &"en".to_string());
    h.set("Lco", "locale", &"de".to_string());
    assert_eq!(sink.set_count(), 2);
}

#[test]
fn attach_replays_everything_to_a_new_instance_and_models_are_shared() {
    let a = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(a.clone());
    h.set("Nav", "route", &"library".to_string());
    h.set_games("Library", "games", &[game("g1", "A"), game("g2", "B")]);
    h.detach();
    // swap: a second instance gets the same state and the same model
    let b = Rc::new(RecordingSink::default());
    h.attach(b.clone());
    assert_eq!(
        b.get_property("Nav", "route"),
        Some(Value::String("library".into()))
    );
    let vb = b.get_property("Library", "games").unwrap();
    assert_eq!(model_len(&vb), 2);
    // later update is seen through the model both instances got
    let va = a.get_property("Library", "games").unwrap();
    h.set_games(
        "Library",
        "games",
        &[game("g1", "A"), game("g2", "B"), game("g3", "C")],
    );
    assert_eq!(model_len(&va), 3);
    assert_eq!(model_len(&vb), 3);
}

#[test]
fn an_unchanged_list_push_writes_no_rows_and_a_change_writes_only_that_row() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let games: Vec<Game> = (0..200).map(|i| game(&format!("g{i}"), "N")).collect();
    h.set_games("Library", "games", &games);
    let first = h.list_writes();
    assert_eq!(first, 0, "the first push creates the model, no row writes");
    h.set_games("Library", "games", &games);
    h.set_games("Library", "games", &games);
    assert_eq!(h.list_writes(), 0, "unchanged: no notification at all");
    let mut changed = games.clone();
    changed[7].name = "Renamed".into();
    h.set_games("Library", "games", &changed);
    assert_eq!(h.list_writes(), 1, "one row");
    let mut shorter = changed.clone();
    shorter.truncate(190);
    h.set_games("Library", "games", &shorter);
    assert_eq!(h.list_writes(), 11, "ten rows removed");
    // the content is right
    let v = sink.get_property("Library", "games").unwrap();
    assert_eq!(model_len(&v), 190);
    assert_eq!(row_name(&v, 7), "Renamed");
}

#[test]
fn set_list_updates_in_place_without_resetting_the_property() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    h.set_list("Search", "scopes", &[Choice::new("all", "All")]);
    let n = sink.set_count();
    h.set_list(
        "Search",
        "scopes",
        &[Choice::new("all", "All"), Choice::new("x", "X")],
    );
    assert_eq!(sink.set_count(), n, "same model, new contents");
    assert_eq!(model_len(&h.last_value("Search", "scopes").unwrap()), 2);
}

#[test]
fn patch_updates_only_the_rows_of_that_game_in_every_list() {
    let mut h = ApiHost::new();
    let games = [game("g1", "A"), game("g2", "B"), game("g3", "C")];
    h.set_games("Library", "games", &games);
    h.set_games("Library", "recent", &[game("g2", "B"), game("g9", "Z")]);
    let sec = Section {
        id: "s".into(),
        games: vec![game("g2", "B"), game("g3", "C")].into(),
        ..Default::default()
    };
    h.set_sections("Library", "shelves", &[sec]);
    let mut upd = game("g2", "B (updated)");
    upd.playtime_text = "3 h".into();
    assert_eq!(h.patch_game(&upd, 1), Patch::Applied(3));
    assert_eq!(
        row_name(&h.last_value("Library", "games").unwrap(), 1),
        "B (updated)"
    );
    assert_eq!(row_name(&h.last_value("Library", "games").unwrap(), 0), "A");
    assert_eq!(row_name(&h.last_value("Library", "games").unwrap(), 2), "C");
    assert_eq!(
        row_name(&h.last_value("Library", "recent").unwrap(), 0),
        "B (updated)"
    );
    assert_eq!(
        row_name(&h.last_value("Library", "recent").unwrap(), 1),
        "Z"
    );
    // the section row was rebuilt with the patched game and the untouched one
    let Value::Model(m) = h.last_value("Library", "shelves").unwrap() else {
        panic!()
    };
    let Some(Value::Struct(s)) = m.row_data(0) else {
        panic!()
    };
    let Some(Value::Model(gm)) = s.get_field("games").cloned() else {
        panic!()
    };
    assert_eq!(gm.row_count(), 2);
    let Some(Value::Struct(g0)) = gm.row_data(0) else {
        panic!()
    };
    assert_eq!(
        g0.get_field("name"),
        Some(&Value::String("B (updated)".into()))
    );
}

#[test]
fn stale_generation_is_dropped_and_newer_wins() {
    let mut h = ApiHost::new();
    h.set_games("Library", "games", &[game("g1", "A")]);
    let g1 = h.next_generation("g1", Data::Row);
    let g2 = h.next_generation("g1", Data::Row);
    assert!(g2 > g1);
    assert_eq!(h.patch_game(&game("g1", "new"), g2), Patch::Applied(1));
    assert_eq!(h.patch_game(&game("g1", "OLD"), g1), Patch::Stale);
    assert_eq!(
        row_name(&h.last_value("Library", "games").unwrap(), 0),
        "new"
    );
}

#[test]
fn two_fetches_of_one_kind_finishing_in_either_order_leave_the_later_start() {
    for first_done in [1, 2] {
        let mut h = ApiHost::new();
        h.set_games("Library", "games", &[game("g1", "A")]);
        let (a, b) = (
            h.next_generation("g1", Data::Row),
            h.next_generation("g1", Data::Row),
        );
        let order = if first_done == 1 {
            [(a, "from a"), (b, "from b")]
        } else {
            [(b, "from b"), (a, "from a")]
        };
        for (g, name) in order {
            let _ = h.patch_game(&game("g1", name), g);
        }
        assert_eq!(
            row_name(&h.last_value("Library", "games").unwrap(), 0),
            "from b",
            "the later start wins when a finishes {}",
            if first_done == 1 { "first" } else { "last" }
        );
    }
}

#[test]
fn a_row_and_a_detail_fetch_in_flight_land_in_either_order() {
    for row_first in [true, false] {
        let mut h = ApiHost::new();
        let d = GameDetail {
            game: game("A", "Alpha"),
            ..Default::default()
        };
        h.set_selected(&d, true);
        let g_row = h.next_generation("A", Data::Row);
        let g_det = h.next_generation("A", Data::Detail);
        let mut row = game("A", "Alpha");
        row.name = "row-update".into();
        let mut det = d.clone();
        det.description = "detail-update".into();
        let (r, dd) = if row_first {
            let r = h.patch_game(&row, g_row);
            (r, h.patch_detail(&det, g_det))
        } else {
            let dd = h.patch_detail(&det, g_det);
            (h.patch_game(&row, g_row), dd)
        };
        assert!(matches!(r, Patch::Applied(_)), "row, row_first={row_first}");
        assert_eq!(dd, Patch::Applied(1), "detail, row_first={row_first}");
    }
}

#[test]
fn an_update_for_a_game_that_is_not_shown_changes_nothing() {
    let mut h = ApiHost::new();
    h.set_games("Library", "games", &[game("g1", "A")]);
    assert_eq!(h.patch_game(&game("zzz", "Z"), 1), Patch::NotShown);
    assert_eq!(row_name(&h.last_value("Library", "games").unwrap(), 0), "A");
}

#[test]
fn late_detail_for_a_previous_selection_never_overwrites_the_new_one() {
    let mut h = ApiHost::new();
    let da = GameDetail {
        game: game("A", "Alpha"),
        ..Default::default()
    };
    let db = GameDetail {
        game: game("B", "Beta"),
        description: "beta text".into(),
        ..Default::default()
    };
    h.set_selected(&da, true);
    let ga = h.next_generation("A", Data::Detail);
    // user moves on to B before A's metadata arrives
    h.set_selected(&db, true);
    let late_a = GameDetail {
        game: game("A", "Alpha"),
        description: "ALPHA LATE".into(),
        ..Default::default()
    };
    assert_eq!(h.patch_detail(&late_a, ga), Patch::NotShown);
    let Some(Value::Struct(s)) = h.last_value("Library", "selected") else {
        panic!()
    };
    assert_eq!(
        s.get_field("description"),
        Some(&Value::String("beta text".into()))
    );
    // B's own late data is applied; an older generation of it is not
    let gb_old = h.next_generation("B", Data::Detail);
    let gb_new = h.next_generation("B", Data::Detail);
    let mut late_b = db.clone();
    late_b.description = "beta fresh".into();
    assert_eq!(h.patch_detail(&late_b, gb_new), Patch::Applied(1));
    let mut older = db.clone();
    older.description = "beta stale".into();
    assert_eq!(h.patch_detail(&older, gb_old), Patch::Stale);
    let Some(Value::Struct(s)) = h.last_value("Library", "selected") else {
        panic!()
    };
    assert_eq!(
        s.get_field("description"),
        Some(&Value::String("beta fresh".into()))
    );
}

#[test]
fn patch_also_updates_the_game_inside_the_selected_detail() {
    let mut h = ApiHost::new();
    h.set_selected(
        &GameDetail {
            game: game("A", "Alpha"),
            ..Default::default()
        },
        true,
    );
    let mut upd = game("A", "Alpha");
    upd.running = true;
    assert_eq!(h.patch_game(&upd, 1), Patch::Applied(1));
    let Some(Value::Struct(s)) = h.last_value("Library", "selected") else {
        panic!()
    };
    let Some(Value::Struct(g)) = s.get_field("game").cloned() else {
        panic!()
    };
    assert_eq!(g.get_field("running"), Some(&Value::Bool(true)));
}

#[test]
fn callbacks_queue_typed_events_and_notify() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    let n = Rc::new(RefCell::new(0));
    let n2 = n.clone();
    h.set_notify(Some(Rc::new(move || *n2.borrow_mut() += 1)));
    h.attach(sink.clone());
    sink.call(
        "Nav",
        "go",
        &[Value::String("game".into()), Value::String("g1".into())],
    );
    sink.call(
        "Session",
        "launch",
        &[Value::String("g1".into()), Value::String("".into())],
    );
    assert_eq!(*n.borrow(), 2);
    assert_eq!(
        h.drain_events(),
        vec![
            ApiEvent::NavGo {
                route: "game".into(),
                params: "g1".into()
            },
            ApiEvent::SessionLaunch {
                key: "g1".into(),
                action: "".into()
            }
        ]
    );
    assert!(h.drain_events().is_empty());
}

#[test]
fn events_of_an_old_instance_are_dropped_after_a_swap_or_detach() {
    let old = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(old.clone());
    old.call("Nav", "back", &[]);
    assert!(h.has_events());
    let new = Rc::new(RecordingSink::default());
    h.attach(new.clone());
    assert!(!h.has_events(), "the queue is cleared on attach");
    old.call("Nav", "back", &[]);
    assert!(h.drain_events().is_empty(), "the old instance is ignored");
    new.call("Nav", "back", &[]);
    assert_eq!(h.drain_events().len(), 1);
    h.detach();
    new.call("Nav", "back", &[]);
    assert!(h.drain_events().is_empty(), "nothing after detach");
}

#[test]
fn bad_callback_arguments_are_reported_not_queued() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    sink.call("Nav", "go", &[Value::Number(1.0)]);
    assert!(h.drain_events().is_empty());
    assert_eq!(h.take_errors().len(), 1);
}

#[test]
fn pure_callbacks_answer_from_shared_state() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    let nav = crate::nav::NavState::new();
    h.set_nav_memory(nav.memory_handle());
    let mut nav = nav;
    nav.remember("library", 7);
    h.set_translations([("Play".to_string(), "Spielen".to_string())].into());
    h.theme_shown("t");
    h.load_theme_store("t", [("tab".to_string(), "2".to_string())].into());
    h.set_games("Library", "games", &[game("a", "A"), game("b", "B")]);
    h.attach(sink.clone());
    let s = |t: &str| Value::String(t.into());
    assert_eq!(
        sink.call("Nav", "recall", &[s("library")]),
        Some(Value::Number(7.0))
    );
    assert_eq!(
        sink.call("Nav", "recall", &[s("nothing")]),
        Some(Value::Number(0.0))
    );
    assert_eq!(sink.call("Lco", "tr", &[s("Play")]), Some(s("Spielen")));
    assert_eq!(
        sink.call("Lco", "tr", &[s("Stop")]),
        Some(s("Stop")),
        "identity without a translation"
    );
    assert_eq!(sink.call("ThemeStore", "get", &[s("tab")]), Some(s("2")));
    assert_eq!(sink.call("ThemeStore", "get", &[s("none")]), Some(s("")));
    assert_eq!(
        sink.call("Library", "find-index", &[s("b")]),
        Some(Value::Number(1.0))
    );
    assert_eq!(
        sink.call("Library", "find-index", &[s("zz")]),
        Some(Value::Number(-1.0))
    );
    assert!(matches!(
        sink.call("Lco", "asset", &[s("logo")]),
        Some(Value::Image(_))
    ));
}

#[test]
fn theme_store_set_is_visible_to_get_at_once_and_queued_for_persistence() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let s = |t: &str| Value::String(t.into());
    sink.call("ThemeStore", "set", &[s("tab"), s("3")]);
    assert_eq!(sink.call("ThemeStore", "get", &[s("tab")]), Some(s("3")));
    assert_eq!(
        h.drain_events(),
        vec![ApiEvent::ThemeStoreSet {
            key: "tab".into(),
            value: "3".into()
        }]
    );
    let t = |v: &str| v.to_string();
    assert_eq!(h.take_store_sets(), [(t(""), t("tab"), t("3"))]);
    assert_eq!(h.take_store_sets(), [], "taken once");
}

/// Review p6a-rv-safety-3: a store belongs to the theme whose instance was wired, not to the theme the
/// app thinks of now.
#[test]
fn each_instance_has_the_theme_store_of_its_own_theme() {
    let s = |t: &str| Value::String(t.into());
    let t = |v: &str| v.to_string();
    let (a, b) = (
        Rc::new(RecordingSink::default()),
        Rc::new(RecordingSink::default()),
    );
    let mut h = ApiHost::new();
    h.theme_shown("a");
    h.attach(a.clone());
    a.call("ThemeStore", "set", &[s("tab"), s("1")]);
    // the next theme is announced: until its instance is there, the old one is still a's
    h.theme_shown("b");
    h.load_theme_store("b", [(t("tab"), t("9"))].into());
    a.call("ThemeStore", "set", &[s("late"), s("2")]);
    assert_eq!(a.call("ThemeStore", "get", &[s("tab")]), Some(s("1")));
    assert_eq!(a.call("ThemeStore", "get", &[s("late")]), Some(s("2")));
    h.attach(b.clone());
    assert_eq!(b.call("ThemeStore", "get", &[s("tab")]), Some(s("9")));
    assert_eq!(b.call("ThemeStore", "get", &[s("late")]), Some(s("")));
    b.call("ThemeStore", "set", &[s("tab"), s("8")]);
    // the sets a made before b was attached are not lost with its other events
    assert_eq!(
        h.take_store_sets(),
        [
            (t("a"), t("late"), t("2")),
            (t("a"), t("tab"), t("1")),
            (t("b"), t("tab"), t("8"))
        ]
    );
    // a is shown again (a revert): what it had is there at once
    h.theme_shown("a");
    let again = Rc::new(RecordingSink::default());
    h.attach(again.clone());
    assert_eq!(again.call("ThemeStore", "get", &[s("tab")]), Some(s("1")));
    assert_eq!(again.call("ThemeStore", "get", &[s("late")]), Some(s("2")));
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.to_string(),
        other => panic!("not a text: {other:?}"),
    }
}

/// E3-2a: the detail the typed layer pushes says its words with the helpers the live host uses.
#[test]
fn a_detail_gets_its_badges_and_words() {
    let mut h = ApiHost::new();
    let mut g = game("A", "Alpha");
    g.runner_label = "Wine".into();
    g.playtime_text = "3 h".into();
    g.last_played_text = "Yesterday".into();
    let mut tier = crate::mirror::Field::default();
    tier.key = "protondb_tier".into();
    tier.label = "ProtonDB".into();
    tier.text = "Gold".into();
    let d = GameDetail {
        game: g,
        fields: vec![tier],
        ..Default::default()
    };
    h.set_selected(&d, true);
    let Some(Value::Struct(s)) = h.last_value("Library", "selected") else {
        panic!("no selected game")
    };
    let Some(Value::Model(fs)) = s.get_field("fields") else {
        panic!("no fields")
    };
    let Some(Value::Struct(f0)) = fs.row_data(0) else {
        panic!()
    };
    assert_eq!(text_of(&f0.get_field("badge").unwrap()), "Gold");
    let src = text_of(&s.get_field("source-text").unwrap());
    assert_eq!(src, "Wine");
    let side = s.get_field("side-lines").unwrap();
    assert!(
        format!("{side:?}").contains("Wine"),
        "side lines carry the source: {side:?}"
    );
}

/// E3-5b.2b: a `fresh` list goes out as a NEW model when its rows change, so a copy the theme took keeps its rows (NXE
/// keeps the page's prompts while the guide is open); the same rows again send nothing.
#[test]
fn a_fresh_list_is_a_new_model_when_its_rows_change() {
    let sink = Rc::new(RecordingSink::default());
    let mut h = ApiHost::new();
    h.attach(sink.clone());
    let page = vec![Choice::new("a", "Play"), Choice::new("x", "Options")];
    h.set_list_fresh("Input", "hints", &page);
    let first = sink.get_property("Input", "hints").unwrap();
    let s0 = h.source_skips();
    h.set_list_fresh("Input", "hints", &page);
    assert_eq!(
        h.source_skips(),
        s0 + 1,
        "the same rows again were not skipped"
    );
    assert!(
        sink.get_property("Input", "hints").unwrap() == first,
        "the same rows made a new model"
    );
    let guide = vec![Choice::new("a", "Select"), Choice::new("b", "Back")];
    h.set_list_fresh("Input", "hints", &guide);
    let second = sink.get_property("Input", "hints").unwrap();
    assert!(
        second != first,
        "changed rows went into the model the theme holds"
    );
    assert_eq!(
        field_text(&first, 0, "label"),
        "Play",
        "the theme's copy changed"
    );
    assert_eq!(field_text(&second, 0, "label"), "Select");
    assert_eq!(h.list_counts("Input", "hints").unwrap().resets, 1);
    // a theme attached later gets the last model
    let later = Rc::new(RecordingSink::default());
    h.attach(later.clone());
    assert_eq!(
        field_text(&later.get_property("Input", "hints").unwrap(), 1, "label"),
        "Back"
    );
}

/// E3-5b.2b: every typed list the NXE theme copies (`root.x = G.m;`, `root.y = root.x;`) or watches (`changed x =>`) is
/// sent `fresh`. A list patched in place changes every copy with it and never fires `changed` (the guide's prompts showed
/// on the page behind it).
#[test]
fn every_list_the_nxe_theme_copies_or_watches_is_sent_fresh() {
    use regex::Regex;
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "slint") {
                out.push(p);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe");
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(
        files.len() > 20,
        "the NXE theme was not found at {}",
        root.display()
    );
    let alias =
        Regex::new(r"property\s*<\[[A-Za-z]+\]>\s*([a-z][a-z0-9-]*)\s*:\s*([A-Z][A-Za-z]*)\.([a-z][a-z0-9-]*)\s*;").unwrap();
    let copy = Regex::new(r"[^=!<>]=\s*([A-Z][A-Za-z]*)\.([a-z][a-z0-9-]*)\s*;").unwrap();
    // a component's own list property, and an alias of one (`property <[T]> new-items: root.items;`)
    let own = Regex::new(r"\bin(?:-out)?\s+property\s*<\[[A-Za-z]+\]>\s*([a-z][a-z0-9-]*)\s*[;:]")
        .unwrap();
    let own_alias = Regex::new(
        r"property\s*<\[[A-Za-z]+\]>\s*([a-z][a-z0-9-]*)\s*:\s*root\.([a-z][a-z0-9-]*)\s*;",
    )
    .unwrap();
    let bind =
        Regex::new(r"(?:^|[\s;{])([a-z][a-z0-9-]*)\s*:\s*([A-Z][A-Za-z]*)\.([a-z][a-z0-9-]*)\s*;")
            .unwrap();
    let watched = |s: &str, n: &str| {
        let n = regex::escape(n);
        Regex::new(&format!(r"changed\s+{n}\s*=>|[^=!<>]=\s*root\.{n}\s*;"))
            .unwrap()
            .is_match(s)
    };
    let texts: Vec<String> = files
        .iter()
        .map(|f| std::fs::read_to_string(f).unwrap())
        .collect();
    let mut kept = std::collections::BTreeSet::new();
    // the names of component properties that are copied or watched inside their component (tall, overlay and row copy
    // their `items`, prompts its `hints`): a typed list bound to one of them (`items: Actions.menu;`) is kept too. The
    // name alone is matched, so a list bound to a same-named property of another component counts as well.
    let mut copying = std::collections::BTreeSet::new();
    for s in &texts {
        for c in alias.captures_iter(s) {
            if watched(s, &c[1]) {
                kept.insert((c[2].to_string(), c[3].to_string()));
            }
        }
        for c in copy.captures_iter(s) {
            kept.insert((c[1].to_string(), c[2].to_string()));
        }
        for c in own.captures_iter(s) {
            let p = &c[1];
            if watched(s, p)
                || own_alias
                    .captures_iter(s)
                    .any(|a| &a[2] == p && watched(s, &a[1]))
            {
                copying.insert(p.to_string());
            }
        }
    }
    assert!(
        copying.contains("items") && copying.contains("hints"),
        "the scan no longer sees the copying components"
    );
    for s in &texts {
        for c in bind.captures_iter(s) {
            if copying.contains(&c[1]) {
                kept.insert((c[2].to_string(), c[3].to_string()));
            }
        }
    }
    for want in [
        ("Input", "hints"),
        ("Library", "recent"),
        ("Library", "favourites"),
        ("Picker", "items"),
    ] {
        assert!(
            kept.contains(&(want.0.to_string(), want.1.to_string())),
            "the scan no longer sees {}.{}",
            want.0,
            want.1
        );
    }
    // the members the API declares as lists (`in property <[T]> name;` in a global): the scan also catches copies of
    // plain values (`Clock.t`, `Dialog.spec`), which are new values on every set and need nothing
    let api = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/lco/api.slint"),
    )
    .unwrap();
    let global = Regex::new(r"(?m)^export global ([A-Za-z]+)\s*\{").unwrap();
    let list_prop = Regex::new(r"property\s*<\[[A-Za-z]+\]>\s*([a-z][a-z0-9-]*)\s*;").unwrap();
    let mut lists = std::collections::BTreeSet::new();
    for g in global.captures_iter(&api) {
        let start = g.get(0).unwrap().end();
        let end = api[start..].find("\n}").map_or(api.len(), |e| start + e);
        for m in list_prop.captures_iter(&api[start..end]) {
            lists.insert((g[1].to_string(), m[1].to_string()));
        }
    }
    assert!(
        lists.contains(&("Input".to_string(), "hints".to_string())),
        "the API's list members were not found in api.slint"
    );
    // copied or watched lists no typed family sends yet, each with the reason it is safe today. An entry must leave
    // this list when a family takes its member (it must then be `fresh`), and an entry the scan no longer sees fails.
    let not_typed: &[(&str, &str, &str)] = &[
        (
            "Browser",
            "tabs",
            "string path (a new model per put); the browser bar watches it",
        ),
        (
            "Frames",
            "meta",
            "only read by index (ChipRow); matched by the name `items` alone",
        ),
    ];
    let kind = |g: &str, m: &str| {
        crate::page_family::member_kind(g, m)
            .or_else(|| crate::shell_family::member_kind(g, m))
            .or_else(|| crate::menu_family::member_kind(g, m))
    };
    let mut wrong = Vec::new();
    for (g, m) in kept.iter().filter(|p| lists.contains(*p)) {
        let allowed = not_typed.iter().any(|(ag, am, _)| ag == g && am == m);
        match kind(g, m) {
            Some("fresh") => {}
            None if allowed => {}
            k => wrong.push(format!(
                "{g}.{m} ({})",
                k.unwrap_or("no family, not on the list")
            )),
        }
    }
    for (g, m, why) in not_typed {
        if kind(g, m).is_some() {
            wrong.push(format!(
                "{g}.{m} is typed now: take it off the list ({why})"
            ));
        }
        if !kept.contains(&(g.to_string(), m.to_string())) {
            wrong.push(format!(
                "{g}.{m} is no longer copied or watched: take it off the list"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "lists the theme copies or watches must be sent `fresh`: {wrong:?}"
    );
}
