use super::*;

fn vol(pct: u32, muted: bool) -> Option<Level> {
    Some(Level { pct, muted })
}

#[test]
fn a_step_goes_to_the_next_mark_and_stays_in_range() {
    assert_eq!(stepped(60, 1), 65);
    assert_eq!(stepped(60, -1), 55);
    assert_eq!(stepped(63, 1), 65);
    assert_eq!(stepped(63, -1), 60);
    assert_eq!(stepped(100, 1), 100);
    assert_eq!(stepped(98, 1), 100);
    assert_eq!(stepped(0, -1), 0);
    assert_eq!(stepped(3, -1), 0);
    assert_eq!(stepped(60, 0), 60);
    // a value above the range comes back into it
    assert_eq!(stepped(140, -1), 95);
    assert_eq!(stepped(140, 1), 100);
}

#[test]
fn the_system_tab_has_what_is_known_volume_first() {
    assert!(system_rows(&State::default()).is_empty());
    let s = State {
        volume: vol(65, false),
        brightness: Some(80),
        game: GameSound::NoGame,
        ..State::default()
    };
    let r = system_rows(&s);
    assert_eq!(r.len(), 2);
    assert_eq!(
        (r[0].id, r[0].label.as_str(), r[0].hint.as_str()),
        (VOLUME, "Volume", "65 %")
    );
    assert!((r[0].level - 0.65).abs() < 1e-6 && r[0].enabled && r[0].switch);
    assert_eq!(
        (r[1].id, r[1].label.as_str(), r[1].hint.as_str()),
        (BRIGHTNESS, "Brightness", "80 %")
    );
    assert!((r[1].level - 0.8).abs() < 1e-6 && r[1].enabled && !r[1].switch);
    // one of the two alone
    let only = system_rows(&State {
        brightness: Some(40),
        ..State::default()
    });
    assert_eq!(only.len(), 1);
    assert_eq!(only[0].id, BRIGHTNESS);
}

#[test]
fn a_muted_volume_says_so_and_its_meter_is_empty() {
    let r = system_rows(&State {
        volume: vol(65, true),
        ..State::default()
    });
    assert_eq!(r[0].hint, "Muted");
    assert_eq!(r[0].level, 0.0);
    assert!(r[0].enabled);
}

#[test]
fn the_players_tab_has_the_game_volume_only_while_a_game_runs() {
    assert!(player_rows(&State::default()).is_empty());
    let silent = player_rows(&State {
        game: GameSound::Silent,
        ..State::default()
    });
    assert_eq!(silent.len(), 1);
    assert_eq!(
        (silent[0].id, silent[0].hint.as_str(), silent[0].enabled),
        (GAME_VOLUME, "No sound", false)
    );
    let on = player_rows(&State {
        game: GameSound::Level(40),
        ..State::default()
    });
    assert_eq!(
        (
            on[0].label.as_str(),
            on[0].hint.as_str(),
            on[0].enabled,
            on[0].switch
        ),
        ("Game volume", "40 %", true, false)
    );
    assert!((on[0].level - 0.4).abs() < 1e-6);
}

#[test]
fn a_nudge_changes_one_setting_and_says_what_to_tell_the_system() {
    let s = State {
        volume: vol(60, false),
        brightness: Some(50),
        game: GameSound::Level(100),
        ..State::default()
    };
    let (n, c) = nudge(&s, VOLUME, 1).unwrap();
    assert_eq!(n.volume, vol(65, false));
    assert_eq!(
        c,
        Change::Volume {
            pct: 65,
            wake: false
        }
    );
    assert_eq!((n.brightness, n.game), (s.brightness, s.game));
    let (n, c) = nudge(&s, BRIGHTNESS, -1).unwrap();
    assert_eq!((n.brightness, c), (Some(45), Change::Brightness(45)));
    let (n, c) = nudge(&s, GAME_VOLUME, -1).unwrap();
    assert_eq!((n.game, c), (GameSound::Level(95), Change::Game(95)));
    // at its end: nothing to do
    assert_eq!(nudge(&s, GAME_VOLUME, 1), None);
    // the brightness goes down to 0 (the lowest level that can be seen) and stops there
    let low = State {
        brightness: Some(5),
        ..s
    };
    assert_eq!(
        nudge(&low, BRIGHTNESS, -1).map(|(_, c)| c),
        Some(Change::Brightness(0))
    );
    assert_eq!(
        nudge(
            &State {
                brightness: Some(0),
                ..s
            },
            BRIGHTNESS,
            -1
        ),
        None
    );
    // a row that is not there, a game without sound, an id that is no hot row
    assert_eq!(nudge(&State::default(), VOLUME, 1), None);
    assert_eq!(
        nudge(
            &State {
                game: GameSound::Silent,
                ..s
            },
            GAME_VOLUME,
            1
        ),
        None
    );
    assert_eq!(nudge(&s, "nav.home", 1), None);
}

#[test]
fn a_step_up_wakes_a_muted_volume_a_step_down_does_not() {
    let s = State {
        volume: vol(100, true),
        ..State::default()
    };
    let (n, c) = nudge(&s, VOLUME, 1).unwrap();
    assert_eq!(n.volume, vol(100, false));
    assert_eq!(
        c,
        Change::Volume {
            pct: 100,
            wake: true
        }
    );
    let (n, c) = nudge(&s, VOLUME, -1).unwrap();
    assert_eq!(n.volume, vol(95, true));
    assert_eq!(
        c,
        Change::Volume {
            pct: 95,
            wake: false
        }
    );
}

#[test]
fn a_press_mutes_the_volume_and_nothing_else() {
    let s = State {
        volume: vol(60, false),
        brightness: Some(50),
        game: GameSound::Level(70),
        ..State::default()
    };
    let (n, c) = press(&s, VOLUME).unwrap();
    assert_eq!((n.volume, c), (vol(60, true), Change::Mute(true)));
    let (n, c) = press(&n, VOLUME).unwrap();
    assert_eq!((n.volume, c), (vol(60, false), Change::Mute(false)));
    assert_eq!(press(&s, BRIGHTNESS), None);
    assert_eq!(press(&s, GAME_VOLUME), None);
    assert_eq!(press(&State::default(), VOLUME), None);
    assert!(is_hot(VOLUME) && is_hot(BRIGHTNESS) && is_hot(GAME_VOLUME) && !is_hot("nav.settings"));
}

#[test]
fn wpctl_words_are_read_and_written() {
    assert_eq!(parse_wpctl("Volume: 0.65\n"), vol(65, false));
    assert_eq!(parse_wpctl("Volume: 0.40 [MUTED]\n"), vol(40, true));
    assert_eq!(parse_wpctl("Volume: 1.00"), vol(100, false));
    // above 100 % reads as 100
    assert_eq!(parse_wpctl("Volume: 1.50"), vol(100, false));
    assert_eq!(parse_wpctl(""), None);
    assert_eq!(parse_wpctl("Could not connect to PipeWire"), None);
    assert_eq!(parse_wpctl("Volume: loud"), None);
    assert_eq!(wpctl_get(), ["get-volume", SINK]);
    assert_eq!(wpctl_set(65), ["set-volume", "-l", "1.0", SINK, "0.65"]);
    assert_eq!(wpctl_set(250), ["set-volume", "-l", "1.0", SINK, "1.00"]);
    assert_eq!(wpctl_mute(true), ["set-mute", SINK, "1"]);
    assert_eq!(wpctl_mute(false), ["set-mute", SINK, "0"]);
}

const CLIENTS: &str = r#"[
 {"index": 7, "properties": {"application.process.id": "4242", "application.name": "game.exe"}},
 {"index": 9, "properties": {"application.process.id": "77", "application.name": "browser"}}
]"#;
const INPUTS: &str = r#"[
 {"index": 31, "client": "7", "mute": false,
  "volume": {"front-left": {"value": 32768, "value_percent": "50%"}, "front-right": {"value": 39322, "value_percent": "60%"}},
  "properties": {}},
 {"index": 32, "client": "9", "mute": false,
  "volume": {"front-left": {"value": 65536, "value_percent": "100%"}}, "properties": {}},
 {"index": 33, "client": "N/A", "mute": true,
  "volume": {"mono": {"value": 98304, "value_percent": "150%"}},
  "properties": {"application.process.id": "4243"}},
 {"index": 34, "client": "7", "mute": false, "properties": {}}
]"#;

#[test]
fn the_games_streams_are_found_with_their_volumes() {
    let s = parse_game_streams(CLIENTS, INPUTS, &[4242, 4243]);
    // 31 through its client (the loudest channel), 33 by its own process id (kept to 100), 34 has no volume to set
    assert_eq!(
        s,
        [
            GameStream {
                index: 31,
                pct: 60,
                native: Some(4242)
            },
            GameStream {
                index: 33,
                pct: 100,
                native: Some(4243)
            }
        ]
    );
    assert_eq!(game_sound(&s), GameSound::Level(100));
    assert_eq!(game_sound(&s[..1]), GameSound::Level(60));
    // nobody's streams, and what is not JSON
    assert!(parse_game_streams(CLIENTS, INPUTS, &[1]).is_empty());
    assert!(parse_game_streams("x", "y", &[4242]).is_empty());
    assert_eq!(game_sound(&[]), GameSound::Silent);
    assert_eq!(pactl_set(31, 45), ["set-sink-input-volume", "31", "45%"]);
    assert_eq!(pactl_set(31, 400), ["set-sink-input-volume", "31", "100%"]);
}

#[test]
fn the_brightness_of_several_screens_is_one_percent() {
    assert_eq!(brightness_percent(&[]), None);
    assert_eq!(brightness_percent(&[(10000, 10000)]), Some(100));
    assert_eq!(brightness_percent(&[(5000, 10000), (100, 100)]), Some(75));
    // a screen without a range is not counted
    assert_eq!(brightness_percent(&[(3, 0)]), None);
    assert_eq!(brightness_percent(&[(3, 0), (40, 100)]), Some(40));
    assert_eq!(brightness_value(50, 10000), 5000);
    assert_eq!(brightness_value(100, 255), 255);
    assert_eq!(brightness_value(0, 10000), 0);
    assert_eq!(brightness_value(5, 10), 1);
    assert_eq!(brightness_value(250, 10000), 10000);
    assert_eq!(percent_text(65), "65 %");
}

#[test]
fn a_hot_row_has_its_own_prompts() {
    assert_eq!(
        prompts(VOLUME).unwrap(),
        [
            ("a", "Mute"),
            ("dpad-h", "Adjust"),
            ("lb+rb", "Tab"),
            ("b", "Back")
        ]
    );
    assert_eq!(
        prompts(BRIGHTNESS).unwrap(),
        [("dpad-h", "Adjust"), ("lb+rb", "Tab"), ("b", "Back")]
    );
    assert_eq!(prompts(GAME_VOLUME), prompts(BRIGHTNESS));
    assert_eq!(prompts("nav.settings"), None);
    // the row that opens the menu is only pressed: nothing to adjust on it
    assert_eq!(
        prompts(LEVELS).unwrap(),
        [("a", "Select"), ("lb+rb", "Tab"), ("b", "Back")]
    );
}

fn both(muted: bool) -> State {
    State {
        volume: Some(Level { pct: 65, muted }),
        brightness: Some(80),
        ..State::default()
    }
}

#[test]
fn one_row_opens_the_menu_with_the_volume_and_the_brightness() {
    let s = both(false);
    let top = system_top(&s, true);
    assert_eq!(top.len(), 1);
    let r = &top[0];
    assert_eq!((r.id, r.label.as_str()), (LEVELS, "Volume and brightness"));
    // it has no value: the menu has them
    assert_eq!((r.hint.as_str(), r.level, r.switch), ("", 0.0, false));
    assert!(r.enabled && r.opens() && is_hot(r.id));
    assert_eq!(r.group(), MENU_GROUP);
    // a theme that cannot draw the menu keeps the two rows in the tab
    assert_eq!(system_top(&s, false), system_rows(&s));
    assert!(
        system_rows(&s)
            .iter()
            .all(|r| !r.opens() && r.group() == GROUP)
    );
    // a press on it changes nothing by itself, and there is no step
    assert_eq!(press(&s, LEVELS), None);
    assert_eq!(nudge(&s, LEVELS, 1), None);
}

#[test]
fn the_menu_row_is_named_after_what_it_has() {
    let s = both(false);
    let label = |s: &State| levels_row(s).map(|r| r.label);
    let volume = State {
        brightness: None,
        ..s
    };
    let brightness = State { volume: None, ..s };
    assert_eq!(label(&volume).as_deref(), Some("Volume"));
    assert_eq!(label(&brightness).as_deref(), Some("Brightness"));
    assert_eq!(label(&State::default()), None);
    assert!(system_top(&State::default(), true).is_empty());
}

#[test]
fn the_menu_has_prompts_without_the_tabs() {
    let a = |label| ("a", label);
    let rest = [("dpad-h", "Adjust"), ("b", "Back")];
    assert_eq!(
        menu_prompts(&both(false), VOLUME),
        [a("Mute"), rest[0], rest[1]]
    );
    assert_eq!(
        menu_prompts(&both(true), VOLUME),
        [a("Unmute"), rest[0], rest[1]]
    );
    assert_eq!(menu_prompts(&both(true), BRIGHTNESS), rest);
    // a menu of plain rows (the lengths of Save gameplay)
    assert_eq!(
        menu_prompts(&both(true), "share.save.30"),
        [a("Select"), ("b", "Back")]
    );
    // only the volume says that it is off
    let off: Vec<bool> = system_rows(&both(true)).iter().map(|r| r.off).collect();
    assert_eq!(off, [true, false]);
}

#[test]
fn an_overlay_has_a_row_while_it_is_in_the_running_game() {
    let with = |mangohud, presentmon| State {
        game: GameSound::Level(40),
        mangohud,
        presentmon,
        ..State::default()
    };
    // no game, no rows, whatever else is known
    assert!(
        player_rows(&State {
            game: GameSound::NoGame,
            ..with(Hud::Shown(true), Hud::Shown(true))
        })
        .is_empty()
    );
    let ids = |s: &State| player_rows(s).iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(ids(&with(Hud::Absent, Hud::Absent)), [GAME_VOLUME]);
    assert_eq!(
        ids(&with(Hud::Absent, Hud::Shown(false))),
        [GAME_VOLUME, PRESENTMON]
    );
    let r = player_rows(&with(Hud::Shown(true), Hud::Shown(false)));
    let seen: Vec<_> = r[1..]
        .iter()
        .map(|r| {
            (
                (r.id, r.label.as_str(), r.hint.as_str(), r.group()),
                (r.enabled, r.checked(false), r.switch, r.level),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (
                (MANGOHUD, "MangoHud", "Shown", TOGGLE_GROUP),
                (true, true, false, 0.0)
            ),
            (
                (PRESENTMON, "PresentMon", "Hidden", TOGGLE_GROUP),
                (true, false, false, 0.0)
            ),
        ]
    );
    // the check mark of a hot row is said in the small menu only, as before
    assert!(!r[0].checked(false) && !r[0].checked(true));
    for (why, hint) in [
        (Why::AtLaunch, "Fixed at launch"),
        (Why::NoFile, "No settings file"),
        (Why::Locked, "Settings locked"),
        (Why::Unsafe, "Needs an update"),
    ] {
        let r = &player_rows(&with(Hud::Fixed(why), Hud::Absent))[1];
        assert_eq!((r.hint.as_str(), r.enabled), (hint, false));
    }
}

#[test]
fn a_switches_an_overlay_and_nothing_else_does() {
    let s = State {
        game: GameSound::Level(40),
        mangohud: Hud::Shown(true),
        presentmon: Hud::Shown(false),
        ..State::default()
    };
    let (n, c) = press(&s, MANGOHUD).unwrap();
    assert_eq!(c, Change::Overlay(Overlay::MangoHud, false));
    assert_eq!(
        n,
        State {
            mangohud: Hud::Shown(false),
            ..s
        }
    );
    let (n, c) = press(&s, PRESENTMON).unwrap();
    assert_eq!(c, Change::Overlay(Overlay::PresentMon, true));
    assert_eq!(n.presentmon, Hud::Shown(true));
    // left and right change the tab there, and the prompts are the guide's usual ones
    assert_eq!(nudge(&s, MANGOHUD, 1), None);
    assert_eq!(prompts(MANGOHUD), None);
    assert_eq!(prompts(PRESENTMON), None);
    assert!(is_hot(MANGOHUD) && is_hot(PRESENTMON));
    for h in [Hud::Absent, Hud::Fixed(Why::NoFile)] {
        assert_eq!(press(&State { mangohud: h, ..s }, MANGOHUD), None);
    }
}

#[test]
fn what_presentmon_says_of_its_overlay() {
    for (out, is) in [
        (
            "game.exe[123]: overlay visible, top-left, scale auto, available\n",
            Hud::Shown(true),
        ),
        (
            "a, b [x]: y.exe[9]: overlay hidden, bottom-right, scale 1.50, available\n",
            Hud::Shown(false),
        ),
        // 0.3.0 says what the overlay shows as well
        (
            "vkcube[2802353]: overlay visible, top-left, scale auto, panels default, available\n",
            Hud::Shown(true),
        ),
        (
            "vkcube[969171]: overlay hidden, top-left, scale auto, not available (PRESENTMON_OVERLAY=off or not loaded)\n",
            Hud::Absent,
        ),
        ("no process with the PresentMon layer\n", Hud::Absent),
        ("", Hud::Absent),
    ] {
        assert_eq!(parse_presentmon(out), is, "{out}");
    }
    assert_eq!(
        presentmon_args(7, Some(true)),
        ["overlay", "show", "--process_id", "7"]
    );
    assert_eq!(presentmon_args(7, Some(false))[1], "hide");
    assert_eq!(presentmon_args(7, None)[1], "status");
}
