use super::*;

fn f<'a>(key: &'a str, text: &'a str, state: &'a str, num: f64) -> Fact<'a> {
    Fact {
        key,
        text,
        state,
        num,
    }
}

/// The eight facts of a full profile, in display order.
fn eight() -> Vec<Fact<'static>> {
    vec![
        f("games", "128", "value", 128.0),
        f("installed", "23", "value", 23.0),
        f("playtime", "400 h", "value", 1_440_000.0),
        f("last-played", "yesterday", "value", 1.0),
        f("favourites", "5", "value", 5.0),
        f("week", "10 h", "value", 36_000.0),
        f("longest", "90 h", "value", 324_000.0),
        f("extra", "x", "value", 1.0),
    ]
}

// ---- the old chain of ternaries of `ProfileFacts`, kept here word for word

fn old_known(l: &[Fact], i: i64) -> bool {
    i >= 0
        && (i as usize) < l.len()
        && !l[i as usize].text.is_empty()
        && l[i as usize].state != "unknown"
        && l[i as usize].state != "loading"
}
fn old_shown(l: &[Fact], only: &str, i: i64) -> bool {
    old_known(l, i)
        && l[i as usize].key != "longest"
        && only != "none"
        && (only.is_empty() || only == "all" || l[i as usize].key == only)
}
fn old_at_most(l: &[Fact], i: i64) -> i64 {
    if !l.is_empty() {
        i.rem_euclid(l.len() as i64)
    } else {
        0
    }
}
fn old_next(l: &[Fact], only: &str, i: i64) -> i64 {
    let s = |k: i64| old_shown(l, only, old_at_most(l, i + k));
    let a = |k: i64| old_at_most(l, i + k);
    if s(1) {
        a(1)
    } else if s(2) {
        a(2)
    } else if s(3) {
        a(3)
    } else if s(4) {
        a(4)
    } else if s(5) {
        a(5)
    } else if s(6) {
        a(6)
    } else if s(7) {
        a(7)
    } else {
        i
    }
}
fn old_now(l: &[Fact], only: &str, at: i64) -> i64 {
    if old_shown(l, only, at) {
        at
    } else {
        old_next(l, only, at)
    }
}

/// Everything the theme read: the text index (None = ""), and `several`.
fn old_turn(l: &[Fact], only: &str, at: i64) -> (Option<usize>, bool) {
    let now = old_now(l, only, at);
    (
        old_shown(l, only, now).then_some(now as usize),
        old_next(l, only, now) != now,
    )
}

fn same_as_old(l: &[Fact]) {
    for only in [
        "", "all", "none", "games", "week", "longest", "playtime", "nothing",
    ] {
        for at in 0..l.len().max(1) + 3 {
            let (now, several) = old_turn(l, only, at as i64);
            assert_eq!(fact_now(l, only, at), now, "now: only={only:?} at={at}");
            assert_eq!(
                fact_several(l, only, at),
                several,
                "several: only={only:?} at={at}"
            );
            let n = old_now(l, only, at as i64);
            assert_eq!(
                fact_after(l, only, at) as i64,
                old_next(l, only, n),
                "after: only={only:?} at={at}"
            );
        }
    }
}

#[test]
fn the_turn_is_the_old_chain_for_eight_facts() {
    let l = eight();
    same_as_old(&l);
    // "longest" is skipped, so with every fact shown the sixth comes before the eighth
    assert_eq!(fact_now(&l, "", 6), Some(7));
    assert_eq!(fact_after(&l, "", 5), 7);
    assert_eq!(fact_after(&l, "", 7), 0);
}

#[test]
fn only_none_hides_all_and_empty_shows_all() {
    let l = eight();
    assert_eq!(fact_now(&l, "none", 0), None);
    assert!(!fact_several(&l, "none", 0));
    assert_eq!(fact_now(&l, "all", 0), Some(0));
    assert_eq!(fact_now(&l, "", 0), Some(0));
    assert!(fact_several(&l, "all", 0));
}

#[test]
fn one_key_shows_that_fact_alone() {
    let l = eight();
    assert_eq!(fact_now(&l, "week", 0), Some(5));
    assert!(!fact_several(&l, "week", 0));
    assert_eq!(fact_after(&l, "week", 0), 5);
    // "longest" is never shown, even when it is asked for
    assert_eq!(fact_now(&l, "longest", 0), None);
    same_as_old(&l);
}

#[test]
fn loading_unknown_and_empty_facts_are_skipped() {
    let l = vec![
        f("games", "", "value", 0.0),
        f("installed", "23", "unknown", 23.0),
        f("playtime", "400 h", "loading", 1.0),
        f("favourites", "5", "value", 5.0),
    ];
    assert_eq!(fact_now(&l, "", 0), Some(3));
    assert!(!fact_several(&l, "", 0));
    same_as_old(&l);
    let none = vec![
        f("games", "", "unknown", 0.0),
        f("installed", "", "loading", 0.0),
    ];
    assert_eq!(fact_now(&none, "", 0), None);
    same_as_old(&none);
}

#[test]
fn an_empty_list_shows_nothing() {
    let l: Vec<Fact> = vec![];
    assert_eq!(fact_now(&l, "", 0), None);
    assert!(!fact_several(&l, "", 0));
    assert_eq!(fact_after(&l, "", 0), 0);
    assert!(!fact_shown(&l, "", 0));
    same_as_old(&l);
}

#[test]
fn one_shown_fact_has_nothing_to_turn_to() {
    let l = vec![
        f("games", "128", "value", 128.0),
        f("longest", "9 h", "value", 1.0),
    ];
    assert_eq!(fact_now(&l, "", 0), Some(0));
    assert!(!fact_several(&l, "", 0));
    // the index in the list can be left behind by a shorter list: it is looked at modulo the length
    assert_eq!(fact_now(&l, "", 5), Some(0));
    same_as_old(&l);
    let one = vec![f("games", "1", "value", 1.0)];
    assert!(!fact_several(&one, "", 0));
    same_as_old(&one);
}

#[test]
fn nine_facts_are_looked_at_seven_ahead_like_the_old_chain() {
    let mut l = eight();
    l.push(f("tail", "t", "value", 1.0));
    same_as_old(&l);
    // only the first of nine is shown: from index 0 the chain finds nothing within seven, so the turn stays
    let mut sparse: Vec<Fact> = (0..9).map(|_| f("x", "", "unknown", 0.0)).collect();
    sparse[0] = f("games", "1", "value", 1.0);
    sparse[8] = f("tail", "t", "value", 1.0);
    same_as_old(&sparse);
}

#[test]
fn sums_and_words_look_at_eight_facts_only() {
    let mut l = eight();
    l.push(f("installed", "99", "value", 99.0));
    assert_eq!(fact_sum(&l, "installed"), 23.0);
    assert_eq!(fact_words(&l, "installed"), "23");
    // a fact that is loading or unknown counts for nothing
    l[1].state = "loading";
    assert_eq!(fact_sum(&l, "installed"), 0.0);
    assert_eq!(fact_words(&l, "installed"), "");
    // two of one key add up, as the old sum of eight terms did
    let two = vec![f("a", "1", "value", 1.5), f("a", "2", "value", 2.0)];
    assert_eq!(fact_sum(&two, "a"), 3.5);
    assert_eq!(fact_words(&two, "a"), "12");
}

#[test]
fn the_two_bars() {
    let b = bars(&eight());
    assert_eq!(b[0].key, "installed");
    assert_eq!(b[0].label, "Installed");
    assert_eq!(b[0].text, "23/128");
    assert!((b[0].progress - 23.0 / 128.0).abs() < 1e-7);
    assert_eq!(b[1].key, "week");
    assert_eq!(b[1].label, "This week");
    assert_eq!(b[1].text, "10 h/400 h");
    assert!((b[1].progress - 36_000.0 / 1_440_000.0).abs() < 1e-7);
    // nothing known: dashes and -1
    let c = bars(&[]);
    assert_eq!(c[0].progress, -1.0);
    assert_eq!(c[0].text, "\u{2014}");
    assert_eq!(c[1].progress, -1.0);
    assert_eq!(c[1].text, "\u{2014}");
    // a zero number is not a ratio
    let z = [
        f("installed", "0", "value", 0.0),
        f("games", "5", "value", 5.0),
    ];
    assert_eq!(bars(&z)[0].progress, -1.0);
    assert_eq!(bars(&z)[0].text, "0/5");
}

#[test]
fn a_games_bars() {
    let t = Totals::of(&eight());
    assert_eq!(t.longest, 324_000.0);
    assert_eq!(t.all, 1_440_000.0);
    assert_eq!(t.part(162_000.0), 0.5);
    assert_eq!(t.share(144_000.0), 0.1);
    assert_eq!(t.share_text(144_000.0), "10 %");
    assert_eq!(t.share_text(0.0), "\u{2014}");
    assert_eq!(t.part(0.0), -1.0);
    assert_eq!(t.part(-1.0), -1.0);
    // under a hundredth
    assert_eq!(t.share_text(1000.0), "< 1 %");
    // exactly a hundredth is "1 %"
    assert_eq!(t.share_text(14_400.0), "1 %");
    // rounds half up: 12.5 % is "13 %"
    assert_eq!(t.share_text(180_000.0), "13 %");
    // nothing known
    let n = Totals::of(&[]);
    assert_eq!(n.part(5.0), -1.0);
    assert_eq!(n.share_text(5.0), "\u{2014}");
}

#[test]
fn the_bubble_says_the_game_or_the_motto() {
    assert_eq!(says(Some("Hades"), "Hi"), "Playing: Hades");
    assert_eq!(says(None, "Hi"), "Hi");
    assert_eq!(says(None, ""), "");
}

#[test]
fn the_rows_of_the_first_slate() {
    let r = profile_rows(Some("Hades"), Some("Celeste"));
    assert_eq!(
        (
            r[0].id,
            r[0].label.as_str(),
            r[0].value.as_str(),
            r[0].enabled
        ),
        ("continue", "Back to the game", "Hades", true)
    );
    assert_eq!(
        (r[1].id, r[1].label.as_str(), r[1].enabled),
        ("profile", "Profile", true)
    );
    assert_eq!(
        (r[2].id, r[2].label.as_str(), r[2].enabled),
        ("avatar", "My avatar", true)
    );
    let r = profile_rows(None, Some("Celeste"));
    assert_eq!(
        (r[0].label.as_str(), r[0].value.as_str(), r[0].enabled),
        ("Continue", "Celeste", true)
    );
    let r = profile_rows(None, None);
    assert_eq!(
        (r[0].label.as_str(), r[0].value.as_str(), r[0].enabled),
        ("Continue", "", false)
    );
}

#[test]
fn continue_goes_back_or_plays_or_nothing() {
    assert_eq!(
        continue_with(Some("a"), Some("b")),
        Continue::Focus("a".into())
    );
    assert_eq!(continue_with(None, Some("b")), Continue::Launch("b".into()));
    assert_eq!(continue_with(None, None), Continue::Nothing);
}

#[test]
fn the_picker_finds_the_active_theme() {
    assert_eq!(active_theme_index(&[false, true, false]), 1);
    assert_eq!(active_theme_index(&[true]), 0);
    assert_eq!(active_theme_index(&[false, false]), 0);
    assert_eq!(active_theme_index(&[]), 0);
    assert!(is_active_message("nxe", "nxe", "error"));
    assert!(is_active_message("nxe", "nxe", "warning"));
    assert!(!is_active_message("nxe", "nxe", "info"));
    assert!(!is_active_message("nxe", "other", "error"));
}

#[test]
fn the_same_number_does_not_come_round_twice() {
    let l = vec![
        f("games", "16", "value", 16.0),
        f("installed", "16", "value", 16.0),
        f("playtime", "402 h", "value", 1_446_480.0),
    ];
    assert_eq!(fact_after(&l, "all", 0), 2);
    assert_eq!(fact_after(&l, "", 2), 0);
    // asked for by name it is shown
    assert_eq!(fact_now(&l, "installed", 0), Some(1));
    // while "games" is not known, "installed" has its turn
    let l = vec![
        f("games", "16", "loading", 16.0),
        f("installed", "16", "value", 16.0),
    ];
    assert_eq!(fact_now(&l, "", 0), Some(1));
}

#[test]
fn a_fact_is_said_in_words() {
    let line = |k: &str, t: &str, n: f64| {
        fact_line(&Fact {
            key: k,
            text: t,
            state: "value",
            num: n,
        })
    };
    assert_eq!(line("games", "16", 16.0), "16 games");
    assert_eq!(line("games", "1", 1.0), "1 game");
    assert_eq!(line("installed", "16", 16.0), "16 installed");
    assert_eq!(line("playtime", "402 h", 1_446_480.0), "402 h played");
    assert_eq!(line("last-played", "today", 1.0), "Played today");
    assert_eq!(line("favourites", "4", 4.0), "4 favourites");
    assert_eq!(line("favourites", "1", 1.0), "1 favourite");
    assert_eq!(line("favourites", "0", 0.0), "0 favourites");
    assert_eq!(line("week", "10 h", 36_000.0), "10 h this week");
    assert_eq!(line("extra", "x", 1.0), "x");
    assert_eq!(fact_line(&f("games", "16", "loading", 16.0)), "");
    assert_eq!(fact_line(&Fact::default()), "");
}

#[test]
fn the_card_lists_what_is_known_in_its_own_order() {
    let l = eight();
    let c: Vec<(&str, String, String)> = card(&l)
        .into_iter()
        .map(|c| (c.key, c.value, c.word))
        .collect();
    assert_eq!(
        c,
        [
            ("games", "128".to_string(), "games".to_string()),
            ("playtime", "400 h".to_string(), "played".to_string()),
            ("favourites", "5".to_string(), "favourites".to_string()),
        ]
    );
    let few = vec![
        f("favourites", "1", "value", 1.0),
        f("games", "2", "unknown", 2.0),
    ];
    assert_eq!(
        card(&few),
        [CardLine {
            key: "favourites",
            value: "1".into(),
            word: "favourite".into()
        }]
    );
    assert!(card(&[]).is_empty());
}
