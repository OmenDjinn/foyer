use super::*;

/// The zones of 7.1 for organizing (6.0 table, rule 4): every one has a hint set, a key has
/// one label per zone, and LB/RB are "Pane" only on the pane level of the filter panel.
#[test]
fn hints_of_the_organizing_zones() {
    let g = GameFacts::default();
    for (route, layer, zone, want) in [
        (
            "library",
            "filter",
            "filter-oneof",
            vec!["a", "b", "x", "select", "lb+rb"],
        ),
        (
            "library",
            "filter",
            "filter-sections",
            vec!["a", "b", "x", "select", "lb+rb"],
        ),
        (
            "library",
            "filter",
            "presets",
            vec!["a", "b", "x", "y", "select", "lb+rb"],
        ),
        (
            "library",
            "filter",
            "filter-values",
            vec!["a", "b", "x", "y", "select"],
        ),
        (
            "library",
            "filter",
            "filter-range",
            vec!["a", "b", "x", "select"],
        ),
        (
            "categories",
            "",
            "manage-list",
            vec!["a", "b", "start", "x", "guide"],
        ),
        (
            "categories",
            "",
            "rule-tree",
            vec!["a", "b", "start", "guide"],
        ),
    ] {
        let v = hints_for(route, layer, zone, g.clone());
        let glyphs: Vec<&str> = v.iter().map(|h| h.glyph.as_str()).collect();
        assert_eq!(glyphs, want, "{route} {layer} {zone}");
    }
    let v = hints_for("categories", "", "manage-list", g);
    assert_eq!(v[3].label, "Rename");
}

/// The blade strip (zone `blades`, phase 6a): the same four prompts on every page it is on,
/// A and B first; a layer open over it keeps the layer's own prompts.
#[test]
fn the_blade_strip_has_its_own_prompts() {
    let want = vec![
        "a=Open".to_string(),
        "b=Back".to_string(),
        "dpad-h=Switch".to_string(),
        "guide=Main menu".to_string(),
    ];
    for route in ["home", "library", "hidden", "categories", "settings"] {
        for layer in ["none", ""] {
            let v = hints_for(route, layer, "blades", GameFacts::plain());
            assert_eq!(labels(&v), want, "{route} {layer:?}");
        }
    }
    let menu = hints_for("home", "main-menu", "blades", GameFacts::plain());
    assert_eq!(labels(&menu), vec!["a=Select", "b=Close"]);
    // the zone is one the theme checker knows, so a look that writes it is not warned
    assert!(lco_themes::analyze::KNOWN_ZONES.contains(&"blades"));
}

fn labels(v: &[Hint]) -> Vec<String> {
    v.iter()
        .map(|h| format!("{}={}", h.glyph, h.label))
        .collect()
}

#[test]
fn the_theme_page_offers_y_only_when_the_theme_has_variants() {
    // R2T-7: the Y key of the theme page has a prompt, and only when it does something
    let with = GameFacts {
        variants: true,
        ..GameFacts::plain()
    };
    let on = hints_for("theme-picker", "none", "list", with.clone());
    assert!(
        labels(&on).contains(&"y=Variant".to_string()),
        "{:?}",
        labels(&on)
    );
    let off = hints_for("theme-picker", "none", "list", GameFacts::plain());
    assert!(off.iter().all(|h| h.glyph != "y"), "{:?}", labels(&off));
    let other = hints_for("settings", "none", "list", with);
    assert!(other.iter().all(|h| h.glyph != "y"));
}

#[test]
fn a_one_zero_theme_gets_the_shoulder_pair_as_two_hints() {
    let v = hints_for("library", "none", "grid", GameFacts::plain());
    assert!(v.iter().any(|h| h.glyph == "lb+rb"));
    for api in ["1.0", "0.9"] {
        let o = for_api(v.clone(), api);
        assert!(o.iter().all(|h| h.glyph != "lb+rb"), "{api}");
        let tab: Vec<&str> = o
            .iter()
            .filter(|h| h.label == "Tab")
            .map(|h| h.glyph.as_str())
            .collect();
        assert_eq!(tab, ["lb", "rb"], "{api}");
        assert_eq!(o.len(), v.len() + 1);
    }
    for api in ["1.1", "1.2", "2.0", "", "x"] {
        assert_eq!(labels(&for_api(v.clone(), api)), labels(&v), "{api}");
    }
}

#[test]
fn the_top_layer_decides_the_hints() {
    let v = hints_for("library", "osk", "grid", GameFacts::plain());
    assert_eq!(
        labels(&v),
        ["a=Type", "x=Backspace", "y=Space", "start=Done", "b=Cancel"]
    );
    assert_eq!(
        hints_for("home", "dialog", "", GameFacts::default()).len(),
        2
    );
}

#[test]
fn start_is_the_context_menu_and_guide_the_main_menu_never_both_menu() {
    let v = hints_for("home", "none", "shelf", GameFacts::plain());
    assert!(v.iter().any(|h| h.glyph == "start" && h.label == "Menu"));
    assert!(
        v.iter()
            .any(|h| h.glyph == "guide" && h.label == "Main menu")
    );
}

#[test]
fn a_says_what_the_first_game_action_does() {
    // a running game we can stop: A opens the Stop question
    let running = GameFacts {
        running: true,
        a_label: "Stop".into(),
        a_enabled: true,
        ..GameFacts::plain()
    };
    let a = &hints_for("game", "none", "buttons", running)[0];
    assert_eq!((a.label.as_str(), a.enabled), ("Stop", true));
    // started by Steam: nothing to do, and it says why
    let steam = GameFacts {
        running: true,
        a_label: "Running in Steam".into(),
        a_enabled: false,
        ..GameFacts::plain()
    };
    let a = &hints_for("game", "none", "buttons", steam)[0];
    assert_eq!((a.label.as_str(), a.enabled), ("Running in Steam", false));
    // without a registry label the flags decide, never "Resume"
    let flags = GameFacts {
        running: true,
        ..GameFacts::plain()
    };
    assert_eq!(hints_for("game", "none", "", flags)[0].label, "Stop");
    assert_eq!(
        hints_for("game", "none", "", GameFacts::plain())[0].label,
        "Play"
    );
}

#[test]
fn a_on_home_opens_and_on_the_game_page_follows_the_focused_button() {
    let p = GameFacts::plain();
    assert_eq!(
        hints_for("home", "none", "shelf", p.clone())[0].label,
        "Open"
    );
    for (zone, want) in [
        ("buttons", "Play"),
        ("details", "Details"),
        ("gear", "Properties"),
        ("more", "More"),
    ] {
        let v = hints_for("game", "none", zone, p.clone());
        assert_eq!(v[0].label, want, "{zone}");
    }
}

#[test]
fn theme_picker_and_extensions_have_their_own_prompts() {
    let t = hints_for("theme-picker", "none", "list", GameFacts::default());
    assert_eq!(
        labels(&t),
        ["a=Apply", "b=Back", "x=Params", "lb+rb=Palette"]
    );
    let e = hints_for("extensions", "none", "list", GameFacts::default());
    assert!(e.iter().any(|h| h.glyph == "select" && h.label == "Rescan"));
}

#[test]
fn labels_follow_the_state_and_dead_keys_have_no_prompt() {
    let fav = GameFacts {
        favourite: true,
        ..GameFacts::plain()
    };
    let x = |g| {
        hints_for("game", "none", "", g)
            .into_iter()
            .find(|h| h.glyph == "x")
            .unwrap()
            .label
    };
    assert_eq!(x(fav), "Unfavourite");
    assert_eq!(x(GameFacts::plain()), "Favourite");
    // a not-installed game cannot be played: the Play prompt is disabled
    let gone = GameFacts {
        installed: false,
        ..GameFacts::plain()
    };
    assert!(!hints_for("game", "none", "", gone)[0].enabled);
    // Select opens the filter panel on the library, not in the Hidden view (6.0)
    let lib = hints_for("library", "none", "grid", GameFacts::plain());
    assert!(
        lib.iter()
            .any(|h| h.glyph == "select" && h.label == "Filter"),
        "{:?}",
        labels(&lib)
    );
    let hidden = hints_for("hidden", "none", "grid", GameFacts::plain());
    assert!(!hidden.iter().any(|h| h.glyph == "select"));
    // Select is shown where it works: details on the game page
    assert!(
        hints_for("game", "none", "", GameFacts::plain())
            .iter()
            .any(|h| h.glyph == "select" && h.label == "Details")
    );
}

#[test]
fn every_page_but_home_has_a_back_prompt_and_a_and_b_come_first_on_the_library() {
    for r in super::super::nav::ROUTES {
        if *r == "home" {
            continue;
        }
        for zone in ["", "grid", "tabs"] {
            let v = hints_for(r, "none", zone, GameFacts::plain());
            assert!(
                v.iter().any(|h| h.glyph == "b" && h.label == "Back"),
                "{r}/{zone}: {:?}",
                labels(&v)
            );
        }
    }
    let lib = hints_for("library", "none", "grid", GameFacts::plain());
    assert_eq!(&labels(&lib)[..2], ["a=Open", "b=Back"]);
    // the shoulder pair is one hint
    assert_eq!(lib.iter().filter(|h| h.label == "Tab").count(), 1);
}

#[test]
fn every_route_gets_a_back_or_select_prompt() {
    for r in super::super::nav::ROUTES {
        assert!(
            !hints_for(r, "none", "", GameFacts::default()).is_empty(),
            "{r}"
        );
    }
}
