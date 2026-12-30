use super::*;

fn opt(index: u32, kind: u32, text: &str) -> StartOption {
    StartOption {
        index,
        kind,
        text: text.into(),
        ..Default::default()
    }
}

/// An option without words of its own: Steam's token, and Steam's words for it.
fn steams(index: u32, kind: u32, token: &str, text: &str) -> StartOption {
    StartOption {
        token: format!("#Steam_LaunchOption_{token}"),
        vr: matches!(kind, 5 | 13..=16),
        ..opt(index, kind, text)
    }
}

/// (label, note, sign) of every way.
fn said(options: &[StartOption], game: &str) -> Vec<(String, String, &'static str)> {
    ways(options, game)
        .into_iter()
        .map(|w| (w.label, w.note, w.sign))
        .collect()
}

fn one(o: StartOption, game: &str) -> (String, String, &'static str) {
    said(&[o], game).remove(0)
}

fn three(a: &str, b: &str, c: &'static str) -> (String, String, &'static str) {
    (a.into(), b.into(), c)
}

const HARBOR: &str = "Blue Harbor: First Light";

fn harbor() -> Vec<StartOption> {
    vec![
        steams(0, 1, "Game", "Play Blue Harbor: First Light"),
        steams(
            1,
            16,
            "openxr",
            "Launch Blue Harbor: First Light in OpenXR Mode",
        ),
    ]
}

#[test]
fn a_regular_and_a_vr_start_are_told_apart() {
    assert_eq!(
        said(&harbor(), HARBOR),
        [
            three("Play", "", "gamepad"),
            three("Play in VR", "OpenXR", "vr")
        ]
    );
    // two tiles: the label is enough
    let (w, tiles) = question(&harbor(), HARBOR);
    assert!(tiles);
    assert!(w.iter().all(|w| w.note.is_empty()));
    assert_eq!(w.iter().map(|w| w.index).collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn every_type_of_steam_has_words() {
    for (kind, label, note, sign) in [
        (0, "Play", "", "gamepad"),
        (1, "Play", "", "gamepad"),
        (2, "Play in safe mode", "", "shield"),
        (3, "Play multiplayer", "", "users"),
        (4, "Controller layout tool", "", "sliders"),
        (5, "Play in VR", "SteamVR", "vr"),
        (6, "Dedicated server", "", "globe"),
        (7, "Game editor", "", "edit"),
        (8, "Show the manual", "", "book"),
        (9, "Benchmark", "", "speed"),
        (10, "Play", "", "gamepad"),
        (12, "Play", "", "gamepad"),
        (13, "Play in VR", "Oculus", "vr"),
        (14, "SteamVR overlay", "", "vr"),
        (15, "Play in VR", "OSVR", "vr"),
        (16, "Play in VR", "OpenXR", "vr"),
    ] {
        let got = one(steams(0, kind, "x", "Steam's words"), "Hades");
        assert_eq!(got, three(label, note, sign), "type {kind}");
    }
    assert_eq!(
        one(steams(0, 0, "Application", "Launch Blender"), "Blender").0,
        "Start"
    );
    // a type that came later: what Steam says; without words its place
    assert_eq!(
        one(steams(0, 44, "New", "Launch it upside down"), "X").0,
        "Launch it upside down"
    );
    assert_eq!(one(steams(3, 44, "New", " "), "X").0, "Option 1");
}

#[test]
fn a_games_own_words_stay_without_the_name_that_is_over_them() {
    for (text, game, label) in [
        ("Ready or Not (DirectX 12)", "Ready or Not", "DirectX 12"),
        (
            "Where Winds Meet(DirectX11)",
            "Where Winds Meet",
            "DirectX11",
        ),
        (
            "Hades (Vulkan - Steam Deck)",
            "Hades",
            "Vulkan - Steam Deck",
        ),
        (
            "City Game Studio (fix sound)",
            "City Game Studio",
            "Fix sound",
        ),
        ("BioShock 2 Multiplayer", "BioShock 2", "Multiplayer"),
        ("Hades - Vulkan", "hades", "Vulkan"),
        (
            "Mafia: Definitive Edition Launcher",
            "Mafia: Definitive Edition",
            "Launcher",
        ),
        // nothing to take off
        (
            "Launch World Builder",
            "Command & Conquer 3",
            "Launch World Builder",
        ),
        (
            "SCP: Secret Laboratory and RESET ALL SETTINGS",
            "SCP: Secret Laboratory",
            "SCP: Secret Laboratory and RESET ALL SETTINGS",
        ),
        ("VRChatter", "VRChat", "VRChatter"),
        ("Hades (a) and (b)", "Hades", "Hades (a) and (b)"),
        ("Launch", "", "Launch"),
        ("\u{c9}t\u{e9} (beta)", "\u{c9}t", "\u{c9}t\u{e9} (beta)"),
    ] {
        assert_eq!(one(opt(0, 10, text), game).0, label, "{text}");
    }
    // only the game's name: the type says more
    assert_eq!(
        one(
            StartOption {
                vr: true,
                ..opt(1, 5, "DiRT Rally 2.0")
            },
            "DiRT Rally 2.0"
        ),
        three("Play in VR", "SteamVR", "vr")
    );
}

#[test]
fn a_tool_among_the_games_own_words_gets_its_sign() {
    for (text, sign) in [
        ("Safe Mode (game will run without mods)", "shield"),
        ("Launch Car Editor", "edit"),
        ("Launch World Builder", "edit"),
        ("Workshop Uploader", "edit"),
        ("Reset settings", "sliders"),
        ("Restore config defaults (this can fix issues)", "sliders"),
        ("Grand Theft Auto Online", "users"),
        ("View Support Information", "book"),
        ("DirectX 12", "gamepad"),
        // Steam says what is for a headset, never the words
        ("in Desktop (Non-VR) Mode", "gamepad"),
    ] {
        assert_eq!(one(opt(0, 0, text), "Game").2, sign, "{text}");
    }
    // a type of its own goes first, and so does the headset
    assert_eq!(one(opt(0, 6, "Server config"), "Game").2, "globe");
    let vr = StartOption {
        vr: true,
        ..opt(0, 10, "dx12 (settings)")
    };
    assert_eq!(one(vr, "Pavlov VR").2, "vr");
}

#[test]
fn two_of_the_same_words_are_numbered() {
    let l = [
        steams(0, 0, "Game", "Play X"),
        opt(1, 0, "Editor"),
        steams(2, 0, "Game", "Play X"),
    ];
    assert_eq!(
        said(&l, "X")
            .iter()
            .map(|w| (w.0.as_str(), w.1.as_str()))
            .collect::<Vec<_>>(),
        [("Play", "Option 1"), ("Editor", ""), ("Play", "Option 3")]
    );
    let vr = [
        steams(0, 5, "VR", ""),
        steams(1, 5, "VR", ""),
        steams(2, 13, "othervr", ""),
    ];
    assert_eq!(
        said(&vr, "X")
            .iter()
            .map(|w| w.1.as_str())
            .collect::<Vec<_>>(),
        ["SteamVR, option 1", "SteamVR, option 2", "Oculus"]
    );
    // tiles keep the note where the label is not enough
    let (w, tiles) = question(
        &[steams(0, 1, "Game", ""), vr[0].clone(), vr[2].clone()],
        "X",
    );
    assert!(tiles);
    assert_eq!(
        w.iter().map(|w| w.note.as_str()).collect::<Vec<_>>(),
        ["", "SteamVR", "Oculus"]
    );
}

#[test]
fn a_menu_says_as_little_as_tells_them_apart() {
    let words =
        |l: &[StartOption]| -> Vec<String> { plain_ways(l, "X").iter().map(Way::words).collect() };
    assert_eq!(words(&harbor()), ["Play", "Play in VR"]);
    let vr = [
        steams(0, 1, "Game", ""),
        steams(3, 5, "VR", ""),
        steams(4, 13, "othervr", ""),
    ];
    assert_eq!(
        words(&vr),
        ["Play", "Play in VR (SteamVR)", "Play in VR (Oculus)"]
    );
    // a capital letter tells nobody anything
    assert_eq!(
        words(&[opt(0, 0, "DirectX 11"), opt(1, 0, "directx 11")]),
        ["DirectX 11 (Option 1)", "directx 11 (Option 2)"]
    );
}

#[test]
fn many_or_long_starts_are_a_list() {
    let short = |n: u32| (0..n).map(|i| opt(i, 0, "Vulkan")).collect::<Vec<_>>();
    assert!(question(&short(4), "X").1);
    assert!(!question(&short(5), "X").1);
    let fits = |t: &[&str]| {
        let l: Vec<_> = t.iter().map(|t| opt(0, 0, t)).collect();
        question(&l, "Hades").1
    };
    // the games' own words, as Steam has them
    assert!(fits(&[
        "Hades (DirectX - Default)",
        "Hades (Vulkan)",
        "Hades (32-bit)",
        "Hades (Vulkan - Steam Deck)"
    ]));
    assert!(fits(&[
        "Play",
        "View Support Information",
        "Launch World Builder"
    ]));
    assert!(!fits(&[
        "Windows 64 Bit",
        "Restore config defaults (this can fix issues)"
    ]));
    assert!(!fits(&["Command & Conquer: Red Alert\u{2122} 2", "Yuri"]));
    // a word that does not fit in a line of a tile
    assert!(!fits(&["Donaudampfschifffahrt", "Play"]));
    // a list keeps every note
    let l = [
        steams(0, 16, "openxr", ""),
        opt(1, 0, "Restore config defaults (this can fix issues)"),
    ];
    let (w, tiles) = question(&l, "X");
    assert!(!tiles);
    assert_eq!(w[0].note, "OpenXR");
}

const APPS: &str = r##"{"v":1,"apps":{
    "1234560":{"start":-1,"options":[
        {"index":0,"type":1,"vr":false,"token":"#Steam_LaunchOption_Game","text":"Play Blue Harbor"},
        {"index":1.0,"type":16,"vr":true,"token":"#Steam_LaunchOption_openxr","text":"Launch Blue Harbor in OpenXR Mode"}]},
    "620":{"start":1,"options":[{"index":0,"text":"a"},{"index":1,"text":"b"}]},
    "7":{"start":0,"options":[{"index":0,"text":"alone"}]},
    "8":{"start":5,"options":[{"index":0,"text":"a"},{"index":1,"text":"b"}]}}}"##;

fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in files {
        std::fs::write(d.path().join(name), text).unwrap();
    }
    d
}

fn start_of(d: &Path, appid: u32) -> Option<Option<u32>> {
    known(d, appid).map(|s| s.start)
}

#[test]
fn what_the_plugin_knows_is_read() {
    let d = folder(&[(KNOWN_FILE, APPS)]);
    let s = known(d.path(), 1234560).unwrap();
    assert_eq!(s.start, None);
    assert_eq!(s.options[1].index, 1);
    assert_eq!((s.options[1].kind, s.options[1].vr), (16, true));
    assert_eq!(start_of(d.path(), 620), Some(Some(1)));
    // one way is nothing to choose from; a remembered one that is gone is none
    assert_eq!(known(d.path(), 7), None);
    assert_eq!(start_of(d.path(), 8), Some(None));
    assert_eq!(known(d.path(), 9), None);
    assert_eq!(known(folder(&[]).path(), 620), None);
    assert_eq!(known(folder(&[(KNOWN_FILE, "{oops")]).path(), 620), None);
}

#[test]
fn a_change_counts_at_once_and_none_gets_lost() {
    let d = folder(&[(KNOWN_FILE, APPS)]);
    let d = d.path();
    wish(d, 1234560, Some(1)).unwrap();
    assert_eq!(start_of(d, 1234560), Some(Some(1)));
    wish(d, 620, None).unwrap();
    assert_eq!(start_of(d, 620), Some(None));
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(d.join(name)).unwrap()).unwrap()
    };
    assert_eq!(
        read(WISH_FILE),
        serde_json::json!({"v":1,"apps":{"1234560":1,"620":-1}})
    );
    // the plugin works on it: it still counts, and a newer change takes it along
    let taken = format!("{WISH_FILE}.taken");
    std::fs::rename(d.join(WISH_FILE), d.join(&taken)).unwrap();
    assert_eq!(start_of(d, 620), Some(None));
    wish(d, 1234560, Some(0)).unwrap();
    assert_eq!(
        read(WISH_FILE),
        serde_json::json!({"v":1,"apps":{"1234560":0,"620":-1}})
    );
    assert_eq!(start_of(d, 1234560), Some(Some(0)), "the newer of the two");
    // Steam has it: the plugin's file says it from here on
    std::fs::remove_file(d.join(WISH_FILE)).unwrap();
    std::fs::remove_file(d.join(&taken)).unwrap();
    assert_eq!(start_of(d, 620), Some(Some(1)));
    // only our two files are ever written
    let mut names: Vec<_> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, [KNOWN_FILE]);
}

#[test]
fn a_first_change_makes_the_folder_and_a_broken_file_is_replaced() {
    let d = folder(&[]);
    let sub = dir(d.path());
    wish(&sub, 5, Some(2)).unwrap();
    assert_eq!(wishes(&sub), BTreeMap::from([("5".into(), 2)]));
    std::fs::write(sub.join(WISH_FILE), "{oops").unwrap();
    wish(&sub, 6, None).unwrap();
    assert_eq!(wishes(&sub), BTreeMap::from([("6".into(), -1)]));
}
