use super::*;

#[test]
fn routes_and_layers_of_later_phases_are_refused_by_default() {
    let mut n = NavState::new();
    for r in ROUTES.iter().filter(|r| !REACHABLE_ROUTES.contains(r)) {
        assert_eq!(
            n.go(r, ""),
            Err(NavError::Unavailable(r.to_string())),
            "{r}"
        );
        assert_eq!(n.go_root(r, ""), Err(NavError::Unavailable(r.to_string())));
    }
    for l in LAYERS.iter().filter(|l| !REACHABLE_LAYERS.contains(l)) {
        assert_eq!(
            n.open_layer(l, ""),
            Err(NavError::Unavailable(l.to_string())),
            "{l}"
        );
    }
    assert_eq!(n.route(), "home");
    assert!(n.layer_ids().is_empty());
    assert!(n.go("library", "").is_ok());
    assert!(n.open_layer("main-menu", "").is_ok());
    assert_eq!(
        n.go("nowhere", ""),
        Err(NavError::UnknownRoute("nowhere".into()))
    );
    n.set_available::<Vec<String>>(None);
    n.set_available_layers::<Vec<String>>(None);
    assert!(n.go("stats", "").is_ok());
    assert!(n.open_layer("filter", "").is_ok());
}

#[test]
fn starts_on_home_with_nothing_to_go_back_to() {
    let n = NavState::new();
    let v = n.view();
    assert_eq!(
        (
            v.route.as_str(),
            v.layer.as_str(),
            v.stack_depth,
            v.can_back
        ),
        ("home", "none", 1, false)
    );
    assert_eq!(v.action, "none");
}

#[test]
fn push_and_pop_track_previous_and_action() {
    let mut n = NavState::new();
    n.go("library", "").unwrap();
    n.go("game", "g1-a").unwrap();
    let v = n.view();
    assert_eq!(
        (
            v.route.as_str(),
            v.previous_route.as_str(),
            v.action,
            v.stack_depth
        ),
        ("game", "library", "push", 3)
    );
    assert_eq!(n.back(), Back::Popped);
    let v = n.view();
    assert_eq!(
        (v.route.as_str(), v.previous_route.as_str(), v.action),
        ("library", "game", "pop")
    );
    assert!(v.can_back);
}

#[test]
fn back_closes_layers_before_pages() {
    let mut n = NavState::new();
    n.go("library", "").unwrap();
    n.open_layer("context-menu", "g1-a").unwrap();
    n.open_layer("submenu", "cats").unwrap();
    assert_eq!(n.view().layer, "submenu");
    assert_eq!(n.back(), Back::LayerClosed("submenu".into()));
    assert_eq!(n.back(), Back::LayerClosed("context-menu".into()));
    assert_eq!(n.route(), "library");
    assert_eq!(n.back(), Back::Popped);
    assert_eq!(n.back(), Back::AtRoot);
    assert_eq!(n.route(), "home");
}

#[test]
fn same_route_and_params_is_a_noop_other_params_replace() {
    let mut n = NavState::new();
    n.go("game", "a").unwrap();
    n.go("game", "a").unwrap();
    assert_eq!(n.view().stack_depth, 2);
    n.go("game", "b").unwrap();
    let v = n.view();
    assert_eq!(
        (v.stack_depth, v.params.as_str(), v.action),
        (2, "b", "replace")
    );
}

#[test]
fn going_to_a_page_already_in_the_stack_pops_to_it() {
    let mut n = NavState::new();
    n.go("game", "a").unwrap();
    n.go("details", "a").unwrap();
    n.go("game", "a").unwrap();
    assert_eq!(n.view().stack_depth, 2);
    assert_eq!(n.view().action, "pop");
    assert_eq!(n.route(), "game");
}

/// 6.6 "B pops to the previous route as usual" (O-6 of the e2e row): the organizer pages and
/// the rule editor are route `categories` with params (D51); opened from the Categories page
/// they go on top of it, one of them replaces another, and the Categories page asked for
/// again from one of them is popped back to.
#[test]
fn a_page_of_the_categories_page_goes_on_top_of_it() {
    let mut n = NavState::new();
    n.go("library", "").unwrap();
    n.go("categories", "").unwrap();
    n.go("categories", "organizer:tags").unwrap();
    let v = n.view();
    assert_eq!((v.stack_depth, v.action), (4, "push"));
    assert_eq!(n.back(), Back::Popped);
    assert_eq!((n.route(), n.params()), ("categories", ""));
    n.go("categories", "rules:new").unwrap();
    n.go("categories", "rules:5").unwrap();
    let v = n.view();
    assert_eq!((v.stack_depth, v.action), (4, "replace"));
    n.go("categories", "organizer:statuses").unwrap();
    assert_eq!(n.view().stack_depth, 4, "a sibling page replaces");
    n.go("categories", "").unwrap();
    let v = n.view();
    assert_eq!((v.stack_depth, v.action), (3, "pop"));
    assert_eq!(n.back(), Back::Popped);
    assert_eq!(n.route(), "library");
    // the Categories page itself is not a page of a page: another route's params still replace
    n.go("game", "a").unwrap();
    n.go("game", "b").unwrap();
    assert_eq!((n.view().stack_depth, n.view().action), (3, "replace"));
}

#[test]
fn root_resets_the_stack() {
    let mut n = NavState::new();
    n.go("library", "").unwrap();
    n.go("game", "a").unwrap();
    n.go_root("home", "").unwrap();
    let v = n.view();
    assert_eq!((v.stack_depth, v.action, v.can_back), (1, "root", false));
}

#[test]
fn unknown_ids_are_refused_not_stored() {
    let mut n = NavState::new();
    assert_eq!(n.go("nope", ""), Err(NavError::UnknownRoute("nope".into())));
    assert_eq!(
        n.open_layer("toast", ""),
        Err(NavError::UnknownLayer("toast".into()))
    );
    assert_eq!(n.route(), "home");
    assert_eq!(n.top_layer(), None);
}

#[test]
fn unavailable_routes_are_refused_when_restricted() {
    let mut n = NavState::new();
    n.set_available(Some(["home", "library"].map(String::from)));
    assert!(n.go("library", "").is_ok());
    assert_eq!(
        n.go("stats", ""),
        Err(NavError::Unavailable("stats".into()))
    );
    n.set_available(None::<Vec<String>>);
    assert!(n.go("stats", "").is_ok());
}

#[test]
fn menus_are_exclusive_but_a_dialog_stacks_over_them() {
    let mut n = NavState::new();
    n.open_layer("context-menu", "a").unwrap();
    n.open_layer("main-menu", "").unwrap();
    assert!(!n.has_layer("context-menu"));
    n.open_layer("dialog", "stop").unwrap();
    assert_eq!(n.top_layer(), Some("dialog"));
    assert!(n.has_layer("main-menu"));
    assert!(n.close_named("dialog"));
    assert_eq!(n.top_layer(), Some("main-menu"));
}

#[test]
fn reopening_a_layer_moves_it_to_the_top_without_duplicating() {
    let mut n = NavState::new();
    n.open_layer("dialog", "a").unwrap();
    n.open_layer("osk", "").unwrap();
    n.open_layer("dialog", "b").unwrap();
    assert_eq!(n.view().layer, "dialog");
    assert_eq!(n.view().layer_params, "b");
    assert_eq!(n.close_layer().as_deref(), Some("dialog"));
    assert_eq!(n.top_layer(), Some("osk"));
    assert_eq!(n.close_layer().as_deref(), Some("osk"));
    assert_eq!(n.close_layer(), None);
}

#[test]
fn the_deepest_layer_stack_is_exactly_the_limit_and_it_never_overflows() {
    // the most layers that can be open at once: one menu with its sub-menu and the six
    // layers that are not menus. That is MAX_LAYERS, so `TooDeep` is a guard only.
    let mut n = NavState::new();
    n.set_available_layers::<Vec<String>>(None);
    for l in [
        "context-menu",
        "submenu",
        "add-to-category",
        "dialog",
        "picker",
        "osk",
        "text-entry",
        "filter",
    ] {
        n.open_layer(l, "").unwrap_or_else(|e| panic!("{l}: {e:?}"));
    }
    assert_eq!(n.view().layer, "filter");
    // any further layer is a menu: it replaces the open menus, the stack never grows
    for l in ["main-menu", "power", "pause"] {
        n.open_layer(l, "").unwrap();
    }
    assert!(n.close_all_layers().len() <= MAX_LAYERS);
    // and with every layer id, opened in any order twice over, the limit holds
    for round in 0..2 {
        let mut m = NavState::new();
        m.set_available_layers::<Vec<String>>(None);
        let mut ids: Vec<&str> = LAYERS.to_vec();
        if round == 1 {
            ids.reverse();
        }
        for l in &ids {
            let _ = m.open_layer(l, "");
            assert!(m.layers_len() <= MAX_LAYERS);
        }
    }
}

#[test]
fn depth_is_bounded() {
    let mut n = NavState::new();
    let mut ok = 0;
    for i in 0..100 {
        if n.go("game", &format!("g{i}")).is_ok() {
            ok += 1;
        }
        // replace happens for same route; use alternating routes to push
        let _ = n.go("details", &format!("d{i}"));
    }
    assert!(n.view().stack_depth as usize <= MAX_DEPTH);
    assert!(ok > 0);
    for _ in 0..20 {
        let _ = n.open_layer("osk", "");
        let _ = n.open_layer("picker", "");
    }
    assert!(n.view().layer != "none");
}

#[test]
fn a_remembered_game_is_found_again_where_it_moved_and_a_missing_one_clamps() {
    let mut n = NavState::new();
    n.remember("library", 2);
    n.remember_key("library", "all", "c", 2);
    // the list was re-sorted: c is now third from the end
    assert_eq!(
        n.resolve("library", "all", &["a", "b", "x", "y", "c", "z"]),
        4
    );
    assert_eq!(
        n.recall("library"),
        4,
        "the theme's Nav.recall sees the new place"
    );
    // c is gone: the remembered index (now 4) clamps to the shorter list
    assert_eq!(n.resolve("library", "all", &["a", "b"]), 1);
    assert_eq!(n.resolve("library", "all", &[]), 0);
    // another view of the same screen has its own place
    assert_eq!(
        n.resolve("library", "fav", &["q", "r"]),
        0,
        "nothing remembered there"
    );
    n.remember_key("library", "fav", "r", 1);
    assert_eq!(n.resolve("library", "fav", &["r", "q"]), 0);
    assert_eq!(
        n.resolve("library", "all", &["a", "b", "c"]),
        2,
        "c is found again"
    );
}

#[test]
fn remember_and_recall_default_to_zero_and_ignore_negatives() {
    let mut n = NavState::new();
    assert_eq!(n.recall("library"), 0);
    assert!(!n.has_memory("library"));
    n.remember("library", 17);
    n.remember("library", -1);
    assert_eq!(n.recall("library"), 17);
    assert!(n.has_memory("library"));
}

#[test]
fn state_survives_a_clone_as_after_a_theme_swap() {
    let mut n = NavState::new();
    n.go("library", "").unwrap();
    n.open_layer("context-menu", "a").unwrap();
    n.remember("library", 5);
    let again = n.clone();
    assert_eq!(again.view(), n.view());
    assert_eq!(again.recall("library"), 5);
}

/// P7 (E3-2b.1): the page and the focus count follow a move; the place left is kept while an exit plays.
#[test]
fn the_page_the_focus_count_and_the_exit_follow_a_move() {
    let mut n = NavState::new();
    let v = n.view();
    assert_eq!((v.page.as_str(), v.focus_gen), ("", 0));
    assert_eq!(v.leaving, Leaving::default());
    // no exit time: nothing is kept, but the focus count still moves
    n.go_page("home", "", "editor").unwrap();
    let v = n.view();
    assert_eq!(v.page, "editor");
    assert_eq!(v.focus_gen, 1);
    assert_eq!(v.leaving, Leaving::default());
    assert_eq!(n.leaving_now(), None);
    // with an exit time the old place is the exit
    n.set_leave_ms(200);
    n.go("library", "").unwrap();
    let v = n.view();
    assert_eq!(v.focus_gen, 2);
    assert_eq!(
        v.leaving,
        Leaving {
            route: "home".into(),
            params: String::new(),
            page: "editor".into()
        }
    );
    assert!(n.leaving_now().is_some());
    n.clear_leaving();
    assert_eq!(n.view().leaving, Leaving::default());
    assert_eq!(n.leaving_now(), None);
    // the same place again is no move
    let gen_before = n.view().focus_gen;
    n.go("library", "").unwrap();
    assert_eq!(n.view().focus_gen, gen_before);
}

/// Review of E3-2b.1: a layer coming or going makes the theme take its keys again; a root route keeps the page asked for.
#[test]
fn a_layer_moves_the_focus_count_and_a_root_keeps_its_page() {
    let mut n = NavState::new();
    let g = n.view().focus_gen;
    n.open_layer("main-menu", "").unwrap();
    assert_eq!(n.view().focus_gen, g + 1);
    assert!(n.close_layer().is_some());
    assert_eq!(n.view().focus_gen, g + 2);
    // nothing to close: no change
    assert!(n.close_layer().is_none());
    assert_eq!(n.view().focus_gen, g + 2);
    n.open_layer("main-menu", "").unwrap();
    assert!(matches!(n.back(), Back::LayerClosed(_)));
    assert_eq!(n.view().focus_gen, g + 4);
    n.go_root_page("home", "", "editor").unwrap();
    assert_eq!(n.view().page, "editor");
    n.go_root_page("library", "", "editor").unwrap();
    assert_eq!(n.view().page, "editor");
    n.go_root("library", "").unwrap();
    assert_eq!(n.view().page, "");
}
