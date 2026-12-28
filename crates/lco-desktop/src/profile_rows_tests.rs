use super::*;
use crate::layout::PlayerLayout;

fn prof(name: &str) -> Profile {
    Profile {
        name: name.into(),
        layout: PlayerLayout::default(),
    }
}

fn fixture() -> Layouts {
    let mut l = Layouts::default();
    l.global.profiles.insert("racing".into(), prof("Racing"));
    l.global.profiles.insert("story".into(), prof("Story"));
    let g = l.games.entry("steam:1".into()).or_default();
    g.name = "One".into();
    g.profiles.insert("own".into(), prof("Mine"));
    l
}

fn ids(v: &[Row]) -> Vec<&str> {
    v.iter().map(|r| r.id.as_str()).collect()
}

fn checked(v: &[Row]) -> Vec<&str> {
    v.iter()
        .filter(|r| r.checked)
        .map(|r| r.id.as_str())
        .collect()
}

#[test]
fn the_global_page_lists_default_and_the_global_profiles() {
    let l = fixture();
    let v = profile_rows(&l, None, 0);
    assert_eq!(
        ids(&v),
        [
            "profile:default",
            "profile:g:racing",
            "profile:g:story",
            "new",
            "edit"
        ]
    );
    assert_eq!(checked(&v), ["profile:default"]);
    assert_eq!(v[0].label, "Default");
    assert_eq!(v[0].detail, "Global default");
    assert_eq!(v[1].detail, "Global");
    assert_eq!(v[4].label, "Edit Default");
    // no rename or delete for the Default profile, no reset while it is stock
    assert!(v.iter().all(|r| r.enabled));
}

#[test]
fn a_game_page_adds_the_global_setting_and_its_own_profiles() {
    let mut l = fixture();
    l.global.slots.insert(1, SlotRef::Global("racing".into()));
    let v = profile_rows(&l, Some("steam:1"), 1);
    assert_eq!(
        ids(&v),
        [
            "profile:inherit",
            "profile:default",
            "profile:g:racing",
            "profile:g:story",
            "profile:p:own",
            "new",
            "edit"
        ]
    );
    assert_eq!(v[0].label, "Global setting");
    assert_eq!(v[0].detail, "Racing", "says what it resolves to");
    assert_eq!(checked(&v), ["profile:inherit"]);
    assert_eq!(v[4].detail, "This game");
    // inherit: Edit names what is used, but nothing can be renamed or deleted from here
    assert_eq!(v[6].label, "Edit Racing");
    // another game with no entry sees no game profiles
    let w = profile_rows(&l, Some("steam:9"), 0);
    assert!(!ids(&w).iter().any(|i| i.starts_with("profile:p:")));
    assert_eq!(checked(&w), ["profile:inherit"]);
}

#[test]
fn a_pinned_profile_can_be_renamed_and_deleted() {
    let mut l = fixture();
    l.slot_set(
        &scope_of(Some(("steam:1", "One"))),
        0,
        SlotRef::Game("own".into()),
    )
    .unwrap();
    let v = profile_rows(&l, Some("steam:1"), 0);
    assert_eq!(checked(&v), ["profile:p:own"]);
    assert_eq!(
        &ids(&v)[5..],
        ["new", "edit", "rename", "delete"],
        "{:?}",
        ids(&v)
    );
    assert_eq!(v[6].label, "Edit Mine");
    // global table
    l.slot_set(&Scope::Global, 2, SlotRef::Global("story".into()))
        .unwrap();
    let v = profile_rows(&l, None, 2);
    assert_eq!(checked(&v), ["profile:g:story"]);
    assert!(ids(&v).contains(&"delete") && ids(&v).contains(&"rename"));
}

#[test]
fn reset_shows_only_when_the_default_is_customised() {
    let mut l = fixture();
    assert!(!ids(&profile_rows(&l, None, 0)).contains(&"reset-default"));
    l.global.default = Some(PlayerLayout::default());
    let v = profile_rows(&l, None, 0);
    assert_eq!(v.last().unwrap().id, "reset-default");
    assert_eq!(v.last().unwrap().label, "Reset Default to stock");
}

#[test]
fn a_dangling_pin_reads_as_inherit_or_default() {
    let mut l = fixture();
    l.global.slots.insert(0, SlotRef::Global("gone".into()));
    assert_eq!(pick_of(&l, None, 0), Pick::Slot(SlotRef::Default));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(0, SlotRef::Game("gone".into()));
    assert_eq!(pick_of(&l, Some("steam:1"), 0), Pick::Inherit);
    assert_eq!(in_use(&l, Some("steam:1"), 0), SlotRef::Default);
}

#[test]
fn template_rows_offer_every_profile_everywhere() {
    let mut l = fixture();
    let g = l.games.entry("steam:2".into()).or_default();
    g.name = "Two".into();
    g.profiles.insert("x".into(), prof("Wide"));
    let v = template_rows(&l);
    assert_eq!(
        ids(&v),
        [
            "template:default",
            "template:g:racing",
            "template:g:story",
            "template:p:steam:1:own",
            "template:p:steam:2:x"
        ]
    );
    assert_eq!(v[3].label, "Mine \u{b7} One");
    assert_eq!(v[4].label, "Wide \u{b7} Two");
    assert!(v.iter().all(|r| !r.checked));
}

#[test]
fn row_ids_round_trip() {
    for p in [
        Pick::Inherit,
        Pick::Slot(SlotRef::Default),
        Pick::Slot(SlotRef::Global("racing".into())),
        Pick::Slot(SlotRef::Game("own".into())),
    ] {
        assert_eq!(parse_pick(&pick_id(&p)), Some(p));
    }
    assert_eq!(parse_pick("new"), None);
    assert_eq!(parse_pick("profile:g:BAD ID"), None);
    assert_eq!(row_profile("profile:default"), None);
    assert_eq!(
        row_profile("profile:p:own"),
        Some(SlotRef::Game("own".into()))
    );
    assert_eq!(parse_template("template:default"), Some(Template::Default));
    assert_eq!(
        parse_template("template:g:racing"),
        Some(Template::Global("racing".into()))
    );
    assert_eq!(
        parse_template("template:p:steam:1:own"),
        Some(Template::Game {
            key: "steam:1".into(),
            id: "own".into()
        })
    );
    assert_eq!(parse_template("template:p:nocolon"), None);
    for a in [
        Action::New,
        Action::Edit,
        Action::Rename,
        Action::Delete,
        Action::ResetDefault,
    ] {
        assert_eq!(Action::from_id(a.id()), Some(a));
    }
    assert_eq!(Action::from_id("profile:default"), None);
}

#[test]
fn the_slot_text_names_where_a_pin_comes_from() {
    let mut l = fixture();
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    assert_eq!(slot_text(&l, None, 0), "Racing");
    assert_eq!(slot_text(&l, None, 1), "Default");
    // a game that follows the global table shows the plain name
    assert_eq!(slot_text(&l, Some("steam:1"), 0), "Racing");
    let one = l.games.get_mut("steam:1").unwrap();
    one.slots.insert(0, SlotRef::Game("own".into()));
    one.slots.insert(1, SlotRef::Global("story".into()));
    one.slots.insert(2, SlotRef::Default);
    assert_eq!(slot_text(&l, Some("steam:1"), 0), "Mine \u{b7} this game");
    assert_eq!(slot_text(&l, Some("steam:1"), 1), "Story \u{b7} global");
    assert_eq!(slot_text(&l, Some("steam:1"), 2), "Default");
    assert_eq!(
        slot_texts(&l, Some("steam:1"), 3),
        ["Mine \u{b7} this game", "Story \u{b7} global", "Default"]
    );
}

#[test]
fn the_delete_note_says_who_goes_back() {
    let mut l = fixture();
    assert_eq!(
        delete_note(&l, &Scope::Global, "racing"),
        "No player uses it."
    );
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    l.games
        .get_mut("steam:1")
        .unwrap()
        .slots
        .insert(2, SlotRef::Global("racing".into()));
    assert_eq!(
        delete_note(&l, &Scope::Global, "racing"),
        "Players that use it go back to the global setting: Player 1 (every game), Player 3 in One."
    );
    // asking never changes the layouts
    assert!(l.global.profiles.contains_key("racing"));
    assert_eq!(profiles_heading(1), "Player 2 \u{b7} layout profile");
}

#[test]
fn an_op_makes_the_same_id_in_two_copies_and_the_others_follow() {
    let mut a = Layouts::default();
    let mut b = Layouts::default();
    let new = ProfileOp::New {
        scope: Scope::Global,
        name: "Racing".into(),
        template: None,
        ms: 1000,
    };
    let (da, db) = (new.apply(&mut a).unwrap(), new.apply(&mut b).unwrap());
    assert_eq!(da.id, db.id);
    let id = da.id.unwrap();
    assert_eq!(id, "p1000");
    let set = ProfileOp::SlotSet {
        scope: Scope::Global,
        slot: 0,
        to: SlotRef::Global(id.clone()),
    };
    set.apply(&mut a).unwrap();
    assert_eq!(a.slot_label(None, 0).name, "Racing");
    ProfileOp::Rename {
        scope: Scope::Global,
        id: id.clone(),
        name: "Drift".into(),
    }
    .apply(&mut a)
    .unwrap();
    assert_eq!(a.slot_label(None, 0).name, "Drift");
    let gone = ProfileOp::Delete {
        scope: Scope::Global,
        id: id.clone(),
    }
    .apply(&mut a)
    .unwrap()
    .gone;
    assert_eq!(gone, vec![(None, 0)]);
    assert!(
        ProfileOp::Delete {
            scope: Scope::Global,
            id
        }
        .apply(&mut a)
        .is_err(),
        "a second delete says it is gone"
    );
    ProfileOp::DefaultReset.apply(&mut a).unwrap();
    ProfileOp::SlotClear {
        game: "x".into(),
        slot: 0,
    }
    .apply(&mut a)
    .unwrap();
}

#[test]
fn a_game_gets_xbox_controllers_only_and_its_own_again() {
    let op = |on| ProfileOp::PlaystationAsXbox {
        game: "steam:1".into(),
        name: "Hades".into(),
        on,
    };
    let mut l = Layouts::default();
    op(true).apply(&mut l).unwrap();
    assert!(l.is_playstation_as_xbox("steam:1"));
    // Its pages are those of a game that has nothing else of its own.
    assert_eq!(pick_of(&l, Some("steam:1"), 0), Pick::Inherit);
    assert_eq!(template_rows(&l).len(), 1);
    op(false).apply(&mut l).unwrap();
    assert_eq!(l, Layouts::default());
}
