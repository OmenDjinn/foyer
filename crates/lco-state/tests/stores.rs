//! The organizing stores of phase 4 (spec 4.1, 4.2, 6.9 to 6.12, 10.1, 10.8): tags, statuses, custom
//! fields and values, presets, smart playlists, badges, the name rules (D19) and the users of an item.

use lco_base::CustomKind;
use lco_state::db::{self, MIGRATIONS};
use lco_state::identity::{self, SourceRow};
use lco_state::names::{NameError, NameKind, RuleTarget};
use lco_state::organize::{OptionsError, check_field_options, is_partial_date, removed_options};
use lco_state::store::CustomValue;
use lco_state::{Error, OpenOutcome, StateDb};
use rusqlite::Connection;

/// Identities for `ids` (Lutris ids as text); their keys in the same order.
fn keys(db: &StateDb, ids: &[&str]) -> Vec<String> {
    let rows: Vec<SourceRow> = ids
        .iter()
        .map(|id| SourceRow {
            source_id: (*id).into(),
            fingerprint: format!("slug:g{id}"),
            slug: format!("g{id}"),
            name: format!("Game {id}"),
            detail: format!("g{id}-17000000{id}"),
            uninstalled: false,
        })
        .collect();
    let plan = identity::scan(db, "lutris", &rows, true, 1).unwrap();
    ids.iter().map(|id| plan.keys[*id].clone()).collect()
}

fn name_error(r: lco_state::Result<impl std::fmt::Debug>) -> (NameKind, NameError) {
    match r {
        Err(Error::Name { kind, error }) => (kind, error),
        other => panic!("expected a name refusal, got {other:?}"),
    }
}

const NFD_CAFE: &str = "Cafe\u{301}";

#[test]
fn state_tags_crud() {
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2"]);
    // create: normalised (trim, one space, NFC), a fold twin is the same tag, `cafe` another
    let coop = db.create_tag("  Co-op \t Games ", "accent").unwrap();
    assert_eq!(db.tags().unwrap()[0].name, "Co-op Games");
    assert_eq!(db.create_tag("CO-OP games", "").unwrap(), coop);
    let rpg = db.create_tag("RPG", "").unwrap();
    assert!(rpg > coop);
    assert_eq!(db.tags().unwrap().len(), 2);
    // empty and too long are refused with the texts of 6.3
    let (kind, e) = name_error(db.create_tag("   ", ""));
    assert_eq!((kind, e), (NameKind::Tag, NameError::Empty));
    assert_eq!(e.text(kind), "Type a name");
    let (_, e) = name_error(db.create_tag(&"x".repeat(61), ""));
    assert_eq!(e, NameError::TooLong);
    assert!(
        db.create_tag(&"é".repeat(60), "").is_ok(),
        "60 characters, 120 bytes"
    );
    // a tag may start with a dot (only tabs may not, DA-15)
    assert!(db.create_tag(".net", "").is_ok());
    // tag games, counts
    db.tag_game(&k[0], coop).unwrap();
    db.tag_game(&k[0], coop).unwrap();
    db.tag_game(&k[1], coop).unwrap();
    db.tag_game(&k[1], rpg).unwrap();
    assert_eq!(db.tag_counts().unwrap()[&coop], 2);
    assert_eq!(db.game_tags(&k[1]).unwrap().len(), 2);
    db.untag_game(&k[1], rpg).unwrap();
    assert!(!db.tag_counts().unwrap().contains_key(&rpg));
    // rename: its own new spelling is fine, another tag's fold is refused, the id stays
    assert_eq!(db.rename_tag(coop, "co-op  games").unwrap(), "co-op games");
    let (kind, e) = name_error(db.rename_tag(rpg, "CO-OP GAMES"));
    assert_eq!(e.text(kind), "A tag with that name exists");
    assert_eq!(db.rename_tag(rpg, "Role-playing").unwrap(), "Role-playing");
    assert_eq!(db.games_with_tag(coop).unwrap().len(), 2);
    assert!(db.rename_tag(9999, "Nope").is_err());
    // the live check says the same as the write
    assert_eq!(
        name_error(db.check_tag_name("role-PLAYING", None)).1,
        NameError::Duplicate
    );
    assert_eq!(
        db.check_tag_name("role-PLAYING", Some(rpg)).unwrap(),
        "role-PLAYING"
    );
    // delete
    let undo = db.delete_tag(coop).unwrap();
    assert_eq!(undo.games.len(), 2);
    assert!(db.tags().unwrap().iter().all(|t| t.id != coop));
    assert!(db.game_tags(&k[0]).unwrap().is_empty());
    assert!(
        db.delete_tag(coop).is_err(),
        "deleting a missing tag is an error"
    );
}

#[test]
fn state_tags_cascade() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    let k = keys(&db, &["1", "2", "3"]);
    let a = db.create_tag("A", "").unwrap();
    let b = db.create_tag("B", "").unwrap();
    for g in &k {
        db.tag_game(g, a).unwrap();
    }
    db.tag_game(&k[0], b).unwrap();
    // a deleted tag takes its links with it (ON DELETE CASCADE)
    db.delete_tag(a).unwrap();
    let links: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM game_tag WHERE tag_id=?1", [a], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(links, 0);
    // a game's identity that goes takes its links (0005's game_tag references game_identity with
    // ON DELETE CASCADE); the tag stays
    db.conn
        .execute("DELETE FROM game_identity WHERE game_key=?1", [&k[0]])
        .unwrap();
    assert!(db.games_with_tag(b).unwrap().is_empty());
    assert!(db.tags().unwrap().iter().any(|t| t.id == b));
    assert!(db::foreign_key_problems(&db.conn).unwrap().is_empty());
}

#[test]
fn state_status_crud() {
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2", "3"]);
    // create: the key is the label's slug, the status goes last, not completed
    let s = db.create_status("  Waiting  for   DLC ").unwrap();
    assert_eq!(
        (s.key.as_str(), s.label.as_str()),
        ("waiting-for-dlc", "Waiting for DLC")
    );
    assert!(!s.is_completed && !s.builtin);
    assert_eq!(db.statuses().unwrap().last().unwrap().id, s.id);
    // a twin label is refused; a label whose slug is taken gets its own key
    let (kind, e) = name_error(db.create_status("WAITING FOR DLC"));
    assert_eq!(e.text(kind), "A status with that name exists");
    let s2 = db.create_status("Waiting for DLC!").unwrap();
    assert_eq!(s2.key, "waiting-for-dlc-2");
    // rename changes the label, never the key rules hold
    db.rename_status(s.id, "Waiting on DLC").unwrap();
    let now = db.statuses().unwrap();
    let got = now.iter().find(|x| x.id == s.id).unwrap();
    assert_eq!(
        (got.key.as_str(), got.label.as_str()),
        ("waiting-for-dlc", "Waiting on DLC")
    );
    assert!(
        db.rename_status(s.id, "Playing").is_err(),
        "a built-in's label"
    );
    // a built-in can be renamed, not deleted
    let beaten = now.iter().find(|x| x.key == "beaten").unwrap().clone();
    db.rename_status(beaten.id, "Finished").unwrap();
    assert!(db.delete_status(beaten.id).is_err());
    // "Counts as finished"
    db.set_status_completed(s.id, true).unwrap();
    assert!(
        db.statuses()
            .unwrap()
            .iter()
            .find(|x| x.id == s.id)
            .unwrap()
            .is_completed
    );
    // delete a used status: its games get no status, the counts say so; Undo restores both
    db.set_status(&k[0], Some("waiting-for-dlc")).unwrap();
    db.set_status(&k[1], Some("waiting-for-dlc")).unwrap();
    db.set_status(&k[2], Some("playing")).unwrap();
    assert_eq!(db.status_counts().unwrap()[&s.id], 2);
    let undo = db.delete_status(s.id).unwrap();
    assert_eq!(undo.games, {
        let mut v = vec![k[0].clone(), k[1].clone()];
        v.sort();
        v
    });
    assert_eq!(db.status_of(&k[0]).unwrap(), None);
    assert_eq!(db.status_of(&k[2]).unwrap().as_deref(), Some("playing"));
    assert!(db.statuses().unwrap().iter().all(|x| x.id != s.id));
    // meanwhile the user gives game 2 another status: the Undo leaves it
    db.set_status(&k[1], Some("playing")).unwrap();
    db.undo_delete_status(&undo).unwrap();
    let back = db.statuses().unwrap();
    let back = back.iter().find(|x| x.id == s.id).unwrap();
    assert_eq!(back, &undo.status);
    assert_eq!(
        db.status_of(&k[0]).unwrap().as_deref(),
        Some("waiting-for-dlc")
    );
    assert_eq!(db.status_of(&k[1]).unwrap().as_deref(), Some("playing"));
    // a second Undo of the same delete is refused (the status exists)
    assert!(db.undo_delete_status(&undo).is_err());
    // an unused status deletes the same way
    let u2 = db.delete_status(s2.id).unwrap();
    assert!(u2.games.is_empty());
    assert!(db::foreign_key_problems(&db.conn).unwrap().is_empty());
}

#[test]
fn state_status_order_default_none() {
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1"]);
    // no status is set by default (D23): not by the scan, not by another write of the game
    assert_eq!(db.status_of(&k[0]).unwrap(), None);
    db.set_rating(&k[0], Some(7.0)).unwrap();
    db.set_notes(&k[0], "n").unwrap();
    assert_eq!(db.status_of(&k[0]).unwrap(), None);
    // the seven of 0002 in their order
    let order = |db: &StateDb| -> Vec<String> {
        db.statuses().unwrap().into_iter().map(|s| s.key).collect()
    };
    assert_eq!(
        order(&db),
        [
            "not-played",
            "playing",
            "beaten",
            "completed",
            "abandoned",
            "on-hold",
            "plan-to-play"
        ]
    );
    // a new one goes last; move up and down; the ends say false
    let mine = db.create_status("Mine").unwrap();
    assert_eq!(order(&db).last().unwrap(), "mine");
    assert!(db.move_status(mine.id, -1).unwrap());
    assert_eq!(order(&db)[6], "mine");
    let first = db.statuses().unwrap()[0].id;
    assert!(!db.move_status(first, -1).unwrap());
    assert!(db.move_status(first, 1).unwrap());
    assert_eq!(&order(&db)[..2], ["playing", "not-played"]);
    let last = db.statuses().unwrap().last().unwrap().id;
    assert!(!db.move_status(last, 1).unwrap());
    // the order survives a reopen of the list (stored, not computed)
    let sorts: Vec<i64> = db.statuses().unwrap().iter().map(|s| s.sort).collect();
    assert!(sorts.windows(2).all(|w| w[0] < w[1]), "{sorts:?}");
}

#[test]
fn state_names_fold() {
    let db = StateDb::open_memory().unwrap();
    // tags: Café, CAFÉ and an NFD Café are one tag (no twin is made); cafe is another
    let t = db.create_tag("Café", "").unwrap();
    assert_eq!(db.create_tag("CAFÉ", "").unwrap(), t);
    assert_eq!(db.create_tag(NFD_CAFE, "").unwrap(), t);
    let plain = db.create_tag("cafe", "").unwrap();
    assert_ne!(plain, t);
    assert_eq!(db.tags().unwrap().len(), 2);
    assert_eq!(
        name_error(db.rename_tag(plain, NFD_CAFE)).1,
        NameError::Duplicate
    );
    // an NFD name is stored NFC
    let nfd_only = db.create_tag("Ame\u{301}lie", "").unwrap();
    let stored = db
        .tags()
        .unwrap()
        .into_iter()
        .find(|x| x.id == nfd_only)
        .unwrap();
    assert_eq!(stored.name, "Amélie");
    // statuses: refused as twins, cafe accepted
    db.create_status("Café").unwrap();
    for twin in ["CAFÉ", NFD_CAFE, " café "] {
        assert_eq!(
            name_error(db.create_status(twin)).1,
            NameError::Duplicate,
            "{twin:?}"
        );
    }
    db.create_status("cafe").unwrap();
    // custom field options: twins refused, cafe accepted
    for twin in [["Café", "CAFÉ"], ["Café", NFD_CAFE]] {
        let lines: Vec<String> = twin.iter().map(|s| s.to_string()).collect();
        assert!(matches!(
            check_field_options(&lines),
            Err(OptionsError::Twins(_))
        ));
        assert!(matches!(
            db.create_custom_field("Mood", CustomKind::Enum, &lines),
            Err(Error::Options(OptionsError::Twins(_)))
        ));
    }
    let f = db
        .create_custom_field("Mood", CustomKind::Enum, &["Café".into(), "cafe".into()])
        .unwrap();
    assert_eq!(f.options, ["Café", "cafe"]);
    assert!(matches!(
        db.set_custom_field_options(f.id, &["Café".into(), "cafe".into(), "CAFÉ".into()]),
        Err(Error::Options(OptionsError::Twins(o))) if o == "CAFÉ"
    ));
    // field labels too
    assert_eq!(
        name_error(db.create_custom_field("MOOD", CustomKind::Text, &[])).1,
        NameError::Duplicate
    );
    // the migration merges the twins an older file holds (lowest id kept)
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = Connection::open(&path).unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        for m in &MIGRATIONS[..4] {
            c.execute_batch(m.2).unwrap();
        }
        c.execute(
            "INSERT INTO tag (id, name) VALUES (3, 'Café'), (9, 'CAFÉ'), (12, ?1), (5, 'cafe')",
            [NFD_CAFE],
        )
        .unwrap();
    }
    let old = StateDb::open(&path).unwrap();
    assert_eq!(
        old.outcome,
        OpenOutcome::Migrated {
            from: 4,
            to: db::LATEST
        }
    );
    let ids: Vec<i64> = old.tags().unwrap().iter().map(|t| t.id).collect();
    assert_eq!(ids, [5, 3], "cafe and the kept Café (name order)");
    assert_eq!(old.create_tag("CAFÉ", "").unwrap(), 3);
}

#[test]
fn state_tag_id_never_reused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let db = StateDb::open(&path).unwrap();
    let a = db.create_tag("A", "").unwrap();
    let b = db.create_tag("B", "").unwrap();
    let rule = format!(r#"{{"v":1,"all":[{{"field":"state.tag","op":"has","value":{b}}}]}}"#);
    let p = db.save_preset("Has B", &rule, None, "{}").unwrap();
    // delete the highest, create: the new id is higher (AUTOINCREMENT, D78)
    db.delete_tag(b).unwrap();
    let c = db.create_tag("C", "").unwrap();
    assert!(c > b, "{c} after {b}");
    // the preset still names the deleted id, byte for byte: the rule's node is `missing` (5.6), never
    // a match on the new tag
    let stored = db
        .presets()
        .unwrap()
        .into_iter()
        .find(|x| x.id == p)
        .unwrap();
    assert_eq!(stored.rules, rule);
    assert!(db.tags().unwrap().iter().all(|t| t.id != b));
    assert_eq!(db.rule_users(&RuleTarget::Tag(b)).unwrap().presets, 1);
    assert_eq!(db.rule_users(&RuleTarget::Tag(c)).unwrap().total(), 0);
    // and after a reopen too
    drop(db);
    let db = StateDb::open(&path).unwrap();
    db.delete_tag(c).unwrap();
    let d = db.create_tag("D", "").unwrap();
    assert!(d > c && d > a);
}

#[test]
fn state_tag_undo_restores_id() {
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2", "3"]);
    let t = db.create_tag("Co-op", "green").unwrap();
    let other = db.create_tag("Other", "").unwrap();
    db.tag_game(&k[0], t).unwrap();
    db.tag_game(&k[1], t).unwrap();
    db.tag_game(&k[2], other).unwrap();
    let undo = db.delete_tag(t).unwrap();
    // a game whose identity went meanwhile is skipped by the Undo
    db.conn
        .execute("DELETE FROM game_identity WHERE game_key=?1", [&k[1]])
        .unwrap();
    db.undo_delete_tag(&undo).unwrap();
    let back = db.tags().unwrap().into_iter().find(|x| x.id == t).unwrap();
    assert_eq!(
        (back.name.as_str(), back.color_token.as_str()),
        ("Co-op", "green")
    );
    assert_eq!(db.games_with_tag(t).unwrap(), [k[0].clone()]);
    assert_eq!(db.games_with_tag(other).unwrap(), [k[2].clone()]);
    // a new tag still gets a new, higher id
    assert!(db.create_tag("New", "").unwrap() > other);
    // an Undo whose name was taken meanwhile is refused and changes nothing
    let undo = db.delete_tag(t).unwrap();
    let taker = db.create_tag("CO-OP", "").unwrap();
    assert_eq!(
        name_error(db.undo_delete_tag(&undo)).1,
        NameError::Duplicate
    );
    assert!(db.tags().unwrap().iter().all(|x| x.id != t));
    assert!(db.games_with_tag(taker).unwrap().is_empty());
    assert!(db::foreign_key_problems(&db.conn).unwrap().is_empty());
}

#[test]
fn custom_fields_define_rename_move_options_delete() {
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2", "3"]);
    let mood = db
        .create_custom_field(
            " Play  mood ",
            CustomKind::MultiEnum,
            &["calm".into(), "".into(), " tense ".into(), "silly".into()],
        )
        .unwrap();
    assert_eq!(
        (mood.key.as_str(), mood.label.as_str()),
        ("play-mood", "Play mood")
    );
    assert_eq!(
        mood.options,
        ["calm", "tense", "silly"],
        "the typed order, blank lines skipped"
    );
    let diff = db
        .create_custom_field(
            "Difficulty",
            CustomKind::Enum,
            &["easy".into(), "hard".into()],
        )
        .unwrap();
    let score = db
        .create_custom_field("Score", CustomKind::Number, &[])
        .unwrap();
    // the registry input, in the user's order
    let defs = db.custom_field_defs().unwrap();
    assert_eq!(
        defs.iter().map(|d| d.id).collect::<Vec<_>>(),
        [mood.id, diff.id, score.id]
    );
    assert_eq!(defs[1].kind, CustomKind::Enum);
    assert!(!defs[0].show_in_filters);
    // a label whose slug is a key in use is refused; the options are checked
    assert_eq!(
        name_error(db.create_custom_field("play mood", CustomKind::Text, &[])).1,
        NameError::Duplicate
    );
    assert!(matches!(
        db.create_custom_field("E", CustomKind::Enum, &["  ".into()]),
        Err(Error::Options(OptionsError::None))
    ));
    let many: Vec<String> = (0..51).map(|i| format!("o{i}")).collect();
    assert_eq!(check_field_options(&many), Err(OptionsError::TooMany));
    assert_eq!(OptionsError::TooMany.text(), "50 options at most");
    assert_eq!(OptionsError::None.text(), "Add at least one option");
    // rename: label only
    db.rename_custom_field(score.id, "Points").unwrap();
    let d = db.custom_field_defs().unwrap();
    let s = d.iter().find(|x| x.id == score.id).unwrap();
    assert_eq!((s.key.as_str(), s.label.as_str()), ("score", "Points"));
    // flag and move
    db.set_custom_field_in_filters(mood.id, true).unwrap();
    assert!(db.custom_field_defs().unwrap()[0].show_in_filters);
    assert!(db.move_custom_field(score.id, -2).unwrap());
    assert_eq!(db.custom_field_defs().unwrap()[0].id, score.id);
    assert!(!db.move_custom_field(score.id, -1).unwrap());
    // options in use: the count, then a removal clears those values with one Undo for both
    db.set_custom(
        &k[0],
        "play-mood",
        Some(CustomValue::Multi(vec!["tense".into(), "calm".into()])),
    )
    .unwrap();
    db.set_custom(
        &k[1],
        "play-mood",
        Some(CustomValue::Multi(vec!["tense".into()])),
    )
    .unwrap();
    db.set_custom(&k[2], "difficulty", Some(CustomValue::Text("hard".into())))
        .unwrap();
    assert_eq!(db.custom_option_users(mood.id, "tense").unwrap(), 2);
    assert_eq!(db.custom_value_counts().unwrap()[&mood.id], 2);
    let undo = db
        .set_custom_field_options(mood.id, &["calm".into(), "silly".into(), "new".into()])
        .unwrap();
    assert_eq!(
        db.custom_of(&k[0], "play-mood").unwrap(),
        Some(CustomValue::Multi(vec!["calm".into()]))
    );
    assert_eq!(
        db.custom_of(&k[1], "play-mood").unwrap(),
        None,
        "no value left: unknown"
    );
    db.undo_custom_field_options(&undo).unwrap();
    assert_eq!(
        db.custom_field_defs()
            .unwrap()
            .iter()
            .find(|x| x.id == mood.id)
            .unwrap()
            .options,
        ["calm", "tense", "silly"]
    );
    assert_eq!(
        db.custom_of(&k[0], "play-mood").unwrap(),
        Some(CustomValue::Multi(vec!["calm".into(), "tense".into()]))
    );
    assert_eq!(
        db.custom_of(&k[1], "play-mood").unwrap(),
        Some(CustomValue::Multi(vec!["tense".into()]))
    );
    // an enum value of a removed option
    let u = db
        .set_custom_field_options(diff.id, &["easy".into()])
        .unwrap();
    assert_eq!(db.custom_of(&k[2], "difficulty").unwrap(), None);
    db.undo_custom_field_options(&u).unwrap();
    assert_eq!(
        db.custom_of(&k[2], "difficulty").unwrap(),
        Some(CustomValue::Text("hard".into()))
    );
    assert!(
        db.set_custom_field_options(score.id, &["x".into()])
            .is_err(),
        "a number has no options"
    );
    // delete and Undo: the definition, its id, key, place and values
    let rule = r#"{"all":[{"field":"custom.difficulty","op":"eq","value":"hard"}]}"#;
    db.save_preset("Hard", rule, None, "{}").unwrap();
    assert_eq!(
        db.rule_users(&RuleTarget::CustomField("difficulty".into()))
            .unwrap()
            .presets,
        1
    );
    let du = db.delete_custom_field(diff.id).unwrap();
    assert_eq!(db.custom_of(&k[2], "difficulty").unwrap(), None);
    let n: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM custom_field_val WHERE field_id=?1",
            [diff.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0, "ON DELETE CASCADE");
    db.undo_delete_custom_field(&du).unwrap();
    assert_eq!(
        db.custom_field_defs()
            .unwrap()
            .iter()
            .find(|x| x.id == diff.id)
            .unwrap(),
        &du.def
    );
    assert_eq!(
        db.custom_of(&k[2], "difficulty").unwrap(),
        Some(CustomValue::Text("hard".into()))
    );
    assert!(db.undo_delete_custom_field(&du).is_err(), "it exists again");
}

#[test]
fn custom_values_are_checked_at_write() {
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1"]).remove(0);
    for (label, kind, opts) in [
        ("T", CustomKind::Text, vec![]),
        ("N", CustomKind::Number, vec![]),
        ("B", CustomKind::Bool, vec![]),
        ("D", CustomKind::Date, vec![]),
        (
            "E",
            CustomKind::Enum,
            vec!["Café".to_string(), "Tea".to_string()],
        ),
        (
            "M",
            CustomKind::MultiEnum,
            vec!["a".to_string(), "b".to_string()],
        ),
        ("R", CustomKind::Rating, vec![]),
        ("Du", CustomKind::Duration, vec![]),
    ] {
        db.create_custom_field(label, kind, &opts).unwrap();
    }
    use CustomValue::*;
    let ok = |f: &str, v: CustomValue| db.set_custom(&k, f, Some(v)).unwrap();
    let refused = |f: &str, v: CustomValue| {
        // a stored value survives a refused call
        let before = db.custom_of(&k, f).unwrap();
        assert!(
            db.set_custom(&k, f, Some(v.clone())).is_err(),
            "{f} took {v:?}"
        );
        assert_eq!(db.custom_of(&k, f).unwrap(), before);
    };
    ok("t", Text("  Ame\u{301}lie ".into()));
    assert_eq!(db.custom_of(&k, "t").unwrap(), Some(Text("Amélie".into())));
    refused("t", Text("   ".into()));
    refused("t", Text("x".repeat(1001)));
    refused("t", Num(1.0));
    ok("n", Num(-2.5));
    refused("n", Num(f64::NAN));
    refused("n", Num(f64::INFINITY));
    refused("n", Text("3".into()));
    ok("b", Bool(false));
    assert_eq!(db.custom_of(&k, "b").unwrap(), Some(Bool(false)));
    refused("b", Num(1.0));
    for d in ["2021", "2021-03", "2024-02-29", "2000-02-29"] {
        ok("d", Text(d.into()));
    }
    for d in [
        "21",
        "2021-13",
        "2021-00",
        "2023-02-29",
        "1900-02-29",
        "2021-04-31",
        "2021-3",
        "2021-03-01T00",
        "soon",
    ] {
        assert!(!is_partial_date(d), "{d}");
        refused("d", Text(d.into()));
    }
    // enum: one of the options, stored as the option's own text
    ok("e", Text("CAFÉ".into()));
    assert_eq!(db.custom_of(&k, "e").unwrap(), Some(Text("Café".into())));
    refused("e", Text("cafe".into()));
    refused("e", Multi(vec!["Tea".into()]));
    // multi_enum: a list of options, once each; an empty list clears the field (unknown)
    ok("m", Multi(vec!["b".into(), "A".into(), "b".into()]));
    assert_eq!(
        db.custom_of(&k, "m").unwrap(),
        Some(Multi(vec!["a".into(), "b".into()]))
    );
    refused("m", Multi(vec!["a".into(), "c".into()]));
    refused("m", Text("a".into()));
    ok("m", Multi(vec![]));
    assert_eq!(db.custom_of(&k, "m").unwrap(), None);
    ok("r", Num(10.0));
    refused("r", Num(10.5));
    refused("r", Num(-0.5));
    ok("du", Num(3600.0));
    refused("du", Num(-1.0));
    // None clears; an unknown field is an error
    db.set_custom(&k, "n", None).unwrap();
    assert_eq!(db.custom_of(&k, "n").unwrap(), None);
    assert!(db.set_custom(&k, "nope", Some(Num(1.0))).is_err());
}

#[test]
fn presets_save_update_rename_delete_undo() {
    let db = StateDb::open_memory().unwrap();
    let rules = r#"{"v":1,"all":[{"field":"core.runner","op":"in","value":["wine"]}]}"#;
    let a = db
        .save_preset("  Wine games ", rules, Some("core.platform"), "{}")
        .unwrap();
    let p = &db.presets().unwrap()[0];
    assert_eq!(
        (p.name.as_str(), p.group_by.as_deref()),
        ("Wine games", Some("core.platform"))
    );
    assert!(p.created_at.is_some() && !p.quick);
    let (kind, e) = name_error(db.save_preset("WINE GAMES", rules, None, "{}"));
    assert_eq!(e.text(kind), "A filter with that name exists");
    assert_eq!(
        name_error(db.save_preset("", rules, None, "{}")).1,
        NameError::Empty
    );
    assert!(db.save_preset("bad", "{not json", None, "{}").is_err());
    let big = format!(r#"{{"all":[],"pad":"{}"}}"#, "x".repeat(33 * 1024));
    assert!(matches!(
        db.save_preset("big", &big, None, "{}"),
        Err(Error::Limit(_))
    ));
    db.update_preset(a, r#"{"all":[]}"#, None, r#"{"field":"core.name"}"#)
        .unwrap();
    assert_eq!(db.presets().unwrap()[0].rules, r#"{"all":[]}"#);
    db.rename_preset(a, "All of them").unwrap();
    let b = db.save_preset("Second", rules, None, "{}").unwrap();
    assert_eq!(
        name_error(db.rename_preset(b, "all OF them")).1,
        NameError::Duplicate
    );
    let undo = db.delete_preset(a).unwrap();
    assert_eq!(db.presets().unwrap().len(), 1);
    assert_eq!(
        db.undo_delete_preset(&undo).unwrap(),
        a,
        "the same id when it is free"
    );
    assert_eq!(db.presets().unwrap()[0], undo.preset);
}

#[test]
fn smart_playlists_create_pin_update_delete_undo() {
    let db = StateDb::open_memory().unwrap();
    let rules = r#"{"v":1,"all":[]}"#;
    let builtin = ["All", "Favourites", "Recent", "Hidden games", "Alle Spiele"];
    let id = db
        .create_smart_playlist("Weekend", rules, "{}", Some(0), &builtin)
        .unwrap();
    let p = &db.playlists().unwrap()[0];
    assert_eq!(
        (p.kind.as_str(), p.pinned, p.limit_n),
        ("smart", true, None),
        "pinned at creation"
    );
    assert!(p.created_at.is_some());
    // tab names: no leading dot, no built-in tab, no twin
    for (name, err) in [
        (".x", NameError::LeadingDot),
        ("favourites", NameError::Builtin),
        ("ALL", NameError::Builtin),
        ("alle  spiele", NameError::Builtin),
        ("WEEKEND", NameError::Duplicate),
    ] {
        assert_eq!(
            name_error(db.create_smart_playlist(name, rules, "{}", None, &builtin)).1,
            err,
            "{name}"
        );
    }
    assert!(
        db.create_smart_playlist("Big", rules, "{}", Some(5001), &builtin)
            .is_err()
    );
    db.update_playlist(id, r#"{"any":[]}"#, r#"{"field":"core.name"}"#, Some(25))
        .unwrap();
    assert_eq!(db.playlists().unwrap()[0].limit_n, Some(25));
    db.set_playlist_pinned(id, false).unwrap();
    assert!(!db.playlists().unwrap()[0].pinned);
    db.rename_playlist(id, "Weekend picks", &builtin).unwrap();
    let undo = db.delete_playlist(id).unwrap();
    assert!(db.playlists().unwrap().is_empty());
    assert_eq!(db.undo_delete_playlist(&undo).unwrap(), id);
    assert_eq!(
        db.playlists().unwrap()[0],
        undo.playlist,
        "same id, pin and rule"
    );
    // a manual playlist (phase 3) is not a smart one: the rule editor cannot save into it; its
    // delete and Undo keep its games in order
    let k = keys(&db, &["1", "2"]);
    db.conn
        .execute(
            "INSERT INTO playlist (name, kind, rules) VALUES ('Couch', 'manual', '{}')",
            [],
        )
        .unwrap();
    let manual = db.conn.last_insert_rowid();
    assert!(db.update_playlist(manual, rules, "{}", None).is_err());
    db.playlist_add(manual, &k[1]).unwrap();
    db.playlist_add(manual, &k[0]).unwrap();
    let items = db.playlist_items(manual).unwrap();
    assert_eq!(items, [k[1].clone(), k[0].clone()]);
    let undo = db.delete_playlist(manual).unwrap();
    assert!(db.playlist_items(manual).unwrap().is_empty());
    assert_eq!(db.undo_delete_playlist(&undo).unwrap(), manual);
    assert_eq!(db.playlist_items(manual).unwrap(), items);
}

#[test]
fn badges_are_the_seven_core_rows_by_importance() {
    let db = StateDb::open_memory().unwrap();
    let b = db.badge_defs().unwrap();
    let keys: Vec<&str> = b.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "running",
            "favourite",
            "completed",
            "installed",
            "new",
            "hidden",
            "achievements"
        ]
    );
    let new = b.iter().find(|x| x.key == "new").unwrap();
    assert_eq!(
        (new.label.as_str(), new.scope.as_str()),
        ("Recently installed", "page")
    );
    assert!(
        b.iter()
            .all(|x| x.enabled && x.builtin && x.rule.is_none() && x.source == "core")
    );
    let tile: Vec<&str> = b
        .iter()
        .filter(|x| x.scope != "page")
        .map(|x| x.key.as_str())
        .collect();
    assert_eq!(tile, ["running", "favourite"], "the default tile set (5.8)");
}

#[test]
fn rule_users_count_presets_playlists_and_badges() {
    let db = StateDb::open_memory().unwrap();
    let t = db.create_tag("Co-op", "").unwrap();
    let nested = format!(
        r#"{{"all":[{{"none":[{{"field":"state.tag","op":"has_all","value":[1,{t}]}}]}}]}}"#
    );
    db.save_preset("A", &nested, None, "{}").unwrap();
    db.save_preset(
        "B",
        r#"{"all":[{"field":"state.status","op":"eq","value":"beaten"}]}"#,
        None,
        "{}",
    )
    .unwrap();
    db.save_preset("C", "{damaged", None, "{}").unwrap_err();
    db.create_smart_playlist(
        "P",
        &format!(r#"{{"any":[{{"field":"state.tag","op":"has","value":{t}}}]}}"#),
        "{}",
        None,
        &[],
    )
    .unwrap();
    db.create_smart_playlist(
        "Q",
        r#"{"all":[{"field":"lutris.category","op":"has","value":7}]}"#,
        "{}",
        None,
        &[],
    )
    .unwrap();
    db.conn
        .execute(
            "UPDATE badge_def SET rule=?1 WHERE key='new'",
            [format!(
                r#"{{"all":[{{"field":"state.tag","op":"has","value":{t}}}]}}"#
            )],
        )
        .unwrap();
    let u = db.rule_users(&RuleTarget::Tag(t)).unwrap();
    assert_eq!((u.presets, u.playlists, u.badges, u.total()), (1, 1, 1, 3));
    assert_eq!(
        db.rule_users(&RuleTarget::Status("beaten".into()))
            .unwrap()
            .presets,
        1
    );
    assert_eq!(
        db.rule_users(&RuleTarget::Category(7)).unwrap().playlists,
        1
    );
    assert_eq!(
        db.rule_users(&RuleTarget::Category(t)).unwrap().total(),
        0,
        "a tag id is not a category"
    );
    assert_eq!(db.rule_users(&RuleTarget::Tag(t + 100)).unwrap().total(), 0);
}

// ---- verification 2 (p4-data-fix2) ----

#[test]
fn custom_option_respelled_keeps_values() {
    // D19 makes options unique by fold and `set_custom` stores a value in its option's spelling, so
    // respelling an option (`rpg` to `RPG`) is no removal: the values stay, in the new spelling, the
    // Undo clears nothing and gives the old spelling back; users are counted by fold
    // (verification 2, p4-data-v2-spec-5 and p4-data-v2-defects-2; DA-43)
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2", "3"]);
    let genre = db
        .create_custom_field("Genre", CustomKind::Enum, &["rpg".into(), "shooter".into()])
        .unwrap();
    let modes = db
        .create_custom_field(
            "Modes",
            CustomKind::MultiEnum,
            &["coop".into(), "pvp".into()],
        )
        .unwrap();
    let text = |s: &str| Some(CustomValue::Text(s.into()));
    let multi = |v: &[&str]| {
        Some(CustomValue::Multi(
            v.iter().map(|s| s.to_string()).collect(),
        ))
    };
    db.set_custom(&k[0], "genre", text("RPG")).unwrap();
    db.set_custom(&k[1], "genre", text("shooter")).unwrap();
    db.set_custom(&k[0], "modes", multi(&["coop", "pvp"]))
        .unwrap();
    db.set_custom(&k[2], "modes", multi(&["COOP"])).unwrap();
    assert_eq!(db.custom_of(&k[0], "genre").unwrap(), text("rpg"));
    assert_eq!(db.custom_option_users(genre.id, "RPG").unwrap(), 1);
    assert_eq!(db.custom_option_users(modes.id, "Coop").unwrap(), 2);
    // a respelling only: nothing cleared, the values follow the new spelling
    let o = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    assert!(removed_options(&o(&["rpg", "shooter"]), &o(&["RPG", "shooter"])).is_empty());
    assert_eq!(
        removed_options(&o(&["coop", "pvp", "solo"]), &o(&["PVP", "Co-op"])),
        o(&["coop", "solo"])
    );
    let u = db
        .set_custom_field_options(genre.id, &["RPG".into(), "shooter".into()])
        .unwrap();
    assert!(u.values.is_empty() && u.multi.is_empty(), "{u:?}");
    assert_eq!(db.custom_of(&k[0], "genre").unwrap(), text("RPG"));
    assert_eq!(db.custom_of(&k[1], "genre").unwrap(), text("shooter"));
    let um = db
        .set_custom_field_options(modes.id, &["COOP".into(), "pvp".into()])
        .unwrap();
    assert!(um.values.is_empty() && um.multi.is_empty(), "{um:?}");
    assert_eq!(
        db.custom_of(&k[0], "modes").unwrap(),
        multi(&["COOP", "pvp"])
    );
    assert_eq!(db.custom_of(&k[2], "modes").unwrap(), multi(&["COOP"]));
    assert_eq!(db.custom_option_users(modes.id, "COOP").unwrap(), 2);
    // the Undo: the old options and the old spelling of the values
    db.undo_custom_field_options(&u).unwrap();
    assert_eq!(db.custom_of(&k[0], "genre").unwrap(), text("rpg"));
    db.undo_custom_field_options(&um).unwrap();
    assert_eq!(
        db.custom_of(&k[0], "modes").unwrap(),
        multi(&["coop", "pvp"])
    );
    assert_eq!(db.custom_of(&k[2], "modes").unwrap(), multi(&["coop"]));
    // a respelling and a removal in one write: only the removed option's values are cleared
    let r = db
        .set_custom_field_options(modes.id, &["PVP".into()])
        .unwrap();
    let mut cleared = r.multi.clone();
    cleared.sort();
    let mut want = vec![
        (k[0].clone(), "coop".to_string()),
        (k[2].clone(), "coop".to_string()),
    ];
    want.sort();
    assert_eq!(cleared, want);
    assert_eq!(db.custom_of(&k[0], "modes").unwrap(), multi(&["PVP"]));
    assert_eq!(db.custom_of(&k[2], "modes").unwrap(), None);
    db.undo_custom_field_options(&r).unwrap();
    assert_eq!(
        db.custom_of(&k[0], "modes").unwrap(),
        multi(&["coop", "pvp"])
    );
    assert_eq!(db.custom_of(&k[2], "modes").unwrap(), multi(&["coop"]));
    // a value stored in another spelling than its option (written before the option was respelled by
    // an older build): found by fold, so a removal clears it
    db.conn
        .execute(
            "UPDATE custom_field_val SET v_text='SHOOTER' WHERE field_id=?1 AND game_key=?2",
            rusqlite::params![genre.id, k[1]],
        )
        .unwrap();
    assert_eq!(db.custom_option_users(genre.id, "shooter").unwrap(), 1);
    let g = db
        .set_custom_field_options(genre.id, &["rpg".into()])
        .unwrap();
    assert_eq!(g.values, vec![(k[1].clone(), "SHOOTER".to_string())]);
    assert_eq!(db.custom_of(&k[1], "genre").unwrap(), None);
}

// ---- verification 3 (p4-data-fix3) ----

#[test]
fn state_status_undo_after_id_reused() {
    // `completion_status.id` has no AUTOINCREMENT: a status made in the 10 s after a delete takes the
    // deleted one's id when that was the highest. Rules hold the key (D46), so the Undo puts the status
    // back under a new id with its games; only a taken key or label refuses (p4-data-v3-spec-1, DA-45)
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2", "3"]);
    let s = db.create_status("Replaying").unwrap();
    db.set_status(&k[0], Some(&s.key)).unwrap();
    db.set_status(&k[2], Some(&s.key)).unwrap();
    let undo = db.delete_status(s.id).unwrap();
    let other = db.create_status("Abandoned soon").unwrap();
    assert_eq!(other.id, s.id, "SQLite gave the new status the deleted id");
    db.set_status(&k[1], Some(&other.key)).unwrap();
    // meanwhile game 3 gets another status: the Undo leaves it (DA-21)
    db.set_status(&k[2], Some("playing")).unwrap();
    let id = db.undo_delete_status(&undo).unwrap();
    assert_ne!(id, s.id, "the id is taken: a new one");
    let back = db.statuses().unwrap();
    let got = back.iter().find(|x| x.id == id).unwrap();
    assert_eq!(
        got,
        &lco_state::organize::Status {
            id,
            ..undo.status.clone()
        },
        "key, label, order and flag are the deleted status's"
    );
    assert_eq!(db.status_of(&k[0]).unwrap().as_deref(), Some("replaying"));
    assert_eq!(db.status_counts().unwrap()[&id], 1);
    // the status made meanwhile keeps its id and its game
    let o = back.iter().find(|x| x.id == other.id).unwrap();
    assert_eq!(o, &other);
    assert_eq!(
        db.status_of(&k[1]).unwrap().as_deref(),
        Some("abandoned-soon")
    );
    assert_eq!(db.status_of(&k[2]).unwrap().as_deref(), Some("playing"));
    // when the id is still free the Undo gives the same id back and says so (a newer status keeps the
    // highest id, so SQLite would not pick it by itself)
    let later = db.create_status("Later").unwrap();
    assert!(later.id > id);
    let again = db.delete_status(id).unwrap();
    assert_eq!(db.undo_delete_status(&again).unwrap(), id);
    assert_eq!(db.status_of(&k[0]).unwrap().as_deref(), Some("replaying"));
    // a taken label or key refuses and writes nothing
    let gone = db.delete_status(id).unwrap();
    let twin = db.create_status("REPLAYING").unwrap();
    assert_eq!(
        name_error(db.undo_delete_status(&gone)),
        (NameKind::Status, NameError::Duplicate)
    );
    db.delete_status(twin.id).unwrap();
    let same_key = db.create_status("Replaying!").unwrap();
    assert_eq!(same_key.key, "replaying");
    assert_eq!(
        name_error(db.undo_delete_status(&gone)),
        (NameKind::Status, NameError::Duplicate)
    );
    assert_eq!(db.status_of(&k[0]).unwrap(), None);
    assert!(
        db.statuses()
            .unwrap()
            .iter()
            .all(|x| x.label != "Replaying")
    );
}

#[test]
fn custom_field_undo_after_id_reused() {
    // `custom_field_def.id` has no AUTOINCREMENT either: the newest field's id goes to a field made in
    // the 10 s after its delete. Rules hold the key (D46), so the Undo puts the field back under a new id
    // with its values and members; only a taken key or label refuses (p4-data-v3-spec-1, DA-45)
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2"]);
    let mood = db
        .create_custom_field("Mood", CustomKind::Enum, &["calm".into(), "tense".into()])
        .unwrap();
    db.set_custom(&k[0], "mood", Some(CustomValue::Text("tense".into())))
        .unwrap();
    let du = db.delete_custom_field(mood.id).unwrap();
    let score = db
        .create_custom_field("Score", CustomKind::Number, &[])
        .unwrap();
    assert_eq!(
        score.id, mood.id,
        "SQLite gave the new field the deleted id"
    );
    db.set_custom(&k[0], "score", Some(CustomValue::Num(7.0)))
        .unwrap();
    let id = db.undo_delete_custom_field(&du).unwrap();
    assert_ne!(id, mood.id, "the id is taken: a new one");
    let defs = db.custom_field_defs().unwrap();
    assert_eq!(
        defs.iter().find(|d| d.id == id).unwrap(),
        &lco_base::CustomFieldDef {
            id,
            ..du.def.clone()
        },
        "key, label, kind, options, flag and place are the deleted field's"
    );
    assert_eq!(
        db.custom_of(&k[0], "mood").unwrap(),
        Some(CustomValue::Text("tense".into()))
    );
    assert_eq!(
        db.custom_of(&k[0], "score").unwrap(),
        Some(CustomValue::Num(7.0)),
        "the field made meanwhile keeps its value"
    );
    assert_eq!(defs.iter().find(|d| d.id == score.id).unwrap(), &score);
    // the members of a multi_enum field the same way
    let modes = db
        .create_custom_field(
            "Modes",
            CustomKind::MultiEnum,
            &["coop".into(), "pvp".into()],
        )
        .unwrap();
    db.set_custom(
        &k[1],
        "modes",
        Some(CustomValue::Multi(vec!["coop".into(), "pvp".into()])),
    )
    .unwrap();
    let dm = db.delete_custom_field(modes.id).unwrap();
    let notes = db
        .create_custom_field("Notes", CustomKind::Text, &[])
        .unwrap();
    assert_eq!(notes.id, modes.id);
    let mid = db.undo_delete_custom_field(&dm).unwrap();
    assert_ne!(mid, modes.id);
    assert_eq!(
        db.custom_of(&k[1], "modes").unwrap(),
        Some(CustomValue::Multi(vec!["coop".into(), "pvp".into()]))
    );
    // when the id is still free the Undo gives the same id back and says so (a newer field keeps the
    // highest id, so SQLite would not pick it by itself)
    let later = db
        .create_custom_field("Later", CustomKind::Bool, &[])
        .unwrap();
    assert!(later.id > mid);
    let again = db.delete_custom_field(mid).unwrap();
    assert_eq!(db.undo_delete_custom_field(&again).unwrap(), mid);
    assert_eq!(
        db.custom_of(&k[1], "modes").unwrap(),
        Some(CustomValue::Multi(vec!["coop".into(), "pvp".into()]))
    );
    // a taken label or key refuses and writes nothing
    let gone = db.delete_custom_field(id).unwrap();
    let twin = db
        .create_custom_field("MOOD", CustomKind::Text, &[])
        .unwrap();
    assert_eq!(
        name_error(db.undo_delete_custom_field(&gone)),
        (NameKind::Field, NameError::Duplicate)
    );
    db.delete_custom_field(twin.id).unwrap();
    let same_key = db
        .create_custom_field("Mood!", CustomKind::Text, &[])
        .unwrap();
    assert_eq!(same_key.key, "mood");
    assert_eq!(
        name_error(db.undo_delete_custom_field(&gone)),
        (NameKind::Field, NameError::Duplicate)
    );
    assert!(
        db.custom_field_defs()
            .unwrap()
            .iter()
            .all(|d| d.label != "Mood")
    );
}

#[test]
fn custom_option_respelled_rewrites_rules() {
    // A respelling (DA-43) moves the values to the new spelling; the saved filters, smart playlists and
    // badge rules that name the option follow in the same transaction, as rules do for a tag or status
    // merge (4.2, RL-4), since lco-rules compares enum values exactly. The Undo gives the old spelling
    // back (p4-data-v3-spec-2, DA-46)
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2"]);
    let mood = db
        .create_custom_field("Mood", CustomKind::Enum, &["Calm".into(), "Tense".into()])
        .unwrap();
    let modes = db
        .create_custom_field(
            "Modes",
            CustomKind::MultiEnum,
            &["coop".into(), "pvp".into(), "solo".into()],
        )
        .unwrap();
    db.create_custom_field("Other", CustomKind::Enum, &["Calm".into()])
        .unwrap();
    db.set_custom(&k[0], "mood", Some(CustomValue::Text("Calm".into())))
        .unwrap();
    db.set_custom(
        &k[1],
        "modes",
        Some(CustomValue::Multi(vec!["coop".into()])),
    )
    .unwrap();
    let p_mood = r#"{"all":[{"field":"custom.mood","op":"eq","value":"Calm"}]}"#;
    let p_other = r#"{"all":[{"field":"custom.other","op":"eq","value":"Calm"}]}"#;
    // an option that is not respelled stays as the rule has it, even in another spelling
    let p_tense = r#"{"all":[{"field":"custom.mood","op":"eq","value":"tense"}]}"#;
    let l_modes = r#"{"any":[{"field":"custom.modes","op":"has","value":"coop"},{"none":[{"field":"custom.modes","op":"has_all","value":["coop","pvp","solo"]}]}]}"#;
    let b_mood = r#"{"all":[{"field":"custom.mood","op":"in","value":["Calm","Tense"]}]}"#;
    let preset = db.save_preset("Calm ones", p_mood, None, "{}").unwrap();
    let other = db.save_preset("Other calm", p_other, None, "{}").unwrap();
    let tense = db.save_preset("Tense ones", p_tense, None, "{}").unwrap();
    let pl = db
        .create_smart_playlist("Co-op", l_modes, "{}", None, &[])
        .unwrap();
    db.conn
        .execute("UPDATE badge_def SET rule=?1 WHERE key='new'", [b_mood])
        .unwrap();
    // a damaged rule that names the field is left byte for byte
    db.conn
        .execute(
            "UPDATE badge_def SET rule=?1 WHERE key='installed'",
            [r#"{"all":[{"field":"custom.mood","value":"Calm""#],
        )
        .unwrap();
    let preset_rules = |id: i64| -> String {
        db.presets()
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
            .rules
    };
    let playlist_rules = || -> String {
        db.playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.id == pl)
            .unwrap()
            .rules
    };
    let badge_rule = |key: &str| -> String {
        db.badge_defs()
            .unwrap()
            .into_iter()
            .find(|b| b.key == key)
            .unwrap()
            .rule
            .unwrap()
    };
    let json = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let u = db
        .set_custom_field_options(mood.id, &["CALM".into(), "Tense".into()])
        .unwrap();
    assert_eq!(
        db.custom_of(&k[0], "mood").unwrap(),
        Some(CustomValue::Text("CALM".into()))
    );
    assert_eq!(u.rules, 2, "the preset and the badge");
    assert_eq!(
        json(&preset_rules(preset)),
        json(r#"{"all":[{"field":"custom.mood","op":"eq","value":"CALM"}]}"#)
    );
    assert_eq!(
        json(&badge_rule("new")),
        json(r#"{"all":[{"field":"custom.mood","op":"in","value":["CALM","Tense"]}]}"#)
    );
    assert_eq!(preset_rules(other), p_other, "another field's option");
    assert_eq!(preset_rules(tense), p_tense, "an option not respelled");
    assert_eq!(playlist_rules(), l_modes, "another field");
    assert_eq!(
        badge_rule("installed"),
        r#"{"all":[{"field":"custom.mood","value":"Calm""#
    );
    // a multi_enum respelling with a removal: has, has_all, nested in none
    let um = db
        .set_custom_field_options(modes.id, &["COOP".into(), "pvp".into()])
        .unwrap();
    assert_eq!(um.rules, 1);
    assert_eq!(
        json(&playlist_rules()),
        json(
            r#"{"any":[{"field":"custom.modes","op":"has","value":"COOP"},{"none":[{"field":"custom.modes","op":"has_all","value":["COOP","pvp","solo"]}]}]}"#
        ),
        "a removed option stays in the rule (6.12 asks before)"
    );
    // the Undo: the old spelling in the rules too
    db.undo_custom_field_options(&um).unwrap();
    assert_eq!(json(&playlist_rules()), json(l_modes));
    db.undo_custom_field_options(&u).unwrap();
    assert_eq!(json(&preset_rules(preset)), json(p_mood));
    assert_eq!(json(&badge_rule("new")), json(b_mood));
    assert_eq!(preset_rules(other), p_other);
    assert_eq!(preset_rules(tense), p_tense);
    assert_eq!(
        db.custom_of(&k[0], "mood").unwrap(),
        Some(CustomValue::Text("Calm".into()))
    );
    // no respelling: no rule is touched
    let n = db
        .set_custom_field_options(mood.id, &["Calm".into(), "Tense".into(), "Sad".into()])
        .unwrap();
    assert_eq!(n.rules, 0);
}

/// 4.4 step 9, D55, D56 (added by the ui row, verification 2): a Properties edit is logged with its
/// masked changes and result; the overwritten mark takes the game's newest `ok` row only; a result
/// outside the CHECK list and a key with no identity are refused.
#[test]
fn state_properties_edit_log() {
    use lco_state::store::PropertiesEdit;
    let db = StateDb::open_memory().unwrap();
    let k = keys(&db, &["1", "2"]);
    let row = |key: &str, at: i64, result: &str| PropertiesEdit {
        game_key: key.into(),
        configpath: "game-1".into(),
        at,
        helper_version: "1".into(),
        lutris_version: "0.5.19".into(),
        backup_path: format!("/b/{at}.yml"),
        changes: r#"{"system":{"env":["API_KEY=***","API_KEY=***"]}}"#.into(),
        result: result.into(),
    };
    db.add_properties_edit(&row(&k[0], 10, "ok")).unwrap();
    db.add_properties_edit(&row(&k[0], 20, "ok")).unwrap();
    db.add_properties_edit(&row(&k[0], 30, "restored")).unwrap();
    db.add_properties_edit(&row(&k[1], 40, "ok")).unwrap();
    assert!(db.mark_properties_edit_overwritten(&k[0]).unwrap());
    let got: Vec<(i64, String)> = db
        .properties_edits(&k[0])
        .unwrap()
        .into_iter()
        .map(|e| (e.at, e.result))
        .collect();
    assert_eq!(
        got,
        [
            (10, "ok".to_string()),
            (20, "overwritten".to_string()),
            (30, "restored".to_string())
        ]
    );
    assert_eq!(
        db.properties_edits(&k[1]).unwrap()[0].result,
        "ok",
        "other game untouched"
    );
    assert_eq!(
        db.properties_edits(&k[0]).unwrap()[0].changes,
        r#"{"system":{"env":["API_KEY=***","API_KEY=***"]}}"#
    );
    assert!(
        db.add_properties_edit(&row(&k[0], 50, "made-up")).is_err(),
        "CHECK list"
    );
    assert!(
        db.add_properties_edit(&row("g1-0000000000000999", 50, "ok"))
            .is_err(),
        "no identity"
    );
    let none = keys(&db, &["3"]);
    assert!(!db.mark_properties_edit_overwritten(&none[0]).unwrap());
}
