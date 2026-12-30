use super::*;

fn facts() -> Facts {
    Facts {
        running: false,
        favourite: false,
        hidden: false,
        categories: 0,
        in_category: false,
        pictures: false,
        saves: false,
        online: false,
        launch: false,
        controllers: false,
        modes: false,
        start_with: None,
        nexus: false,
        mods: false,
    }
}
fn ids(f: &Facts) -> Vec<&'static str> {
    menu(f).iter().map(|r| r.id).collect()
}

#[test]
fn mods_is_there_only_for_a_game_with_a_mod_manager() {
    assert!(!ids(&facts()).contains(&"ext.mods"));
    let m = menu(&Facts {
        mods: true,
        ..facts()
    });
    let row = m.iter().find(|r| r.id == "ext.mods").unwrap();
    assert_eq!(row.label, "Mods");
}

#[test]
fn a_plain_game() {
    assert_eq!(
        ids(&facts()),
        [
            "game.play",
            "game.favourite",
            "game.categories",
            "game.hide",
            "game.details"
        ]
    );
}
#[test]
fn pictures_need_their_program() {
    let l = ids(&Facts {
        pictures: true,
        saves: false,
        ..facts()
    });
    assert_eq!(l[4..], ["game.steamgrid", "game.details"]);
    let l: Vec<_> = pictures_menu().iter().map(|r| r.id).collect();
    assert_eq!(l, ["art.auto", "art.browse", "art.logo", "art.reset"]);
}
#[test]
fn details_online_are_offered_last() {
    let l = ids(&Facts {
        online: true,
        ..facts()
    });
    assert_eq!(l[4..], ["game.details", "game.online"]);
    assert!(!ids(&facts()).contains(&"game.online"));
}
#[test]
fn launch_options_stand_before_the_details() {
    let l = ids(&Facts {
        launch: true,
        ..facts()
    });
    assert_eq!(l[4..], ["game.properties", "game.details"]);
}
#[test]
fn controller_layout_stands_after_saves_before_details() {
    let l = ids(&Facts {
        saves: true,
        launch: true,
        controllers: true,
        ..facts()
    });
    assert_eq!(
        l[4..],
        [
            "game.saves",
            "game.controllers",
            "game.properties",
            "game.details"
        ]
    );
    let r = menu(&Facts {
        controllers: true,
        ..facts()
    });
    let r = r.iter().find(|r| r.id == "game.controllers").unwrap();
    assert_eq!(
        (r.label, r.hint.as_str(), r.icon),
        ("Controller layout...", "Remap, gyro", "pad")
    );
    assert!(!ids(&facts()).contains(&"game.controllers"));
}
#[test]
fn a_hidden_game_comes_back_first() {
    let l = ids(&Facts {
        hidden: true,
        ..facts()
    });
    assert_eq!(l[0], "game.unhide");
    assert!(!l.contains(&"game.hide"));
}
#[test]
fn a_running_game_in_its_category() {
    let l = ids(&Facts {
        running: true,
        in_category: true,
        ..facts()
    });
    assert_eq!(
        l[..5],
        [
            "game.play",
            "game.stop",
            "game.favourite",
            "game.categories",
            "game.remove-from-category"
        ]
    );
}
#[test]
fn the_rows_say_what_they_do() {
    let row = |f: &Facts, id: &str| {
        let r = menu(f).into_iter().find(|r| r.id == id).unwrap();
        (r.label, r.hint)
    };
    let f = facts();
    assert_eq!(row(&f, "game.favourite").0, "Add to favourites");
    assert_eq!(row(&f, "game.categories").1, "");
    let f = Facts {
        favourite: true,
        categories: 1,
        ..facts()
    };
    assert_eq!(row(&f, "game.favourite").0, "Remove from favourites");
    assert_eq!(row(&f, "game.categories").1, "1 collection");
    let f = Facts {
        categories: 3,
        ..facts()
    };
    assert_eq!(row(&f, "game.categories").1, "3 collections");
}
#[test]
fn only_the_users_categories_are_listed_once() {
    let mut l = vec!["racing".to_string()];
    let more = [
        "favorite", ".hidden", "all", "", "Zelda", "racing", "Arcade",
    ];
    join(&mut l, more.map(String::from));
    assert_eq!(l, ["Arcade", "racing", "Zelda"]);
}
#[test]
fn a_new_name_is_checked() {
    let taken = ["Racing".to_string()];
    assert_eq!(new_name(" Puzzle ", &taken).unwrap(), "Puzzle");
    for bad in ["", "Racing", "favorite", ".hidden"] {
        assert!(new_name(bad, &taken).is_err(), "{bad:?}");
    }
}
#[test]
fn a_failed_write_is_told() {
    let t = |r| error_text(&Error::Refused(r));
    assert_eq!(t(Refusal::GameGone), "This game is no longer in Lutris");
    assert_eq!(t(Refusal::Changed), CHANGED);
    assert_eq!(t(Refusal::NameExists), "A collection with that name exists");
}

#[test]
fn graphics_modes_stand_between_the_saves_and_the_controller_layout() {
    let l = ids(&Facts {
        saves: true,
        modes: true,
        controllers: true,
        ..facts()
    });
    let at = |id: &str| l.iter().position(|x| *x == id).unwrap();
    assert_eq!(at("game.modes"), at("game.saves") + 1);
    assert_eq!(at("game.controllers"), at("game.modes") + 1);
    assert!(!ids(&facts()).contains(&"game.modes"));
}

#[test]
fn start_with_says_the_way_and_stands_after_the_controller_layout() {
    let f = Facts {
        controllers: true,
        launch: true,
        start_with: Some("Play in VR".into()),
        ..facts()
    };
    let l = ids(&f);
    let at = |id: &str| l.iter().position(|x| *x == id).unwrap();
    assert_eq!(at("game.start-with"), at("game.controllers") + 1);
    assert_eq!(at("game.properties"), at("game.start-with") + 1);
    let row = menu(&f).remove(at("game.start-with"));
    assert_eq!((row.label, &*row.hint), ("Start with...", "Play in VR"));
    assert!(!ids(&facts()).contains(&"game.start-with"));
}

#[test]
fn find_mods_on_nexus_stands_before_the_launch_options() {
    let l = ids(&Facts {
        launch: true,
        nexus: true,
        ..facts()
    });
    let at = |id: &str| l.iter().position(|x| *x == id).unwrap();
    assert_eq!(at("game.properties"), at("game.mods") + 1);
    assert!(!ids(&facts()).contains(&"game.mods"));
}

#[test]
fn the_rows_of_more_options_leave_the_menu_in_their_own_order() {
    let mut m = menu(&Facts {
        pictures: true,
        ..facts()
    });
    let before: Vec<&str> = m.iter().map(|r| r.id).collect();
    let first = before
        .iter()
        .position(|i| ["game.hide", "game.steamgrid"].contains(i))
        .unwrap();
    let (at, under) = under_more(&mut m, &["game.steamgrid", "no.such", "game.hide"]).unwrap();
    assert_eq!(at, first, "where the first of them stood");
    let under: Vec<&str> = under.iter().map(|r| r.id).collect();
    assert_eq!(under, ["game.steamgrid", "game.hide"]);
    let left: Vec<&str> = m.iter().map(|r| r.id).collect();
    let want: Vec<&str> = before.into_iter().filter(|i| !under.contains(i)).collect();
    assert_eq!(left, want);
    assert!(under_more(&mut m, &["no.such"]).is_none());
}
