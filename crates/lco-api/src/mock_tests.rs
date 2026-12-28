use super::*;

#[test]
fn cases_have_the_sizes_they_promise() {
    assert_eq!(games(Case::Normal, 42).len(), 42);
    assert_eq!(games(Case::Empty, 42).len(), 0);
    assert_eq!(games(Case::One, 42).len(), 1);
    assert_eq!(games(Case::Many, 42).len(), 5000);
}

#[test]
fn keys_are_unique_and_stable() {
    let a: Vec<_> = games(Case::Many, 0).into_iter().map(|g| g.key).collect();
    let set: std::collections::HashSet<_> = a.iter().collect();
    assert_eq!(set.len(), 5000);
    assert_eq!(key(3), key(3));
    assert!(key(0).starts_with("g1-") && key(0).len() == 19);
}

#[test]
fn every_mock_game_has_a_tile() {
    for g in games(Case::Normal, 42) {
        assert!(!crate::media::is_empty(&g.tile));
    }
}

#[test]
fn running_case_has_a_running_game_and_stop_action() {
    let (st, _, _) = state(Case::Running, 10);
    assert!(st.library.games[0].running);
    assert_eq!(st.session.running.len(), 1);
    assert_eq!(st.actions.game[0].id, "game.stop");
}

#[test]
fn hidden_case_keeps_hidden_games_out_of_the_view() {
    let (st, _, _) = state(Case::Hidden, 20);
    assert!(st.library.games.iter().all(|g| !g.hidden));
    assert!(st.library.hidden_count > 0);
}

#[test]
fn unknown_fields_case_has_every_core_field_id_in_every_state() {
    let (st, _, _) = state(Case::UnknownFields, 5);
    let f = &st.library.selected.fields;
    for id in lco_ext::manifest::CORE_FIELDS {
        assert!(f.iter().any(|x| x.key == *id), "core field {id} missing");
    }
    for s in ["value", "loading", "unknown"] {
        assert!(f.iter().any(|x| x.state == s), "no {s} field");
    }
}

#[test]
fn mock_badges_are_the_core_badge_set() {
    let gs = games(Case::Normal, 42);
    let core: Vec<&str> = [
        "running",
        "update",
        "new",
        "favourite",
        "completed",
        "achievements",
        "hidden",
        "not-installed",
    ]
    .to_vec();
    let mut seen = std::collections::HashSet::new();
    for g in &gs {
        for b in &g.badges {
            assert!(core.contains(&b.key.as_str()), "badge {}", b.key);
            seen.insert(b.key.clone());
        }
    }
    for k in [
        "favourite",
        "new",
        "completed",
        "achievements",
        "not-installed",
        "update",
    ] {
        assert!(seen.contains(k), "the mock never shows the {k} badge");
    }
}

#[test]
fn unknown_fields_case_has_every_state_and_no_fake_numbers() {
    let (st, _, _) = state(Case::UnknownFields, 5);
    let f = &st.library.selected.fields;
    for s in ["value", "loading", "unknown"] {
        assert!(f.iter().any(|x| x.state == s), "no {s} field");
    }
    let hltb = f.iter().find(|x| x.key == "hltb_plus").unwrap();
    assert_eq!(hltb.state, "unknown");
    assert!(f.iter().any(|x| x.overridden) && f.iter().any(|x| x.stale));
    assert!(st.library.selected.description.is_empty());
}

fn art_summary(case: Case) -> (usize, usize, usize, usize, usize, usize) {
    let gs = games(case, 42);
    (
        gs.iter().filter(|g| g.has_cover).count(),
        gs.iter().filter(|g| g.tile_generated).count(),
        gs.iter().filter(|g| !g.installed).count(),
        gs.iter().filter(|g| g.state == "updating").count(),
        gs.iter().filter(|g| g.hidden).count(),
        gs.iter().filter(|g| g.has_icon).count(),
    )
}

#[test]
fn normal_has_real_art_and_no_art_strips_it() {
    let (covers, generated, not_installed, updating, hidden, icons) = art_summary(Case::Normal);
    assert!(
        covers > 20 && icons > 0,
        "normal has {covers} covers, {icons} icons"
    );
    assert!(
        generated > 0 && generated < 20,
        "some games have no art: {generated}"
    );
    assert!(not_installed > 0 && updating > 0 && hidden > 0);
    // different shapes: tall, square and wide covers
    let aspects: Vec<f32> = (0..42)
        .map(|i| media_builder(Case::Normal, i).build(&key(i)).cover_aspect)
        .collect();
    for want in [0.667, 1.0, 1.78] {
        assert!(
            aspects.iter().any(|a| (a - want).abs() < 0.02),
            "no cover of aspect {want}: {aspects:?}"
        );
    }
    // a 1x1 placeholder is not a cover
    let i = 7;
    let m = media_builder(Case::Normal, i).build(&key(i));
    assert!(!m.has_cover && m.tile_generated);
    // a hero and a logo and the blur exist for some game, and a hero without a cover too
    let sets: Vec<_> = (0..42)
        .map(|i| media_builder(Case::Normal, i).build(&key(i)))
        .collect();
    assert!(
        sets.iter()
            .any(|m| m.has_hero && m.has_hero_blur && !crate::media::is_empty(&m.hero_blur))
    );
    assert!(sets.iter().any(|m| m.has_logo));
    assert!(
        sets.iter()
            .any(|m| m.has_hero && !m.has_cover && !m.tile_generated)
    );
    // NoArt: no game has any art, every tile is generated, nothing else differs in kind
    let none = art_summary(Case::NoArt);
    assert_eq!((none.0, none.1, none.5), (0, 42, 0));
    for i in 0..42 {
        let m = media_builder(Case::NoArt, i).build(&key(i));
        assert!(!m.has_cover && !m.has_hero && !m.has_logo && !m.has_icon && !m.has_hero_blur);
        assert!(!crate::media::is_empty(&m.tile));
    }
    let (st, _, _) = state(Case::NoArt, 42);
    assert!(!st.library.selected.media.has_hero && !st.library.selected.media.has_cover);
    let (st, _, _) = state(Case::Normal, 42);
    assert!(
        st.library.games.iter().all(|g| !g.hidden),
        "hidden games stay out of the list"
    );
    assert!(st.library.hidden_count > 0);
}

#[test]
fn the_cases_differ_where_the_spec_needs_them_to() {
    let rtl = |c| state(c, 12).0.lco.rtl;
    assert!(rtl(Case::Rtl));
    for c in [Case::Normal, Case::NoArt, Case::LongNames, Case::Empty] {
        assert!(!rtl(c), "{c:?} must not be right-to-left");
    }
    let names = |c| games(c, 12).into_iter().map(|g| g.name).collect::<Vec<_>>();
    assert_ne!(names(Case::Rtl), names(Case::Normal));
    assert_ne!(names(Case::LongNames), names(Case::Normal));
    assert_ne!(art_summary(Case::Normal), art_summary(Case::NoArt));
    let sel = |c| state(c, 12).0.library.selected.media.has_hero;
    assert!(sel(Case::Normal) && !sel(Case::NoArt));
}

#[test]
fn empty_case_has_no_selection() {
    let (st, _, _) = state(Case::Empty, 0);
    assert!(!st.library.has_selected);
    assert!(st.actions.game.is_empty());
}
