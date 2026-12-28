use super::*;

fn ids(v: &[ActionItem]) -> Vec<&str> {
    v.iter().map(|a| a.id.as_str()).collect()
}

fn ctx() -> Ctx {
    Ctx {
        has_game: true,
        installed: true,
        lutris: true,
        ..Default::default()
    }
}

#[test]
fn play_first_then_the_rest_in_order() {
    let r = ActionRegistry::with_core();
    let v = r.resolve(Scope::Game, &ctx());
    // the order of 6.1 (Tags and Status join with the organizer pages)
    assert_eq!(
        ids(&v),
        [
            "game.play",
            "game.favourite",
            "game.categories",
            "game.hide",
            "game.properties",
            "game.details"
        ]
    );
    assert_eq!(v[0].group, "primary");
    let v = r.resolve(
        Scope::Game,
        &Ctx {
            category_view: true,
            hidden: true,
            ..ctx()
        },
    );
    assert_eq!(
        ids(&v),
        [
            "game.unhide",
            "game.play",
            "game.favourite",
            "game.categories",
            "game.remove-from-category",
            "game.properties",
            "game.details"
        ]
    );
}

#[test]
fn running_game_swaps_play_for_stop() {
    let r = ActionRegistry::with_core();
    let v = r.resolve(
        Scope::Game,
        &Ctx {
            running: true,
            can_stop: true,
            ..ctx()
        },
    );
    assert_eq!(v[0].id, "game.stop");
    assert!(v[0].enabled && v[0].danger);
    assert!(!ids(&v).contains(&"game.play"));
}

#[test]
fn a_game_that_cannot_be_stopped_has_a_disabled_stop_with_the_reason() {
    let r = ActionRegistry::with_core();
    let v = r.resolve(
        Scope::Game,
        &Ctx {
            running: true,
            can_stop: false,
            ..ctx()
        },
    );
    let stop = v.iter().find(|a| a.id == "game.stop").unwrap();
    assert!(!stop.enabled);
    assert_eq!(stop.hint, "Cannot stop");
}

#[test]
fn not_installed_game_cannot_play() {
    let r = ActionRegistry::with_core();
    let v = r.resolve(
        Scope::Game,
        &Ctx {
            installed: false,
            ..ctx()
        },
    );
    assert!(!v[0].enabled);
    assert_eq!(v[0].hint, "Not installed");
}

#[test]
fn no_selected_game_means_no_game_actions() {
    let r = ActionRegistry::with_core();
    assert!(r.resolve(Scope::Game, &Ctx::default()).is_empty());
    assert!(!r.resolve(Scope::Main, &Ctx::default()).is_empty());
}

#[test]
fn extension_actions_merge_into_the_same_list() {
    let mut r = ActionRegistry::with_core();
    let item = ActionItem {
        id: "ludusavi/backup".into(),
        label: "Back up saves".into(),
        ..Default::default()
    };
    r.register_extension("ludusavi", item, Scope::Game, 5, Needs::default())
        .unwrap();
    let v = r.resolve(Scope::Game, &ctx());
    let pos = v.iter().position(|a| a.id == "ludusavi/backup").unwrap();
    assert_eq!(v[pos].group, "extension");
    // extension group comes after core game groups
    assert!(pos > v.iter().position(|a| a.id == "game.categories").unwrap());
    r.unregister_extension("ludusavi");
    assert!(
        r.resolve(Scope::Game, &ctx())
            .iter()
            .all(|a| a.id != "ludusavi/backup")
    );
}

#[test]
fn extension_ids_are_validated() {
    let mut r = ActionRegistry::with_core();
    let mk = |id: &str| ActionItem {
        id: id.into(),
        label: "x".into(),
        ..Default::default()
    };
    assert!(matches!(
        r.register_extension("a", mk("game.play"), Scope::Game, 0, Needs::default()),
        Err(RegisterError::CoreIdReserved(_))
    ));
    assert!(matches!(
        r.register_extension("a", mk("noslash"), Scope::Game, 0, Needs::default()),
        Err(RegisterError::BadExtensionId(_))
    ));
    assert!(
        matches!(
            r.register_extension("a", mk("b/x"), Scope::Game, 0, Needs::default()),
            Err(RegisterError::BadExtensionId(_))
        ),
        "id must carry the registering extension"
    );
    assert!(matches!(
        r.register_extension("a", mk("a/x/y"), Scope::Game, 0, Needs::default()),
        Err(RegisterError::BadExtensionId(_))
    ));
    r.register_extension("a", mk("a/x"), Scope::Game, 0, Needs::default())
        .unwrap();
    assert!(matches!(
        r.register_extension("a", mk("a/x"), Scope::Game, 0, Needs::default()),
        Err(RegisterError::Duplicate(_))
    ));
}

#[test]
fn needs_filter_extension_actions() {
    let mut r = ActionRegistry::with_core();
    let item = ActionItem {
        id: "e/live".into(),
        label: "Live".into(),
        ..Default::default()
    };
    r.register_extension(
        "e",
        item,
        Scope::Game,
        5,
        Needs {
            running: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        r.resolve(Scope::Game, &ctx())
            .iter()
            .all(|a| a.id != "e/live")
    );
    assert!(
        r.resolve(
            Scope::Game,
            &Ctx {
                running: true,
                ..ctx()
            }
        )
        .iter()
        .any(|a| a.id == "e/live")
    );
}

#[test]
fn main_menu_playing_now_only_while_something_runs() {
    let r = ActionRegistry::with_core();
    assert!(
        r.resolve(Scope::Main, &Ctx::default())
            .iter()
            .all(|a| a.id != "nav.playing")
    );
    let v = r.resolve(
        Scope::Main,
        &Ctx {
            any_running: true,
            playing_name: "Doom".into(),
            ..Default::default()
        },
    );
    assert_eq!(v[0].id, "nav.playing");
    assert_eq!(v[0].hint, "Doom");
}

#[test]
fn danger_implies_confirm_and_the_core_confirm_list_is_fixed() {
    let r = ActionRegistry::with_core();
    let all = Ctx {
        has_game: true,
        installed: true,
        running: true,
        can_stop: true,
        any_running: true,
        ..Default::default()
    };
    for scope in [Scope::Game, Scope::Main, Scope::Power, Scope::Pause] {
        for it in r.resolve(scope, &all) {
            if it.danger {
                assert!(r.needs_confirm(&it.id), "{} is dangerous", it.id);
            }
        }
    }
    for id in [
        "game.stop",
        "app.exit",
        "power.sleep",
        "power.shutdown",
        "power.restart",
        "power.logout",
    ] {
        assert!(r.needs_confirm(id), "{id}");
    }
    for id in ["game.play", "game.favourite", "nav.library", "nav.settings"] {
        assert!(!r.needs_confirm(id), "{id}");
    }
    assert!(!r.needs_confirm("no.such.action"));
}

#[test]
fn a_sub_list_resolves_under_its_parent_and_not_in_the_top_list() {
    let mut r = ActionRegistry::with_core();
    let item = |id: &str, label: &str| ActionItem {
        id: id.into(),
        label: label.into(),
        ..Default::default()
    };
    r.register_extension("x", item("x/a", "A"), Scope::Game, 60, Needs::default())
        .unwrap();
    r.register_extension("x", item("x/b", "B"), Scope::Game, 61, Needs::default())
        .unwrap();
    assert!(r.set_parent("x/a", "game.categories"));
    assert!(r.set_parent("x/b", "game.categories"));
    assert!(!r.set_parent("x/a", "x/b"), "one level only");
    assert!(!r.set_parent("x/a", "power.sleep"), "same scope only");
    assert!(!r.set_parent("nope", "game.categories"));
    let ctx = Ctx {
        has_game: true,
        installed: true,
        ..Default::default()
    };
    let top: Vec<_> = r
        .resolve(Scope::Game, &ctx)
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert!(top.contains(&"game.categories".to_string()));
    assert!(!top.iter().any(|i| i.starts_with("x/")));
    let sub: Vec<_> = r
        .resolve_sub("game.categories", &ctx)
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(sub, ["x/a", "x/b"]);
    assert!(r.resolve_sub("game.play", &ctx).is_empty());
    assert!(r.resolve_sub("nope", &ctx).is_empty());
}

#[test]
fn power_session_actions_are_marked_dangerous() {
    let r = ActionRegistry::with_core();
    let v = r.resolve(Scope::Power, &Ctx::default());
    assert_eq!(
        ids(&v),
        [
            "app.exit",
            "power.sleep",
            "power.restart",
            "power.shutdown",
            "power.logout"
        ]
    );
    assert!(v.iter().find(|a| a.id == "power.shutdown").unwrap().danger);
    assert!(!v.iter().find(|a| a.id == "power.sleep").unwrap().danger);
}

#[test]
fn favourite_label_and_check_follow_state() {
    let r = ActionRegistry::with_core();
    let v = r.resolve(
        Scope::Game,
        &Ctx {
            favourite: true,
            categories: Some(2),
            ..ctx()
        },
    );
    let f = v.iter().find(|a| a.id == "game.favourite").unwrap();
    assert!(f.checked);
    assert_eq!(f.label, "Remove from favourites");
    assert_eq!(
        v.iter().find(|a| a.id == "game.categories").unwrap().hint,
        "2 categories"
    );
}
