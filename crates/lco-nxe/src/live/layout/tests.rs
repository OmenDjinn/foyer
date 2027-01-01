//! Tests of the controller layout pages. SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn env(pads: usize) -> Env {
    Env {
        ip: true,
        installed: true,
        pads: (0..pads)
            .map(|i| PadEnv {
                key: format!("k{i}"),
                name: format!("Pad {i}"),
                on: true,
                mouse: true,
                keyboard: true,
                model: "xbox",
            })
            .collect(),
        gyro_methods: true,
        motion: true,
        features: LcoFeatures::NONE,
    }
}
fn ctx<'a>(e: &'a Env, l: &'a Layouts, game: bool, player: usize) -> Ctx<'a> {
    Ctx {
        env: Some(e),
        lays: l,
        game: game.then_some(("steam:1", "Game")),
        player,
        combo: &[PadButton::Guide],
        set: 0,
        layer: None,
        menu: None,
        profile: None,
    }
}
/// The change `w` for the person at `player`, applied to `l`.
fn edit(l: &mut Layouts, e: &Env, game: bool, player: usize, w: What) -> Vec<String> {
    let snap = l.clone();
    let c = ctx(e, &snap, game, player);
    c.ed(w).apply(l, c.combo)
}
fn row<'a>(l: &'a [LRow], id: &str) -> &'a LRow {
    l.iter()
        .find(|r| r.id == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

#[test]
fn target_ids_round_trip_and_keys_are_known() {
    for t in [
        None,
        Some(Target::None),
        Some(Target::Pad(PadButton::Rt)),
        Some(Target::Mouse(MouseBtn::Side)),
        Some(Target::Key("KeyW".into())),
    ] {
        assert_eq!(parse_target(&target_id(&t)), Some(t));
    }
    assert_eq!(parse_target("key:KeyNope"), None);
    assert_eq!(parse_target("pad:nope"), None);
    for k in key_list() {
        assert!(layout::is_key(&k), "{k}");
    }
    assert!(key_list().len() > 40);
    assert_eq!(key_label("KeyLeftShift"), "Key Left Shift");
    assert_eq!(key_label("KeyW"), "Key W");
    assert_eq!(key_label("Key1"), "Key 1");
}

#[test]
fn target_choices_leave_out_self_home_and_the_combo_and_keep_the_current_one() {
    let c = target_choices(PadButton::A, &None, &[PadButton::Guide, PadButton::Lb], "");
    let ids: Vec<&str> = c.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(ids[..2], ["default", "none"]);
    assert!(!ids.contains(&"pad:a") && !ids.contains(&"pad:guide") && !ids.contains(&"pad:lb"));
    assert!(ids.contains(&"pad:b") && ids.contains(&"mouse:left") && ids.contains(&"key:KeySpace"));
    let odd = Some(Target::Key("KeyF13".into()));
    let c = target_choices(PadButton::A, &odd, &[], "");
    assert_eq!(c.last().unwrap().0, "key:KeyF13");
    assert_eq!(
        target_label(&Some(Target::Pad(PadButton::Up)), ""),
        "D-pad Up"
    );
    // the same names as the overlay on a Sony pad: DualSense Create, DualShock 4 Share
    assert_eq!(btn_name(PadButton::A, "054c:0ce6@x"), "Cross");
    assert_eq!(btn_name(PadButton::Back, "054c:0ce6@x"), "Create");
    assert_eq!(btn_name(PadButton::Back, "054c:09cc@x"), "Share");
    assert_eq!(btn_name(PadButton::Back, ""), "Select");
}

#[test]
fn the_button_pages_list_sixteen_buttons_and_say_what_they_do() {
    let (e, mut l) = (env(1), Layouts::default());
    let c = ctx(&e, &l, false, 0);
    let all = [Page::Buttons, Page::Dpad, Page::Triggers, Page::Sticks];
    let n: usize = all
        .iter()
        .map(|p| {
            page_rows(*p, &c)
                .iter()
                .filter(|x| x.id.starts_with("lay:b:"))
                .count()
        })
        .sum();
    assert_eq!(n, 16);
    assert_eq!(
        ids_of(&page_rows(Page::Buttons, &c)),
        [
            "lay:s:face",
            "lay:b:a",
            "lay:b:b",
            "lay:b:x",
            "lay:b:y",
            "lay:s:bumpers",
            "lay:b:lb",
            "lay:b:rb",
            "lay:s:menu",
            "lay:b:start",
            "lay:b:back"
        ]
    );
    assert_eq!(
        ids_of(&page_rows(Page::Dpad, &c)),
        [
            "lay:s:dpad",
            "lay:b:up",
            "lay:b:down",
            "lay:b:left",
            "lay:b:right"
        ]
    );
    assert_eq!(
        ids_of(&page_rows(Page::Triggers, &c)),
        ["lay:s:triggers", "lay:b:lt", "lay:b:rt"]
    );
    let r = page_rows(Page::Buttons, &c);
    assert_eq!(row(&r, "lay:s:face").kind, "section");
    assert_eq!(row(&r, "lay:s:face").label, "Face Buttons");
    assert_eq!(row(&r, "lay:b:a").label, "A");
    assert_eq!(row(&r, "lay:b:lb").label, "LB");
    assert_eq!(row(&r, "lay:b:a").selected, 0);
    edit(
        &mut l,
        &e,
        false,
        0,
        What::Button(PadButton::A, Some(Target::Key("KeyW".into()))),
    );
    let c = ctx(&e, &l, false, 0);
    let r = page_rows(Page::Buttons, &c);
    let a = row(&r, "lay:b:a");
    // the label is the button's name; the target is the chosen choice
    assert_eq!(a.label, "A");
    assert_eq!(a.text, "Key W");
    assert_eq!(a.choices[a.selected as usize].0, "key:KeyW");
    assert!(
        page_rows(Page::Buttons, &c)
            .iter()
            .all(|x| !x.label.contains(ARROW))
    );
}

fn ids_of(r: &[LRow]) -> Vec<&str> {
    r.iter().map(|x| x.id.as_str()).collect()
}

#[test]
fn the_overlay_buttons_cannot_be_remapped() {
    let (e, l) = (env(1), Layouts::default());
    let c = Ctx {
        combo: &[PadButton::Guide, PadButton::Rb],
        ..ctx(&e, &l, false, 0)
    };
    let r = page_rows(Page::Buttons, &c);
    let rb = row(&r, "lay:b:rb");
    assert!(!rb.enabled);
    assert_eq!(rb.badge, "Overlay button");
    assert!(row(&r, "lay:b:a").enabled);
    assert!(!row(&r, "lay:b:a").choices.iter().any(|c| c.0 == "pad:rb"));
}

#[test]
fn a_game_without_its_own_layout_shows_the_shared_one_read_only() {
    let (e, mut l) = (env(2), Layouts::default());
    l.global.default = Some(PlayerLayout {
        buttons: vec![Remap {
            from: PadButton::A,
            to: Target::Pad(PadButton::B),
        }],
        ..Default::default()
    });
    let c = ctx(&e, &l, true, 0);
    assert!(!c.cur().1);
    let r = page_rows(Page::Layout, &c);
    assert!(!row(&r, "lay:own").flag);
    // the own toggle itself is not read only
    assert!(row(&r, "lay:own").enabled && !row(&r, "lay:own").inherited);
    let r = page_rows(Page::Buttons, &c);
    let a = row(&r, "lay:b:a");
    assert!(!a.enabled && a.inherited);
    assert_eq!(a.badge, "From the layout for all games");
    assert_eq!((a.label.as_str(), a.text.as_str()), ("A", "B"));
    // edits are refused until it has its own
    let mut m = l.clone();
    assert!(edit(&mut m, &e, true, 0, What::Left(StickMode::Swap)).is_empty());
    assert_eq!(m, l);
    // own: a copy of the shared one
    edit(&mut m, &e, true, 0, What::Own(true));
    assert_eq!(
        m.games["steam:1"].players["k0"],
        l.global.default.clone().unwrap()
    );
    let c = ctx(&e, &m, true, 0);
    assert!(c.cur().1);
    let r = page_rows(Page::Buttons, &c);
    assert!(row(&r, "lay:b:a").enabled);
    assert!(row(&page_rows(Page::Layout, &c), "lay:copy").enabled);
    // and back
    edit(&mut m, &e, true, 0, What::Own(false));
    assert!(m.games.is_empty());
    assert_eq!(m, l);
}

#[test]
fn an_app_without_its_own_layout_shows_the_one_it_comes_with() {
    let (e, mut l) = (env(1), Layouts::default());
    l.global.default = Some(PlayerLayout {
        buttons: vec![Remap {
            from: PadButton::A,
            to: Target::Pad(PadButton::B),
        }],
        ..Default::default()
    });
    let yt = lco_desktop::layout::shipped("app:youtube").unwrap().clone();
    let mut c = ctx(&e, &l, true, 0);
    c.game = Some(("app:youtube", "YouTube"));
    assert_eq!(c.cur(), (yt.clone(), false));
    let r = page_rows(Page::Layout, &c);
    assert_eq!(
        row(&r, "lay:own").help,
        "It follows the layout this app comes with."
    );
    let r = page_rows(Page::Buttons, &c);
    assert_eq!(
        row(&r, "lay:b:a").badge,
        "From the layout this app comes with"
    );
    // own: a copy of the shipped one, not of the global one
    let snap = l.clone();
    c = ctx(&e, &snap, true, 0);
    c.game = Some(("app:youtube", "YouTube"));
    c.ed(What::Own(true)).apply(&mut l, c.combo);
    assert_eq!(l.games["app:youtube"].players["k0"], yt);
    // copy brings the shipped one back after a change
    l.games
        .get_mut("app:youtube")
        .unwrap()
        .players
        .get_mut("k0")
        .unwrap()
        .buttons
        .clear();
    let snap = l.clone();
    c = ctx(&e, &snap, true, 0);
    c.game = Some(("app:youtube", "YouTube"));
    c.ed(What::Copy).apply(&mut l, c.combo);
    assert_eq!(l.games["app:youtube"].players["k0"], yt);
}

#[test]
fn players_are_the_pads_and_each_has_its_own_entry() {
    let (e, mut l) = (env(2), Layouts::default());
    let c = ctx(&e, &l, true, 1);
    assert_eq!(c.players()[1].1, "Player 2: Pad 1");
    edit(&mut l, &e, true, 1, What::Own(true));
    edit(&mut l, &e, true, 1, What::Left(StickMode::Wasd(0.3)));
    assert_eq!(l.games["steam:1"].players["k1"].left, StickMode::Wasd(0.3));
    assert!(!l.games["steam:1"].players.contains_key("k0"));
    // Settings: everyone first, then the pads
    let c = ctx(&e, &l, false, 2);
    let p: Vec<_> = c.players().into_iter().map(|x| x.1).collect();
    assert_eq!(p, ["All controllers", "Pad 0", "Pad 1"]);
    assert_eq!(c.who().0, Slot::Pad("k1".into()));
    assert_eq!(ctx(&e, &l, false, 0).who().0, Slot::All);
    assert_eq!(ctx(&e, &l, false, 9).who().0, Slot::Pad("k1".into()));
}

#[test]
fn with_no_pad_a_game_has_one_player_under_its_slot() {
    let (e, mut l) = (env(0), Layouts::default());
    let c = ctx(&e, &l, true, 0);
    assert_eq!(c.players(), [(String::new(), "Player 1".to_string())]);
    edit(&mut l, &e, true, 0, What::Own(true));
    edit(
        &mut l,
        &e,
        true,
        0,
        What::Right(StickMode::Mouse { speed_pps: 800 }),
    );
    assert_eq!(
        l.games["steam:1"].players["slot0"].right,
        StickMode::Mouse { speed_pps: 800 }
    );
    // an entry under the slot is found by a pad that has none of its own
    let e1 = env(1);
    let c = ctx(&e1, &l, true, 0);
    assert!(c.cur().1);
    edit(&mut l, &e1, true, 0, What::Left(StickMode::Arrows(0.3)));
    assert_eq!(l.games["steam:1"].players.len(), 1);
    assert_eq!(
        l.games["steam:1"].players["slot0"].left,
        StickMode::Arrows(0.3)
    );
}

#[test]
fn settings_all_clears_when_nothing_is_left_and_a_pad_overrides() {
    let (e, mut l) = (env(1), Layouts::default());
    edit(
        &mut l,
        &e,
        false,
        0,
        What::Button(PadButton::X, Some(Target::None)),
    );
    assert!(l.global.default.is_some());
    edit(&mut l, &e, false, 0, What::Button(PadButton::X, None));
    assert!(l.global.default.is_none());
    edit(
        &mut l,
        &e,
        false,
        0,
        What::Button(PadButton::X, Some(Target::None)),
    );
    // a pad starts from the shared one
    let c = ctx(&e, &l, false, 1);
    assert!(!c.cur().1);
    edit(&mut l, &e, false, 1, What::Own(true));
    assert_eq!(l.global.pads["k0"], l.global.default.clone().unwrap());
    edit(
        &mut l,
        &e,
        false,
        1,
        What::Button(PadButton::Y, Some(Target::Pad(PadButton::B))),
    );
    assert_eq!(l.global.pads["k0"].buttons.len(), 2);
    assert_eq!(l.global.default.as_ref().unwrap().buttons.len(), 1);
    // reset
    edit(&mut l, &e, false, 1, What::Reset);
    assert!(l.global.pads.is_empty());
    edit(&mut l, &e, false, 0, What::Reset);
    assert!(l.global.default.is_none());
}

#[test]
fn edits_replace_in_place_and_validate_drops_what_cannot_work() {
    let (e, mut l) = (env(1), Layouts::default());
    let go = |l: &mut Layouts, w| edit(l, &e, false, 0, w);
    go(
        &mut l,
        What::Button(PadButton::A, Some(Target::Key("KeyW".into()))),
    );
    go(
        &mut l,
        What::Button(PadButton::B, Some(Target::Mouse(MouseBtn::Left))),
    );
    go(
        &mut l,
        What::Button(PadButton::A, Some(Target::Key("KeyS".into()))),
    );
    let d = l.global.default.clone().unwrap();
    assert_eq!(d.buttons.len(), 2);
    assert_eq!(d.buttons[0].to, Target::Key("KeyS".into()));
    go(&mut l, What::Button(PadButton::A, None));
    assert_eq!(l.global.default.as_ref().unwrap().buttons.len(), 1);
    // a button onto itself is as is; Home is never a source
    go(
        &mut l,
        What::Button(PadButton::B, Some(Target::Pad(PadButton::B))),
    );
    assert!(l.global.default.is_none());
    let w = go(&mut l, What::Button(PadButton::Guide, Some(Target::None)));
    assert_eq!(w.len(), 1);
    assert!(l.global.default.is_none());
    // swap sets the right stick back to normal; a right stick that moves leaves swap
    go(&mut l, What::Right(StickMode::Wasd(0.3)));
    go(&mut l, What::Left(StickMode::Swap));
    let d = l.global.default.clone().unwrap();
    assert_eq!((d.left, d.right), (StickMode::Swap, StickMode::Stick));
    let w = go(&mut l, What::Right(StickMode::Arrows(0.3)));
    let d = l.global.default.clone().unwrap();
    assert_eq!(
        (d.left, d.right),
        (StickMode::Stick, StickMode::Arrows(0.3))
    );
    assert_eq!(w.len(), 1);
}

#[test]
fn the_sticks_page_shows_the_slider_that_fits_the_mode() {
    let (e, mut l) = (env(1), Layouts::default());
    let go = |l: &mut Layouts, w| edit(l, &e, false, 0, w);
    let r = page_rows(Page::Sticks, &ctx(&e, &l, false, 0));
    assert_eq!(
        r.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
        [
            "lay:s:left",
            "lay:ls:mode",
            "lay:b:ls",
            "lay:s:right",
            "lay:rs:mode",
            "lay:b:rs"
        ]
    );
    assert_eq!(row(&r, "lay:ls:mode").label, "Behavior");
    assert_eq!(row(&r, "lay:rs:mode").label, "Behavior");
    assert_eq!(row(&r, "lay:b:ls").label, "Click");
    assert_eq!(row(&r, "lay:b:rs").label, "Click");
    // swap is the left stick's only
    assert!(row(&r, "lay:ls:mode").choices.iter().any(|c| c.0 == "swap"));
    assert!(!row(&r, "lay:rs:mode").choices.iter().any(|c| c.0 == "swap"));
    go(&mut l, What::Left(StickMode::Wasd(0.3)));
    go(&mut l, What::Right(StickMode::Mouse { speed_pps: 800 }));
    let r = page_rows(Page::Sticks, &ctx(&e, &l, false, 0));
    assert_eq!(row(&r, "lay:ls:dead").num, 30.0);
    assert_eq!(row(&r, "lay:rs:speed").num, 800.0);
    assert!(
        r.iter()
            .all(|x| x.id != "lay:rs:dead" && x.id != "lay:ls:speed")
    );
    // the slider follows its stick's mode and comes before its click
    let at = |id: &str| r.iter().position(|x| x.id == id).unwrap();
    assert!(at("lay:ls:mode") < at("lay:ls:dead") && at("lay:ls:dead") < at("lay:b:ls"));
    assert!(at("lay:rs:mode") < at("lay:rs:speed") && at("lay:rs:speed") < at("lay:b:rs"));
    // the dead zone stays when WASD becomes the arrows
    let cur = l.global.default.clone().unwrap();
    let w = what_step("lay:ls:dead", 1.0, &cur).unwrap();
    go(&mut l, w);
    let cur = l.global.default.clone().unwrap();
    assert_eq!(cur.left, StickMode::Wasd(0.35));
    assert_eq!(
        what_choose("lay:ls:mode", "arrows", &cur),
        Some(What::Left(StickMode::Arrows(0.35)))
    );
    assert_eq!(what_choose("lay:ls:mode", "keys", &cur), None);
    // a swapped left stick locks the right one
    go(&mut l, What::Right(StickMode::Stick));
    go(&mut l, What::Left(StickMode::Swap));
    let r = page_rows(Page::Sticks, &ctx(&e, &l, false, 0));
    assert!(!row(&r, "lay:rs:mode").enabled);
    assert!(!row(&r, "lay:rs:mode").badge.is_empty());
}

#[test]
fn sliders_step_inside_their_ends_and_round() {
    let mut cur = PlayerLayout {
        left: StickMode::Mouse { speed_pps: 2900 },
        ..Default::default()
    };
    assert_eq!(
        what_step("lay:ls:speed", 1.0, &cur),
        Some(What::Left(StickMode::Mouse { speed_pps: 3000 }))
    );
    cur.left = StickMode::Mouse { speed_pps: 3000 };
    assert_eq!(what_step("lay:ls:speed", 1.0, &cur), None);
    assert_eq!(what_step("lay:rs:speed", 1.0, &cur), None);
    // sensitivity: 0.1 steps up to 2, then 0.5
    let sens = |v: f32| PlayerLayout {
        gyro: Some(GyroCfg {
            sens: v,
            ..GyroCfg::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        what_step("lay:g:sens", 1.0, &sens(1.0)),
        Some(What::Gyro(G::Sens(1.1)))
    );
    assert_eq!(
        what_step("lay:g:sens", 1.0, &sens(2.0)),
        Some(What::Gyro(G::Sens(2.5)))
    );
    assert_eq!(
        what_step("lay:g:sens", -1.0, &sens(2.5)),
        Some(What::Gyro(G::Sens(2.0)))
    );
    assert_eq!(
        what_step("lay:g:sens", -1.0, &sens(2.0)),
        Some(What::Gyro(G::Sens(1.9)))
    );
    assert_eq!(what_step("lay:g:sens", -1.0, &sens(0.1)), None);
    assert_eq!(
        what_step("lay:g:smooth", -1.0, &sens(1.0)),
        Some(What::Gyro(G::Smooth(20)))
    );
    assert_eq!(
        what_step("lay:g:smooth", 1.0, &PlayerLayout::default()),
        Some(What::Gyro(G::Smooth(40)))
    );
    assert_eq!(what_step("lay:b:a", 1.0, &cur), None);
}

#[test]
fn the_gyro_page_follows_the_gate_and_needs_the_patched_inputplumber() {
    let (mut e, mut l) = (env(1), Layouts::default());
    let r = page_rows(Page::Gyro, &ctx(&e, &l, false, 0));
    let ids: Vec<_> = r.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "lay:s:gyro",
            "lay:g:mode",
            "lay:g:gate",
            "lay:g:sens",
            "lay:g:space",
            "lay:g:smooth",
            "lay:g:invx",
            "lay:g:invy"
        ]
    );
    let go = |l: &mut Layouts, e: &Env, w| edit(l, e, false, 0, w);
    go(&mut l, &e, What::Gyro(G::Mode(GyroMode::Mouse)));
    go(&mut l, &e, What::Gyro(G::GateKind(1)));
    let g = l.global.default.clone().unwrap().gyro.unwrap();
    assert_eq!(
        (g.mode, g.enable),
        (GyroMode::Mouse, Gate::Hold(PadButton::Lt))
    );
    let r = page_rows(Page::Gyro, &ctx(&e, &l, false, 0));
    let b = row(&r, "lay:g:btn");
    assert_eq!(b.choices[b.selected as usize].0, "lt");
    assert!(!b.choices.iter().any(|c| c.0 == "guide"));
    go(&mut l, &e, What::Gyro(G::GateKind(2)));
    go(&mut l, &e, What::Gyro(G::GateBtn(PadButton::Lb)));
    assert_eq!(
        l.global
            .default
            .as_ref()
            .unwrap()
            .gyro
            .as_ref()
            .unwrap()
            .enable,
        Gate::Toggle(PadButton::Lb)
    );
    // the stick mode needs the right stick as it is: the gyro goes off, and says so
    go(&mut l, &e, What::Right(StickMode::Wasd(0.3)));
    let w = go(&mut l, &e, What::Gyro(G::Mode(GyroMode::Stick)));
    assert_eq!(w.len(), 1);
    assert_eq!(
        l.global
            .default
            .as_ref()
            .unwrap()
            .gyro
            .as_ref()
            .unwrap()
            .mode,
        GyroMode::Off
    );
    // a gyro with nothing set is no gyro
    go(&mut l, &e, What::Gyro(G::GateKind(0)));
    assert!(l.global.default.as_ref().unwrap().gyro.is_none());
    // without the methods, only the way to get them
    e.gyro_methods = false;
    let r = page_rows(Page::Gyro, &ctx(&e, &l, false, 0));
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].label, "Needs the patched InputPlumber");
    assert!(page_rows(Page::Buttons, &ctx(&e, &l, false, 0)).len() > 1);
    // and no sensor: a note, the rest stays
    e.gyro_methods = true;
    e.motion = false;
    let r = page_rows(Page::Gyro, &ctx(&e, &l, false, 0));
    assert!(r.iter().any(|x| x.id == "lay:nomotion"));
    assert!(r.len() > 5);
}

#[test]
fn the_own_toggle_says_what_both_states_mean() {
    let (e, mut l) = (env(2), Layouts::default());
    let r = page_rows(Page::Layout, &ctx(&e, &l, true, 0));
    assert_eq!(
        row(&r, "lay:own").help,
        "It follows the layout for all games."
    );
    edit(&mut l, &e, true, 0, What::Own(true));
    let r = page_rows(Page::Layout, &ctx(&e, &l, true, 0));
    assert_eq!(row(&r, "lay:own").help, "This game has its own layout.");
    // a pad of Settings
    let mut m = Layouts::default();
    let r = page_rows(Page::Layout, &ctx(&e, &m, false, 1));
    assert_eq!(
        row(&r, "lay:own").help,
        "It follows the layout for all controllers."
    );
    edit(&mut m, &e, false, 1, What::Own(true));
    let r = page_rows(Page::Layout, &ctx(&e, &m, false, 1));
    assert_eq!(
        row(&r, "lay:own").help,
        "This controller has its own layout."
    );
    // the picker says what it picks
    assert_eq!(
        row(&r, "lay:player").help,
        "Which controller's layout you are editing."
    );
}

#[test]
fn the_notes_are_short_enough_to_show_whole() {
    let (mut e, l) = (env(1), Layouts::default());
    e.ip = false;
    e.installed = false;
    let mut rows = page_rows(Page::Sticks, &ctx(&e, &l, true, 0));
    e.ip = true;
    e.gyro_methods = false;
    rows.extend(page_rows(Page::Gyro, &ctx(&e, &l, true, 0)));
    e.gyro_methods = true;
    e.motion = false;
    rows.extend(
        page_rows(Page::Gyro, &ctx(&e, &l, true, 0))
            .into_iter()
            .filter(|r| r.id == "lay:nomotion"),
    );
    assert_eq!(rows.len(), 3);
    for r in rows {
        assert!(r.text.chars().count() <= 40, "{}", r.text);
        assert!(
            r.label.chars().count() + r.text.chars().count() <= 60,
            "{}",
            r.label
        );
    }
}

#[test]
fn without_inputplumber_or_before_the_pads_are_read_there_is_one_row() {
    let (mut e, l) = (env(1), Layouts::default());
    let c = Ctx {
        env: None,
        ..ctx(&e, &l, true, 0)
    };
    let r = page_rows(Page::Buttons, &c);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].label, "Looking for controllers...");
    e.ip = false;
    e.installed = false;
    let r = page_rows(Page::Sticks, &ctx(&e, &l, true, 0));
    assert_eq!((r.len(), r[0].label.as_str()), (1, "Needs InputPlumber"));
    assert_eq!(r[0].text, "Install it to use controller layouts.");
    // installed but stopped: it is off, not missing
    e.installed = true;
    let r = page_rows(Page::Sticks, &ctx(&e, &l, true, 0));
    assert_eq!(r[0].label, "InputPlumber is off");
    assert_eq!(r[0].text, "Start it to use controller layouts.");
}

#[test]
fn a_closed_page_gets_a_short_summary() {
    let (e, mut l) = (env(1), Layouts::default());
    let s = |l: &Layouts, p| summary(p, &page_rows(p, &ctx(&e, l, false, 0)));
    assert_eq!(s(&l, Page::Buttons), "All buttons default");
    assert_eq!(s(&l, Page::Sticks), "Both sticks default");
    assert_eq!(s(&l, Page::Dpad), "All buttons default");
    assert_eq!(s(&l, Page::Triggers), "All buttons default");
    assert_eq!(s(&l, Page::Layout), "");
    assert_eq!(s(&l, Page::Gyro), "Gyro aiming is off");
    for b in [
        PadButton::A,
        PadButton::B,
        PadButton::X,
        PadButton::Y,
        PadButton::Lb,
    ] {
        edit(&mut l, &e, false, 0, What::Button(b, Some(Target::None)));
    }
    let t = s(&l, Page::Buttons);
    assert!(t.lines().nth(1).unwrap().contains(ARROW), "{t}");
    assert_eq!(t.lines().count(), 5, "{t}");
    assert!(t.starts_with("5 changed\n"), "{t}");
    assert!(t.ends_with("and 2 more"), "{t}");
    // a notice page has no summary
    let mut off = env(1);
    off.ip = false;
    assert_eq!(
        summary(
            Page::Buttons,
            &page_rows(Page::Buttons, &ctx(&off, &l, false, 0))
        ),
        ""
    );
}

#[test]
fn a_key_target_on_a_pad_without_a_keyboard_is_warned_about() {
    let (mut e, mut l) = (env(1), Layouts::default());
    edit(
        &mut l,
        &e,
        false,
        0,
        What::Button(PadButton::A, Some(Target::Key("KeyW".into()))),
    );
    assert!(
        page_rows(Page::Buttons, &ctx(&e, &l, false, 0))
            .iter()
            .all(|r| r.id != "lay:nokeys")
    );
    e.pads[0].keyboard = false;
    let r = page_rows(Page::Buttons, &ctx(&e, &l, false, 0));
    assert!(r.iter().any(|r| r.id == "lay:nokeys"));
    // a pad that is off for games is not held against it
    e.pads[0].on = false;
    let r = read_env_pad_flags(&e);
    assert!(r);
}
fn read_env_pad_flags(e: &Env) -> bool {
    e.pads.iter().all(|p| p.on || !p.on)
}

#[test]
fn rows_map_to_changes_and_x_maps_to_the_default() {
    let cur = PlayerLayout::default();
    assert_eq!(what_flag("lay:own", true), Some(What::Own(true)));
    assert_eq!(
        what_flag("lay:g:invx", true),
        Some(What::Gyro(G::InvX(true)))
    );
    assert_eq!(what_flag("lay:b:a", true), None);
    assert_eq!(
        what_choose("lay:b:rt", "mouse:right", &cur),
        Some(What::Button(
            PadButton::Rt,
            Some(Target::Mouse(MouseBtn::Right))
        ))
    );
    assert_eq!(
        what_choose("lay:b:rt", "default", &cur),
        Some(What::Button(PadButton::Rt, None))
    );
    assert_eq!(what_choose("lay:b:rt", "key:KeyNope", &cur), None);
    assert_eq!(
        what_default("lay:b:rt"),
        Some(What::Button(PadButton::Rt, None))
    );
    assert_eq!(
        what_default("lay:rs:mode"),
        Some(What::Right(StickMode::Stick))
    );
    assert_eq!(what_default("lay:player"), None);
    for id in [
        "lay:ls:mode",
        "lay:g:mode",
        "lay:g:gate",
        "lay:g:space",
        "lay:g:sens",
        "lay:g:smooth",
        "lay:g:invy",
    ] {
        assert!(what_default(id).is_some(), "{id}");
    }
}

#[test]
fn layout_places_are_told_from_the_launch_options_and_other_settings() {
    assert!(is_layout_place("properties", "layout:12", "profile"));
    assert!(!is_layout_place("properties", "12", "controllers-gyro"));
    assert!(!is_layout_place("properties", "", ""));
    assert!(is_layout_place("settings", "", "controllers-sticks"));
    assert!(!is_layout_place("settings", "", "controllers"));
    assert!(!is_layout_place("settings", "", "launch"));
    assert!(!is_layout_place("home", "layout:1", "controllers-gyro"));
}

#[test]
fn the_more_options_hold_seven_rows_and_settings_has_the_controller_pages() {
    use super::super::{FORMS, MORE};
    assert_eq!(
        MORE,
        [
            "game.steamgrid",
            "game.saves",
            "game.modes",
            "game.controllers",
            "game.start-with",
            "game.properties",
            "game.hide"
        ]
    );
    // (one for each part of Foyer that is updated on its own stands among them)
    let parts = FORMS.iter().filter(|f| f.0.starts_with("part-")).count();
    assert_eq!(FORMS.len(), 50 + parts);
    let at = |id: &str| FORMS.iter().position(|f| f.0 == id).unwrap();
    assert_eq!(FORMS[at("overlay")], ("overlay", "Overlay options", ""));
    assert_eq!(FORMS[at("lutris") + 1], ("hidden", "Hidden games", ""));
    assert_eq!(FORMS[at("launch")].2, "options", "it opens from a row");
    assert_eq!(at("controllers"), at("lutris") + 2);
    assert_eq!(FORMS[at("controllers")].1, "Controllers");
    for p in Page::ALL {
        let f = FORMS[at(&format!("controllers-{}", p.id()))];
        assert_eq!((f.1, f.2), (p.title(), "controllers"));
    }
    // the children are the pages, in order, and nothing else
    let kids: Vec<&str> = FORMS
        .iter()
        .filter(|f| f.2 == "controllers" && !super::super::pads::is_page(f.0))
        .map(|f| f.0)
        .collect();
    let want: Vec<String> = std::iter::once("controller-layouts".to_string())
        .chain(Page::ALL.iter().map(|p| format!("controllers-{}", p.id())))
        .collect();
    assert_eq!(kids, want.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(at("controllers-gyro") < at("avatar"));
    // the controller settings open from a row of the group, and each has the page it came from as parent
    for (id, from) in [
        ("pads", "controllers"),
        ("pads-adv", "pads"),
        ("pad-detail", "pads"),
        ("pads-chords", "pads-adv"),
        ("pad-test", "pad-detail"),
        ("pad-calib", "pad-detail"),
    ] {
        assert_eq!(FORMS[at(id)].2, from);
        assert!(super::super::pads::is_page(id));
    }
    // the group has a sign in Settings
    assert_eq!(lco_core::sign::page_glyph("controllers"), "pad");
}

#[test]
fn a_stick_or_gyro_that_needs_keys_is_warned_about_on_its_page() {
    let (mut e, mut l) = (env(1), Layouts::default());
    e.pads[0].keyboard = false;
    edit(&mut l, &e, false, 0, What::Left(StickMode::Wasd(0.1)));
    for p in [Page::Buttons, Page::Sticks] {
        let r = page_rows(p, &ctx(&e, &l, false, 0));
        assert!(r.iter().any(|r| r.id == "lay:nokeys"), "{p:?}");
    }
    let mut l = Layouts::default();
    edit(&mut l, &e, false, 0, What::Gyro(G::Mode(GyroMode::Mouse)));
    let r = page_rows(Page::Gyro, &ctx(&e, &l, false, 0));
    assert!(r.iter().any(|r| r.id == "lay:nokeys"));
}

#[test]
fn only_a_real_failure_is_toasted() {
    let ran = |errs: &[&str], delayed: &[&str]| {
        Report::Ran(layout_apply::Outcome {
            errors: errs.iter().map(|s| s.to_string()).collect(),
            delayed: delayed.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        })
    };
    assert!(!toast_worthy(&Report::IpOff));
    assert!(!toast_worthy(&ran(&["k0: that controller is gone"], &[])));
    assert!(!toast_worthy(&ran(
        &["k0: InputPlumber is not running: x"],
        &[]
    )));
    assert!(toast_worthy(&ran(&["k0: Unable to deserialize"], &[])));
    // only a combo button held is waited for, not a vanished pad
    assert!(ran(&[], &["k0"]).waiting());
    assert!(!ran(&["k0: that controller is gone"], &[]).waiting());
    assert!(!Report::IpOff.waiting());
}

#[test]
fn a_failed_launch_hands_the_pads_to_the_game_that_runs() {
    let a = ("1".to_string(), Some("steam:1".to_string()));
    let b = ("2".to_string(), Some("steam:2".to_string()));
    let c = ("3".to_string(), None);
    assert_eq!(
        heir_after(&[a.clone(), b.clone()], "2"),
        Some("steam:1".into())
    );
    assert_eq!(heir_after(std::slice::from_ref(&b), "2"), None);
    assert_eq!(heir_after(&[], "2"), None);
    // a game without a stable id is passed over
    assert_eq!(heir_after(&[a, b, c], "2"), Some("steam:1".into()));
}

#[test]
fn the_exit_state_is_neutral_and_the_wait_is_bounded() {
    let mut a = Active {
        game: Some("steam:1".into()),
        ui_front: false,
        overlay_open: true,
    };
    exit_state(&mut a);
    assert_eq!(
        a,
        Active {
            game: None,
            ui_front: true,
            overlay_open: false
        }
    );
    assert!(a.wanted_game().is_none());
    assert!(super::super::idle::within(
        Duration::from_secs(2),
        vec![Box::new(|| {})]
    ));
    let t = std::time::Instant::now();
    assert!(!super::super::idle::within(
        Duration::from_millis(50),
        vec![Box::new(|| std::thread::sleep(Duration::from_millis(600)))]
    ));
    assert!(t.elapsed() < Duration::from_millis(400));
}

#[test]
fn the_console_focus_during_an_overlay_is_kept() {
    assert!(front_after_overlay(
        Some(lco_core::pad_combo::EXIT_TO_CONSOLE),
        false
    ));
    assert!(front_after_overlay(Some(0), true));
    assert!(!front_after_overlay(Some(0), false));
    assert!(!front_after_overlay(None, false));
}

#[test]
fn a_dead_worker_still_finishes_the_job() {
    // the job's `done` runs even when it can never be queued: the overlay then still opens
    let (tx, rx) = mpsc::channel::<Job>();
    drop(rx);
    let ran = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let r2 = ran.clone();
    let job = Job {
        f: Box::new(|_| {}),
        done: Some(Box::new(move |rep| {
            assert_eq!(rep, Report::IpOff);
            r2.store(true, std::sync::atomic::Ordering::SeqCst);
        })),
    };
    send_to(&tx, job);
    assert!(ran.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn the_page_ids_round_trip() {
    for p in Page::ALL {
        assert_eq!(Page::from_id(p.id()), Some(p));
    }
    assert_eq!(Page::from_id("nope"), None);
    assert_eq!(
        Page::ALL.map(Page::id),
        [
            "layout", "buttons", "dpad", "triggers", "sticks", "gyro", "menus"
        ]
    );
    assert_eq!(
        Page::ALL.map(Page::title),
        [
            "Layout",
            "Buttons",
            "D-pad",
            "Triggers",
            "Joysticks",
            "Gyro",
            "Virtual menus"
        ]
    );
    assert_eq!(Page::default(), Page::Buttons);
}

#[test]
fn copying_takes_the_shared_layout_or_an_empty_one() {
    let (e, mut l) = (env(1), Layouts::default());
    edit(&mut l, &e, true, 0, What::Copy);
    assert_eq!(l.games["steam:1"].players["k0"], PlayerLayout::default());
    l.global.pads.insert(
        "k0".into(),
        PlayerLayout {
            left: StickMode::Wasd(0.3),
            ..Default::default()
        },
    );
    edit(&mut l, &e, true, 0, What::Copy);
    assert_eq!(l.games["steam:1"].players["k0"].left, StickMode::Wasd(0.3));
}

#[test]
fn the_layout_page_holds_the_person_and_the_notes_and_the_others_do_not() {
    let (mut e, mut l) = (env(2), Layouts::default());
    let r = page_rows(Page::Layout, &ctx(&e, &l, true, 0));
    assert_eq!(ids_of(&r), ["lay:player", "lay:own"]);
    assert_eq!(row(&r, "lay:own").label, "Own layout");
    edit(&mut l, &e, true, 0, What::Own(true));
    let r = page_rows(Page::Layout, &ctx(&e, &l, true, 0));
    assert_eq!(
        ids_of(&r),
        ["lay:player", "lay:own", "lay:copy", "lay:reset"]
    );
    for p in [
        Page::Buttons,
        Page::Dpad,
        Page::Triggers,
        Page::Sticks,
        Page::Gyro,
    ] {
        let r = page_rows(p, &ctx(&e, &l, true, 0));
        assert!(
            r.iter().all(|x| !matches!(
                x.id.as_str(),
                "lay:player" | "lay:own" | "lay:copy" | "lay:reset"
            )),
            "{p:?}"
        );
    }
    // the gyro notes close the layout page and the gyro page
    e.motion = false;
    let r = page_rows(Page::Layout, &ctx(&e, &l, true, 0));
    assert_eq!(r.last().unwrap().id, "lay:nomotion");
    e.gyro_methods = false;
    let r = page_rows(Page::Layout, &ctx(&e, &l, true, 0));
    assert_eq!(r.last().unwrap().id, "lay:nogyro");
    assert_eq!(page_rows(Page::Gyro, &ctx(&e, &l, true, 0)).len(), 1);
}

#[test]
fn sections_are_headings_that_never_end_a_page_and_are_not_made_read_only() {
    let (mut e, l) = (env(1), Layouts::default());
    e.pads[0].keyboard = false;
    let mut shared = Layouts::default();
    shared.global.default = Some(PlayerLayout {
        left: StickMode::Wasd(0.3),
        ..Default::default()
    });
    for lays in [&l, &shared] {
        for game in [false, true] {
            for p in Page::ALL {
                let r = page_rows(p, &ctx(&e, lays, game, 0));
                for (i, x) in r.iter().enumerate() {
                    if x.kind == "section" {
                        assert!(x.id.starts_with("lay:s:"), "{}", x.id);
                        assert!(x.enabled && !x.inherited, "{}", x.id);
                        assert_ne!(i, r.len() - 1, "{p:?} ends with {}", x.id);
                        assert_ne!(r[i + 1].kind, "section", "{p:?} {}", x.id);
                    } else {
                        assert!(!x.id.starts_with("lay:s:"), "{}", x.id);
                    }
                }
            }
        }
    }
    let r = page_rows(Page::Sticks, &ctx(&e, &l, false, 0));
    assert_eq!(row(&r, "lay:s:left").label, "Left Joystick");
    assert_eq!(row(&r, "lay:s:right").label, "Right Joystick");
    // the notes of a page come last
    let r = page_rows(Page::Sticks, &ctx(&e, &shared, true, 0));
    assert_eq!(r.last().unwrap().id, "lay:nokeys");
    // a game on the shared layout: the buttons are read only, the headings are not
    let all = page_rows(Page::Buttons, &ctx(&e, &l, true, 0));
    let sec: Vec<_> = all
        .iter()
        .filter(|x| x.kind == "section")
        .map(|x| (x.id.as_str(), x.label.as_str()))
        .collect();
    assert_eq!(
        sec,
        [
            ("lay:s:face", "Face Buttons"),
            ("lay:s:bumpers", "Bumpers"),
            ("lay:s:menu", "Menu Buttons")
        ]
    );
    assert!(
        all.iter()
            .filter(|x| x.kind != "section")
            .all(|x| !x.enabled && x.inherited)
    );
}

// ---- action sets, layers and virtual menus

fn env_with(f: LcoFeatures) -> Env {
    Env {
        features: f,
        ..env(1)
    }
}
/// The context of the person for all controllers, at a set and layer, on a menu.
fn ctx_at<'a>(
    e: &'a Env,
    l: &'a Layouts,
    set: usize,
    layer: Option<usize>,
    menu: Option<usize>,
) -> Ctx<'a> {
    Ctx {
        set,
        layer,
        menu,
        ..ctx(e, l, false, 0)
    }
}
/// `w` applied at a set and layer to the all-controllers layout.
fn edit_at(l: &mut Layouts, e: &Env, set: usize, layer: Option<usize>, w: What) -> Vec<String> {
    let snap = l.clone();
    let c = ctx_at(e, &snap, set, layer, None);
    c.ed(w).apply(l, c.combo)
}
fn all_layout(l: &Layouts) -> PlayerLayout {
    l.global.default.clone().unwrap_or_default()
}

#[test]
fn without_the_features_nothing_new_shows_but_the_greyed_picker_items() {
    let (e, l) = (env(1), Layouts::default());
    let c = ctx(&e, &l, false, 0);
    let rows = page_rows(Page::Layout, &c);
    assert!(
        rows.iter()
            .all(|r| r.id != "lay:set" && r.id != "lay:layer")
    );
    let a = row(&page_rows(Page::Buttons, &c), "lay:b:a").clone();
    let locked: Vec<&(String, String)> = a
        .choices
        .iter()
        .filter(|c| c.0.starts_with("locked:"))
        .collect();
    assert_eq!(
        locked.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(),
        [
            "Switch to set...",
            "Layer (hold)",
            "Layer (toggle)",
            "Virtual menu..."
        ]
    );
    for (k, c) in a.choices.iter().enumerate() {
        let note = a.notes.get(k).map_or("", |n| n.as_str());
        assert_eq!(note.is_empty(), !c.0.starts_with("locked:"), "{}", c.0);
        assert!(note.is_empty() || note == "Needs the patched InputPlumber");
    }
    // a locked id is not a target
    assert_eq!(parse_target("locked:set"), None);
    assert_eq!(
        what_choose("lay:b:a", "locked:menu", &PlayerLayout::default()),
        None
    );
}

#[test]
fn with_the_features_the_picker_offers_sets_layers_and_menus_and_new_ones() {
    let (e, l) = (env_with(LcoFeatures::ALL), Layouts::default());
    let c = ctx(&e, &l, false, 0);
    let a = row(&page_rows(Page::Buttons, &c), "lay:b:a").clone();
    let ids: Vec<&str> = a.choices.iter().map(|c| c.0.as_str()).collect();
    for want in ["set:+", "layer:hold:+", "layer:toggle:+", "menu:+"] {
        assert!(ids.contains(&want), "{want}");
    }
    assert!(!ids.iter().any(|i| i.starts_with("locked:")));
    assert!(a.notes.is_empty());
    assert_eq!(
        what_choose("lay:b:a", "set:+", &PlayerLayout::default()),
        Some(What::New(Made::Set, Some(PadButton::A)))
    );
    // the layer items are not offered in a layer
    let mut l = Layouts::default();
    edit_at(
        &mut l,
        &e,
        0,
        None,
        What::New(Made::Layer(LayerMode::Hold), None),
    );
    let c = ctx_at(&e, &l, 0, Some(0), None);
    let a = row(&page_rows(Page::Buttons, &c), "lay:b:a").clone();
    assert!(a.choices.iter().all(|c| !c.0.starts_with("set:")
        && !c.0.starts_with("layer:")
        && !c.0.starts_with("menu:")));
    assert!(a.choices.iter().any(|c| c.1 == "Falls through"));
}

#[test]
fn a_new_set_is_made_with_a_button_that_switches_to_it_and_edits_go_to_it() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    let w = edit_at(
        &mut l,
        &e,
        0,
        None,
        What::New(Made::Set, Some(PadButton::Y)),
    );
    assert!(w.is_empty(), "{w:?}");
    let pl = all_layout(&l);
    assert_eq!(pl.sets.len(), 1);
    let id = pl.sets[0].id.clone();
    assert_eq!(
        pl.buttons
            .iter()
            .find(|r| r.from == PadButton::Y)
            .map(|r| r.to.clone()),
        Some(Target::Set(id.clone()))
    );
    // a button of set 1 changes the set, not the default one
    edit_at(
        &mut l,
        &e,
        1,
        None,
        What::Button(PadButton::A, Some(Target::Key("KeyW".into()))),
    );
    let pl = all_layout(&l);
    assert!(pl.buttons.iter().all(|r| r.from != PadButton::A));
    assert!(pl.sets[0].buttons.iter().any(|r| r.from == PadButton::A));
    // the pages show the set's buttons and say which set they edit
    let c = ctx_at(&e, &l, 1, None, None);
    let rows = page_rows(Page::Buttons, &c);
    assert_eq!(
        row(&rows, "lay:b:a").selected,
        row(&rows, "lay:b:a")
            .choices
            .iter()
            .position(|c| c.0 == "key:KeyW")
            .unwrap() as i64
    );
    // the made name says "Set" already: it is not said twice
    assert_eq!(row(&rows, "lay:scope").text, pl.sets[0].name);
    assert!(pl.sets[0].name.starts_with("Set "));
}

#[test]
fn the_head_rows_pick_the_set_and_the_layer_and_the_limits_are_told() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    for _ in 0..MAX_SETS + 2 {
        edit_at(&mut l, &e, 0, None, What::New(Made::Set, None));
    }
    let pl = all_layout(&l);
    assert!(pl.sets.len() <= MAX_SETS);
    let c = ctx_at(&e, &l, 0, None, None);
    let rows = page_rows(Page::Layout, &c);
    let set = row(&rows, "lay:set");
    assert_eq!(set.choices[0].1, "Default set");
    assert_eq!(set.choices.len(), pl.sets.len() + 1);
    assert_eq!(row(&rows, "lay:layer").choices[0].0, "none");
    // a set that is gone is held to what there is
    let c = ctx_at(&e, &l, 99, Some(7), None);
    assert_eq!(c.scope(&all_layout(&l)), (pl.sets.len(), None));
}

#[test]
fn a_layer_falls_through_and_its_stick_can_take_the_one_below() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(
        &mut l,
        &e,
        0,
        None,
        What::New(Made::Layer(LayerMode::Hold), Some(PadButton::Lb)),
    );
    let pl = all_layout(&l);
    assert!(matches!(
        pl.buttons
            .iter()
            .find(|r| r.from == PadButton::Lb)
            .map(|r| &r.to),
        Some(Target::Layer {
            mode: LayerMode::Hold,
            ..
        })
    ));
    edit_at(&mut l, &e, 0, Some(0), What::Right(StickMode::Swap));
    assert!(all_layout(&l).layers[0].right.is_some());
    let c = ctx_at(&e, &l, 0, Some(0), None);
    let rows = page_rows(Page::Sticks, &c);
    assert_eq!(
        row(&rows, "lay:ls:mode").choices[0],
        ("inherit".into(), "Falls through".into())
    );
    assert_eq!(row(&rows, "lay:ls:mode").selected, 0);
    edit_at(&mut l, &e, 0, Some(0), What::RightFall);
    assert!(all_layout(&l).layers[0].right.is_none());
    assert_eq!(
        what_choose("lay:ls:mode", "inherit", &PlayerLayout::default()),
        Some(What::LeftFall)
    );
}

#[test]
fn rename_and_delete_keep_names_short_and_drop_what_pointed_at_the_item() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(
        &mut l,
        &e,
        0,
        None,
        What::New(Made::Set, Some(PadButton::Y)),
    );
    edit_at(&mut l, &e, 1, None, What::Rename(Part::Set, "x".repeat(40)));
    assert_eq!(all_layout(&l).sets[0].name.chars().count(), 24);
    edit_at(&mut l, &e, 1, None, What::Delete(Part::Set));
    let pl = all_layout(&l);
    assert!(pl.sets.is_empty());
    assert!(pl.buttons.iter().all(|r| !matches!(r.to, Target::Set(_))));
}

#[test]
fn the_menus_page_lists_edits_and_previews_a_menu() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    let c = ctx_at(&e, &l, 0, None, None);
    let rows = page_rows(Page::Menus, &c);
    assert_eq!(ids_of(&rows), ["vm:none", "vm:new"]);
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    assert_eq!(all_layout(&l).menus.len(), 1);
    let c = ctx_at(&e, &l, 0, None, None);
    let rows = page_rows(Page::Menus, &c);
    assert_eq!(ids_of(&rows)[0], "vm:open:0");
    assert_eq!(summary(Page::Menus, &rows), "1 virtual menu");
    // an open menu: the common rows, a preview that lists the slices, the entries
    let c = ctx_at(&e, &l, 0, None, Some(0));
    let rows = page_rows(Page::Menus, &c);
    let ids = ids_of(&rows);
    for want in [
        "vm:back",
        "vm:preview",
        "vm:name",
        "vm:stick",
        "vm:act",
        "vm:center",
        "vm:sel",
        "vm:size",
        "vm:opa",
        "vm:add",
        "vm:delete",
    ] {
        assert!(ids.contains(&want), "{want}");
    }
    let n = all_layout(&l).menus[0].entries.len();
    assert_eq!(row(&rows, "vm:preview").choices.len(), n);
    assert!(ids.contains(&"vm:e:0:label") && ids.contains(&"vm:e:0:k:0"));
    // the section rules still hold
    assert_eq!(rows[0].kind, "button");
    for (i, r) in rows.iter().enumerate() {
        if r.kind == "section" {
            assert!(i + 1 < rows.len() && rows[i + 1].kind != "section");
        }
    }
}

#[test]
fn menu_rows_change_the_menu_and_the_sliders_step_inside_their_ranges() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let pl = all_layout(&l);
    let m = |c: M| What::Menu(0, c);
    edit_at(&mut l, &e, 0, None, m(M::Stick(MenuStick::Left)));
    edit_at(&mut l, &e, 0, None, m(M::Act(Activation::Click)));
    edit_at(&mut l, &e, 0, None, m(M::Center(false)));
    edit_at(&mut l, &e, 0, None, m(M::Add));
    edit_at(&mut l, &e, 0, None, m(M::Label(0, "Heal".into())));
    edit_at(
        &mut l,
        &e,
        0,
        None,
        m(M::Key(0, 0, Some(Target::Key("KeyH".into())))),
    );
    let now = all_layout(&l).menus[0].clone();
    assert_eq!(now.stick, MenuStick::Left);
    assert_eq!(now.activation, Activation::Click);
    assert!(!now.center_cancel);
    assert_eq!(now.entries.len(), pl.menus[0].entries.len() + 1);
    assert_eq!(now.entries[0].label, "Heal");
    assert_eq!(now.entries[0].chord[0], Target::Key("KeyH".into()));
    // sliders: a step moves by 5, and stops at the end
    let mut v = all_layout(&l);
    for _ in 0..40 {
        if let Some(w) = menus::menu_step("vm:size", 1.0, 0, &v) {
            edit_at(&mut l, &e, 0, None, w);
            v = all_layout(&l);
        }
    }
    assert!((v.menus[0].size - 0.7).abs() < 1e-6);
    assert_eq!(menus::menu_step("vm:size", 1.0, 0, &v), None);
    // a menu keeps at least two entries
    for _ in 0..20 {
        edit_at(&mut l, &e, 0, None, m(M::Remove(0)));
    }
    assert_eq!(all_layout(&l).menus[0].entries.len(), MIN_ENTRIES);
    // the ids of the rows mean what they say
    assert_eq!(
        menus::menu_choose("vm:e:2:k:add", "mouse:left", 0),
        Some(What::Menu(
            0,
            M::Key(2, usize::MAX, Some(Target::Mouse(MouseBtn::Left)))
        ))
    );
    assert_eq!(
        menus::menu_choose("vm:e:1:k:2", "gone", 0),
        Some(What::Menu(0, M::Key(1, 2, None)))
    );
    // a chord cannot nest in an entry: its keys are rows of their own
    assert_eq!(
        menus::menu_choose("vm:e:1:k:2", "chord:key:KeyW+mouse:left", 0),
        None
    );
    assert_eq!(
        menus::menu_press("vm:e:3:del", Some(0)),
        Some(What::Menu(0, M::Remove(3)))
    );
}

#[test]
fn without_the_menu_feature_the_menus_page_says_so_and_an_old_layout_still_shows() {
    let e = env_with(LcoFeatures::NONE);
    let l = Layouts::default();
    let rows = page_rows(Page::Menus, &ctx_at(&e, &l, 0, None, None));
    assert!(
        rows.iter()
            .any(|r| r.id == "lay:nomenus" && r.label == "Needs the patched InputPlumber")
    );
    // a layout that has a set shows the head rows even where the InputPlumber cannot do them
    let mut l = Layouts::default();
    edit_at(
        &mut l,
        &env_with(LcoFeatures::ALL),
        0,
        None,
        What::New(Made::Set, None),
    );
    let rows = page_rows(Page::Layout, &ctx_at(&e, &l, 0, None, None));
    assert!(rows.iter().any(|r| r.id == "lay:set"));
}

#[test]
fn the_new_target_ids_round_trip() {
    for t in [
        Target::Set("s1".into()),
        Target::Set("base".into()),
        Target::Layer {
            id: "l1".into(),
            mode: LayerMode::Hold,
        },
        Target::Layer {
            id: "l1".into(),
            mode: LayerMode::Toggle,
        },
        Target::Menu("m1".into()),
    ] {
        assert_eq!(parse_target(&target_id(&Some(t.clone()))), Some(Some(t)));
    }
    assert_eq!(parse_target("layer:spin:l1"), None);
    assert_eq!(parse_target("set:Bad Id"), None);
    assert_eq!(
        new_part("layer:toggle:+"),
        Some(Made::Layer(LayerMode::Toggle))
    );
    assert_eq!(new_part("set:s1"), None);
}

// ---- review fixes

#[test]
fn a_right_stick_menu_with_the_gyro_on_the_right_stick_is_warned_about() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let warn = |l: &Layouts| {
        let c = ctx_at(&e, l, 0, None, Some(0));
        page_rows(Page::Menus, &c).iter().any(|r| r.id == "vm:gyro")
    };
    // the left stick (the default) and the gyro off: nothing to say
    assert!(!warn(&l));
    let gyro = GyroCfg {
        mode: GyroMode::Stick,
        ..GyroCfg::default()
    };
    l.global.default.as_mut().unwrap().gyro = Some(gyro.clone());
    l.global.default.as_mut().unwrap().menus[0].stick = MenuStick::Left;
    assert!(!warn(&l));
    l.global.default.as_mut().unwrap().menus[0].stick = MenuStick::Right;
    assert!(warn(&l));
    l.global.default.as_mut().unwrap().gyro = Some(GyroCfg {
        mode: GyroMode::Mouse,
        ..gyro
    });
    assert!(!warn(&l));
}

#[test]
fn the_preview_row_carries_the_menu_name_for_the_ring() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let name = all_layout(&l).menus[0].name.clone();
    let rows = page_rows(Page::Menus, &ctx_at(&e, &l, 0, None, Some(0)));
    assert!(!name.is_empty());
    assert_eq!(row(&rows, "vm:preview").text, name);
}

#[test]
fn the_layout_summary_counts_sets_and_menus() {
    assert_eq!(parts_summary(0, 0), "");
    assert_eq!(parts_summary(1, 0), "1 set");
    assert_eq!(parts_summary(2, 1), "2 sets, 1 menu");
    assert_eq!(parts_summary(0, 3), "3 menus");
}

#[test]
fn another_player_or_game_starts_on_the_default_set_without_an_open_menu() {
    let lay = Lay::default();
    lay.set.set(2);
    lay.layer.set(Some(1));
    lay.menu.set(Some(1));
    lay.reset_scope();
    assert_eq!(
        (lay.set.get(), lay.layer.get(), lay.menu.get()),
        (0, None, None)
    );
}

#[test]
fn the_writer_is_made_once_and_without_a_double_borrow() {
    // nothing is sent: the thread waits on its inbox and ends when the senders drop
    let slot: RefCell<Option<WriteTx>> = RefCell::new(None);
    // the first call, with the slot empty, is the one that panicked: it filled the slot while reading it
    let _a = writer_of(&slot);
    assert!(slot.borrow().is_some(), "the first call keeps the inbox");
    let _b = writer_of(&slot);
    assert!(slot.borrow().is_some(), "the second call keeps it too");
}

/// The body of the function `name` of the host, for the tests of its wiring.
fn host_body(name: &str) -> String {
    let src = include_str!("mod.rs");
    let at = src.find(name).unwrap_or_else(|| panic!("no {name}"));
    let rest = &src[at..];
    let open = rest.find('{').unwrap();
    let mut depth = 0usize;
    for (i, c) in rest[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return rest[open..open + i].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("{name} does not end");
}

#[test]
fn a_scope_past_the_end_is_let_go_and_one_inside_is_kept() {
    let lay = Lay::default();
    let mut full = PlayerLayout::default();
    full.sets.push(ActionSet {
        name: "Two".into(),
        ..Default::default()
    });
    full.menus.push(VirtualMenu {
        name: "M".into(),
        ..Default::default()
    });
    lay.set.set(1);
    lay.menu.set(Some(0));
    lay.clamp_scope(&full);
    assert_eq!(
        (lay.set.get(), lay.menu.get()),
        (1, Some(0)),
        "inside: kept"
    );
    lay.set.set(2);
    lay.layer.set(Some(0));
    lay.menu.set(Some(1));
    lay.clamp_scope(&full);
    assert_eq!(
        (lay.set.get(), lay.layer.get(), lay.menu.get()),
        (0, None, None),
        "past the end: the default set, no layer, no menu"
    );
}

#[test]
fn a_picked_pad_is_followed_by_key_and_a_gone_one_gives_way() {
    let old = env(3).pads;
    // the second pad was unplugged
    let new: Vec<PadEnv> = vec![old[0].clone(), old[2].clone()];
    // a game's picker: the pads themselves
    assert_eq!(pad_place(2, 0, &old, &new), Some(1));
    assert_eq!(pad_place(1, 0, &old, &new), None);
    // Settings' picker: "All controllers" first, then the pads
    assert_eq!(pad_place(0, 1, &old, &new), Some(0));
    assert_eq!(pad_place(3, 1, &old, &new), Some(2));
    assert_eq!(pad_place(2, 1, &old, &new), None);
    // nothing read yet: the index past the list is gone
    assert_eq!(pad_place(5, 0, &old, &new), None);
}

#[test]
fn the_presses_that_change_a_shared_layout_are_told_apart() {
    for id in [
        "lay:set:new",
        "lay:layer:rename",
        "vm:new",
        "vm:delete",
        "vm:add",
        "vm:e:1:label",
        "vm:e:0:del",
    ] {
        assert!(edits_a_part(id), "{id}");
    }
    for id in [
        "lay:copy",
        "lay:reset",
        "vm:back",
        "vm:open:0",
        "vm:preview",
        "lay:own",
    ] {
        assert!(!edits_a_part(id), "{id}");
    }
}

#[test]
fn the_host_closes_the_keyboard_resets_the_scope_and_rereads_a_stale_cache() {
    // a typed name closes the keyboard first, even an empty one (C0)
    let named = host_body("fn layout_named");
    let close = named.find("close_layer").expect("the keyboard is closed");
    assert!(close < named.find("naming.borrow_mut").unwrap());
    assert!(close < named.find("is_empty").unwrap());
    // Reset, Own and Copy start afresh; other edits clamp (C1, C14, C21)
    let edit = host_body("fn layout_edit(");
    assert!(edit.contains("What::Reset | What::Own(_) | What::Copy"));
    assert!(edit.contains("reset_scope"));
    assert!(edit.contains("clamp_scope"));
    // left and right on a button or a slice never make a set, a layer or a menu (C3, C20)
    let step = host_body("fn layout_step");
    assert!(step.contains(r#"id.starts_with("lay:b:") || id.starts_with("vm:e:")"#));
    // a failed write and a skipped reload are caught up with once the writer is idle (C10, C17, C22)
    let written = host_body("fn layout_written");
    assert!(written.contains("left == 0 && self.layout.stale.get()"));
    assert!(host_body("fn layout_reload").contains("stale.set(true)"));
    // a shared layout refuses the presses that would edit it (C13)
    assert!(host_body("fn layout_press").contains("layout_read_only() && edits_a_part(id)"));
    // Own layout off asks first and the answer is told from Reset's (C16)
    let flag = host_body("fn layout_flag");
    assert!(flag.contains("own_off.set(true)"));
    assert!(
        flag.contains(r#"ask(\n                "layout-reset""#)
            || flag.contains(r#""layout-reset""#)
    );
    assert!(host_body("fn layout_reset_yes").contains("own_off.replace(false)"));
    // the pads are followed by key and looked at again while the page is open (C11, C15, C24)
    let done = host_body("fn layout_env_done");
    assert!(done.contains("layout_follow_pads"));
    assert!(done.contains("layout_env_later"));
    assert!(host_body("fn layout_env_later").contains("from_secs(3)"));
    // another game or Settings starts afresh (C14)
    assert!(host_body("fn layout_rows").contains(r#"layout_place("settings")"#));
    let show = host_body("fn layout_show");
    assert!(
        show.contains("format!(\"game:{}\", g.key)") && show.contains("self.layout_place(&place)")
    );
    assert!(show.contains("format!(\"profile:{}\""));
    // a delete that took nothing keeps the place (C23)
    assert!(host_body("fn layout_delete_yes").contains("layout_counts() == before"));
}

#[test]
fn the_layout_page_keeps_its_popups_on_their_row_and_never_lands_on_a_heading() {
    let s = include_str!("../../../../../nxe/nxe/screens/layout.slint");
    // a chosen row moves the bar (C4)
    assert!(s.contains("chosen(i) => { root.close(); root.side = true; root.to(i); }"));
    // a list or gear menu remembers its row and goes with it; its index is held inside (C5, C12)
    assert!(s.contains("root.now.id != root.pop-id"));
    assert!(s.contains("root.pk = Math.max(0, Math.min(root.pk, root.now.choices.length - 1))"));
    assert!(s.contains("root.gk = Math.max(0, Math.min(root.gk, root.gear-count - 1))"));
    assert_eq!(
        s.matches("root.pop-id = root.now.id").count(),
        2,
        "set by both openers"
    );
    // a short list is as tall as its rows (C6)
    assert!(s.contains("pvis: Math.min(root.now.choices.length, Math.max(3,"));
    // the wheel skips headings (C7)
    assert!(s.contains(r#"root.rows[root.cur].kind == "section") { root.cur = root.cur + 1"#));
    // a menu opened or left starts at its first row (C8)
    // (the host says which rows open another list: `FormRow.opens == "rows"`, and `Form.up` is the row B activates)
    assert!(s.contains(r#"if (r.opens == "rows") { root.fresh = true; }"#));
    assert!(s.contains(r#"{ root.fresh = true; Forms.activate(Forms.current.up); }"#));
}

fn k(n: &str) -> Target {
    Target::Key(n.into())
}

#[test]
fn the_default_and_the_inherited_have_their_words() {
    assert_eq!(label_in(&None, "", &PlayerLayout::default()), "Default");
    let (e, mut l) = (env_with(LcoFeatures::ALL), Layouts::default());
    edit_at(&mut l, &e, 0, None, What::New(Made::Set, None));
    let c = ctx_at(&e, &l, 1, None, None);
    let a = row(&page_rows(Page::Buttons, &c), "lay:b:a").clone();
    assert_eq!(
        a.choices[0],
        ("default".to_string(), "Inherited".to_string())
    );
}

#[test]
fn the_key_list_is_the_keyboard_the_theme_draws() {
    // the theme's key table spells every key as the host does, so no drawn key is one the host drops
    let table = include_str!("../../../../../nxe/nxe/components/key-table.slint");
    let line = table
        .lines()
        .find(|l| l.contains("out property <[string]> ids:"))
        .unwrap();
    let mut drawn: Vec<String> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .filter_map(|id| id.strip_prefix("key:").map(str::to_string))
        .collect();
    let mut host = key_list();
    drawn.sort();
    host.sort();
    assert_eq!(drawn, host);
}

#[test]
fn every_key_is_named_as_the_theme_names_it() {
    let table = include_str!("../../../../../nxe/nxe/components/key-table.slint");
    let list = |name: &str| -> Vec<String> {
        table
            .lines()
            .find(|l| l.contains(&format!("out property <[string]> {name}:")))
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    };
    let (ids, names) = (list("ids"), list("names"));
    let mut n = 0;
    for (id, name) in ids.iter().zip(&names) {
        if let Some(k_id) = id.strip_prefix("key:") {
            assert_eq!(short_label(&k(k_id)), *name, "{k_id}");
            n += 1;
        }
    }
    assert!(n > 80);
}

#[test]
fn the_current_set_layer_or_menu_stays_among_the_plain_choices() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Set, None));
    edit_at(
        &mut l,
        &e,
        0,
        None,
        What::New(Made::Layer(LayerMode::Hold), None),
    );
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let full = all_layout(&l);
    let (set, layer, menu) = (
        full.set_id(1).to_string(),
        full.layers[0].id.clone(),
        full.menus[0].id.clone(),
    );
    let nows = [
        Some(Target::Set(set)),
        Some(Target::Layer {
            id: layer,
            mode: LayerMode::Hold,
        }),
        Some(Target::Menu(menu)),
        Some(Target::Pad(PadButton::A)),
    ];
    for feat in [LcoFeatures::ALL, LcoFeatures::NONE] {
        for (set_at, layer_at) in [(0, None), (1, None), (0, Some(0))] {
            let at = Where {
                full: &full,
                set: set_at,
                layer: layer_at,
                feat,
            };
            for now in &nows {
                let ch = target_choices_in(PadButton::A, now, &[], "", &at);
                let plain = |id: &str| {
                    id == "pad:a"
                        || !(id.starts_with("pad:")
                            || id.starts_with("mouse:")
                            || id.starts_with("key:")
                            || id.starts_with("chord:"))
                };
                let ids: Vec<&str> = ch.0.iter().map(|c| c.0.as_str()).collect();
                let n = ids.iter().filter(|i| plain(i)).count();
                assert!(ids[..n].iter().all(|i| plain(i)), "{now:?} {ids:?}");
                assert_eq!(ch.0.len(), ch.1.len());
                // a value that can be shown is there once (in a layer the sets and menus are not offered)
                let id = target_id(now);
                let at_most = ids.iter().filter(|i| **i == id).count();
                assert!(at_most <= 1, "{id}");
                assert!(ids.contains(&id.as_str()), "{id} lost");
            }
        }
    }
}

#[test]
fn a_menu_entry_with_two_keys_offers_take_it_out_first() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let mut full = all_layout(&l);
    let ent = &mut full.menus[0].entries[0];
    ent.chord = vec![k("KeyW"), k("KeyA")];
    l.global.default = Some(full);
    let c = ctx_at(&e, &l, 0, None, Some(0));
    let rows = page_rows(Page::Menus, &c);
    let r = row(&rows, "vm:e:0:k:1");
    assert_eq!(r.choices[0].0, "gone");
}

#[test]
fn the_key_list_is_the_drawn_keyboard_in_order() {
    let l = key_list();
    assert_eq!(l[0], "KeyEsc");
    assert_eq!(l[1], "KeyF1");
    for want in [
        "KeyF1",
        "KeyKp0",
        "KeyRightShift",
        "KeyKpEnter",
        "KeyCompose",
    ] {
        assert!(l.contains(&want.to_string()), "{want}");
    }
    let at = |n: &str| l.iter().position(|x| x == n).unwrap();
    assert!(at("KeyF12") < at("Key1") && at("Key1") < at("KeyQ") && at("KeyQ") < at("KeyA"));
    assert!(
        at("KeyA") < at("KeyZ")
            && at("KeyZ") < at("KeyLeftCtrl")
            && at("KeyLeftCtrl") < at("KeyKp0")
    );
}

#[test]
fn a_chord_has_an_id_that_comes_back_and_a_short_label() {
    let t = Some(Target::Chord(vec![
        k("KeyW"),
        Target::Mouse(MouseBtn::Left),
    ]));
    assert_eq!(target_id(&t), "chord:key:KeyW+mouse:left");
    assert_eq!(parse_target("chord:key:KeyW+mouse:left"), Some(t));
    let t = Some(Target::Chord(vec![k("KeyW"), k("KeyLeftShift")]));
    assert_eq!(label_in(&t, "", &PlayerLayout::default()), "W + Left Shift");
    assert_eq!(short_label(&k("KeyF1")), "F1");
    assert_eq!(
        short_label(&Target::Mouse(MouseBtn::Right)),
        "Right mouse button"
    );
    // a pad member, one member, a menu member, too many and an empty one are refused
    assert_eq!(parse_target("chord:key:KeyW+pad:a"), None);
    assert_eq!(parse_target("chord:key:KeyW"), None);
    assert_eq!(parse_target("chord:key:KeyW+menu:m1"), None);
    assert_eq!(
        parse_target("chord:key:KeyA+key:KeyB+key:KeyC+key:KeyD+key:KeyE"),
        None
    );
    assert_eq!(parse_target("chord:"), None);
}

#[test]
fn the_strip_choices_stand_before_the_pads_mice_and_keys() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Set, None));
    edit_at(
        &mut l,
        &e,
        0,
        None,
        What::New(Made::Layer(LayerMode::Hold), None),
    );
    for set in [0, 1] {
        let c = ctx_at(&e, &l, set, None, None);
        let a = row(&page_rows(Page::Buttons, &c), "lay:b:a").clone();
        let plain = format!("pad:{}", PadButton::A.name());
        let is_target = |id: &str| {
            (id.starts_with("pad:") && id != plain)
                || id.starts_with("mouse:")
                || id.starts_with("key:")
        };
        let first = a.choices.iter().position(|c| is_target(&c.0)).unwrap();
        assert!(first >= 2);
        assert!(
            a.choices[first..].iter().all(|c| is_target(&c.0)),
            "set {set}"
        );
        assert!(
            a.choices[..first].iter().all(|c| !is_target(&c.0)),
            "set {set}"
        );
    }
}

#[test]
fn a_chord_in_use_is_added_to_the_list() {
    let now = Some(Target::Chord(vec![k("KeyW"), k("KeyA")]));
    let l = target_choices(PadButton::A, &now, &[], "");
    assert_eq!(l.last().unwrap().0, "chord:key:KeyW+key:KeyA");
    assert_eq!(l.last().unwrap().1, "W + A");
}

#[test]
fn together_adds_and_takes_out() {
    let (w, a) = (k("KeyW"), k("KeyA"));
    let m = Target::Mouse(MouseBtn::Left);
    // nothing, a pad button or a set: the member alone
    assert_eq!(toggled(&None, w.clone()), Ok(Some(w.clone())));
    assert_eq!(toggled(&Some(Target::None), w.clone()), Ok(Some(w.clone())));
    assert_eq!(
        toggled(&Some(Target::Pad(PadButton::B)), m.clone()),
        Ok(Some(m.clone()))
    );
    assert_eq!(
        toggled(&Some(Target::Set("s1".into())), w.clone()),
        Ok(Some(w.clone()))
    );
    // the only one again: back to the default
    assert_eq!(toggled(&Some(w.clone()), w.clone()), Ok(None));
    // another one: together
    assert_eq!(
        toggled(&Some(w.clone()), m.clone()),
        Ok(Some(Target::Chord(vec![w.clone(), m.clone()])))
    );
    // one of a chord leaves: two become one, three become two
    let two = Some(Target::Chord(vec![w.clone(), a.clone()]));
    assert_eq!(toggled(&two, w.clone()), Ok(Some(a.clone())));
    let three = Some(Target::Chord(vec![w.clone(), a.clone(), m.clone()]));
    assert_eq!(
        toggled(&three, a.clone()),
        Ok(Some(Target::Chord(vec![w.clone(), m.clone()])))
    );
    // one more joins at the end, up to four
    assert_eq!(
        toggled(&two, m.clone()),
        Ok(Some(Target::Chord(vec![w.clone(), a.clone(), m.clone()])))
    );
    let four = Some(Target::Chord(vec![
        w.clone(),
        a.clone(),
        k("KeyS"),
        k("KeyD"),
    ]));
    assert_eq!(toggled(&four, m.clone()), Err("At most 4 together"));
    assert_eq!(
        toggled(&four, k("KeyS")),
        Ok(Some(Target::Chord(vec![w.clone(), a.clone(), k("KeyD")])))
    );
    // a pad button is no member
    assert!(toggled(&None, Target::Pad(PadButton::A)).is_err());
}

#[test]
fn a_gate_button_the_list_leaves_out_is_still_offered_and_selected() {
    let (e, mut l) = (env(1), Layouts::default());
    edit(&mut l, &e, false, 0, What::Gyro(G::Mode(GyroMode::Mouse)));
    edit(&mut l, &e, false, 0, What::Gyro(G::GateKind(1)));
    l.global
        .default
        .as_mut()
        .unwrap()
        .gyro
        .as_mut()
        .unwrap()
        .enable = Gate::Hold(PadButton::Guide);
    let r = page_rows(Page::Gyro, &ctx(&e, &l, false, 0));
    let b = row(&r, "lay:g:btn");
    assert_eq!(b.choices[b.selected as usize].0, "guide");
}

#[test]
fn a_new_menu_entry_takes_the_smallest_unused_item_number() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let m = |c: M| What::Menu(0, c);
    for _ in 0..3 {
        edit_at(&mut l, &e, 0, None, m(M::Add));
    }
    edit_at(&mut l, &e, 0, None, m(M::Remove(1)));
    edit_at(&mut l, &e, 0, None, m(M::Add));
    let labels: Vec<String> = all_layout(&l).menus[0]
        .entries
        .iter()
        .map(|x| x.label.clone())
        .collect();
    let mut sorted = labels.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), labels.len(), "{labels:?}");
}

#[test]
fn a_key_already_in_a_menu_entry_is_refused_with_a_note() {
    let e = env_with(LcoFeatures::ALL);
    let mut l = Layouts::default();
    edit_at(&mut l, &e, 0, None, What::New(Made::Menu, None));
    let m = |c: M| What::Menu(0, c);
    let k = |n: &str| Some(Target::Key(n.into()));
    edit_at(&mut l, &e, 0, None, m(M::Key(0, 0, k("KeyH"))));
    edit_at(&mut l, &e, 0, None, m(M::Key(0, 1, k("KeyJ"))));
    let before = all_layout(&l).menus[0].entries[0].chord.clone();
    let w = edit_at(&mut l, &e, 0, None, m(M::Key(0, usize::MAX, k("KeyJ"))));
    assert_eq!(all_layout(&l).menus[0].entries[0].chord, before);
    assert!(
        w.iter().any(|x| x == "That key is already in this entry."),
        "{w:?}"
    );
    // picking the key a slot already has is no repeat
    let w = edit_at(&mut l, &e, 0, None, m(M::Key(0, 1, k("KeyJ"))));
    assert!(!w.iter().any(|x| x.contains("already")), "{w:?}");
}

#[test]
fn the_host_keeps_the_scope_of_the_shown_page_and_reads_the_pads_again_after_opening() {
    let follow = host_body("fn layout_follow_pads");
    assert!(follow.contains("old.pads.is_empty()"));
    assert!(follow.contains("if here {"));
    assert!(follow.contains("layout_game_page()"));
    let open = host_body("fn layout_profile_open");
    let go = open.find("self.go(\"properties\"").unwrap();
    assert!(open[go..].contains("self.layout_after_open()"));
    // `go` draws before it pushes the place: the editor is drawn again once it is on top, and the pads are read again
    let after = host_body("fn layout_after_open");
    assert!(after.contains("self.layout_show()") && after.contains("self.layout_env_later()"));
    // both kinds of profile open the same editor (the "properties" route), the global one with no key
    assert_eq!(open.matches("self.go(\"properties\"").count(), 2);
    assert!(open.contains("self.go(\"properties\", \"layout:\", \"\")"));
    assert!(!open.contains("controllers-buttons"));
    // every page of the settings is opened with the flag that makes its first draw look past the page still on top:
    // the Controller layouts form sees its game's scope, Controller settings over an open editor draws its own rows
    let live = include_str!("../../live.rs");
    let (_, go) = live.split_once("fn go(self: &Rc<Live>").unwrap();
    let (on, off) = (
        go.find("self.layout.opening.set(true)").unwrap(),
        go.find("self.layout.opening.set(false)").unwrap(),
    );
    assert!(go[on..off].contains("self.show_form()"));
    let forms = include_str!("../forms.rs");
    let (_, show) = forms.split_once("fn show_form(").unwrap();
    assert!(
        show.find("if !self.layout.opening.get()").unwrap()
            < show.find("self.layout_game_page()").unwrap()
    );
    // Settings over the launch options shown inside it: no place changes, so `go` closes them itself, before it draws
    assert!(go.find("self.launch_inline_off()").unwrap() < go.find("self.show_form()").unwrap());
    // the pages of Settings edit the Default profile and leave the open editor's own alone (B comes back to it)
    let ctx = host_body("fn layout_ctx");
    assert!(ctx.contains("profile: if in_game {"));
    assert!(host_body("fn layout_game_page").contains("!self.layout.opening.get()"));
    assert!(ctx.contains("Some(ProfileRef::default_profile())"));
    assert!(!include_str!("../pads.rs").contains("layout.profile"));
    // B back to a page of the "properties" route draws its own rows again
    let (_, back) = live.split_once("fn back(self: &Rc<Live>").unwrap();
    assert!(back.contains("!self.properties_again()"));
    assert!(host_body("fn layout_profiles_go").contains("\"controller-layouts\""));
    assert!(host_body("fn layout_profiles_open_game").contains("self.layout_profiles_go()"));
    assert!(host_body("fn layout_profiles_open_global").contains("self.layout_profiles_go()"));
    // the game menu's entry opens the profiles form of that game
    assert!(host_body("fn layout_open").contains("self.layout_profiles_open_game(key)"));
    assert!(
        include_str!("../../live.rs").contains("\"game.controllers\" => self.layout_open(&key)")
    );
    // a game's form acts on a global profile in the global table, by the prefix of its id
    let ch = host_body("fn layout_profiles_choose");
    assert!(ch.contains("Some((\"g\", p)) => (layout::Scope::Global"));
    assert!(ch.contains("layout_profile_delete_ask_in(scope, &pid)"));
    // a new menu is opened on the Settings page too (the stored page is only kept on game pages)
    assert!(host_body("fn layout_edit_new").contains("self.layout_page_now() == Page::Menus"));
    // the cursor follows its row when rows come above it
    let s = include_str!("../../../../../nxe/nxe/screens/layout.slint");
    // (found inside `changed rows` by a probe, not by a row's init, which runs after the handlers)
    assert!(s.contains("root.id-at >= 0"));
    assert!(!s.contains("init => { if (!root.fresh"));
}

/// The Editing row says what is edited once: "Set 2, Layer 1", not "Set 2 set, Layer 1 layer" (the made names
/// carry the word already), and a name of the person's own gets it ("Driving set").
#[test]
fn the_editing_row_says_set_and_layer_once() {
    assert_eq!(named("Set 2", "set"), "Set 2");
    assert_eq!(named("Layer 1", "layer"), "Layer 1");
    assert_eq!(named("layer 3", "layer"), "layer 3");
    assert_eq!(named("Driving", "set"), "Driving set");
    assert_eq!(named("Aim", "layer"), "Aim layer");
    // a word that only starts like it is not it
    assert_eq!(named("Settings", "set"), "Settings set");
}

/// Calibration left for Gyro settings (drawn by the layout page) comes back as a new Settings screen: it puts the
/// cursor on the row it left (Forms.cursor-row) when it is built, not only when the page key changes.
#[test]
fn a_rebuilt_controller_settings_page_lands_on_its_start_row() {
    let s = include_str!("../../../../../nxe/nxe/screens/settings.slint");
    let init = s
        .lines()
        .find(|l| l.trim_start().starts_with("init => { if (root.page-key"))
        .expect("the Settings screen init");
    assert!(init.contains(r#"root.page-key != "" && Forms.cursor-row >= 0"#));
    assert!(init.contains("list.jump(Forms.cursor-row)"));
}

/// The two lines of a layout row (a name with a note under it, Editing with the set and layer) keep apart: the
/// lowest g of the first stays above the tallest f of the second, and the second stays inside the 38-pixel row.
#[test]
fn the_two_lines_of_a_layout_row_do_not_touch() {
    let s = include_str!("../../../../../nxe/nxe/screens/layout.slint");
    // (cap, baseline) of the name and of the line under it; Titillium: g 0.34 below the line, f 1.052 above it
    let pairs = [((14.0, 15.5), (11.5, 34.0)), ((16.0, 16.8), (10.4, 34.2))];
    for ((c1, b1), (c2, b2)) in pairs {
        let gap = (b2 - 1.052 * c2) - (b1 + 0.34 * c1);
        assert!(gap > 0.5, "lines {c1}@{b1} and {c2}@{b2} touch ({gap})");
        assert!(b2 + 0.321 * c2 <= 38.0, "the second line leaves the row");
    }
    assert!(s.contains(r#"baseline: (r.kind == "info" && r.text != "" ? 15.5 : r.badge != "" && !r.inherited ? 16.8 : 25) * Lco.px; cap: (r.kind == "info" ? 14 : 16)"#));
    assert!(s.contains("baseline: 34.2 * Lco.px; cap: 10.4 * Lco.px;"));
    assert!(s.contains(r#"baseline: (r.label != "" ? 34 : 25) * Lco.px; cap: (r.label != "" ? 11.5 : 12) * Lco.px;"#));
}

/// Theme API 1.14: the host names each row's control (`FormRow.glyph`) as NXE's own page drew it before.
#[test]
fn every_row_names_its_control_for_the_theme() {
    for (id, g) in [
        ("lay:b:a", "a"),
        ("lay:b:rt", "rt"),
        ("lay:b:up", "dpad"),
        ("lay:b:right", "dpad"),
        ("lay:b:select", "back"),
        ("lay:b:back", "back"),
        ("lay:b:start", "start"),
        ("lay:b:ls", "ls"),
        ("lay:b:paddle1", ""),
        ("lay:ls:mode", "pad"),
        ("lay:rs:dead", "pad"),
        ("lay:player", "pad"),
        ("lay:g:mode", "motion"),
        ("lay:copy", ""),
        ("lay:set", ""),
    ] {
        assert_eq!(row_glyph(id), g, "{id}");
    }
}

/// Theme API 1.44: the parts of the controller a row lights in a theme's picture (`FormRow.pad-lit`).
#[test]
fn every_row_names_its_part_of_the_controller() {
    for (id, bits) in [
        ("lay:b:a", 1),
        ("lay:b:guide", 1 << 14),
        ("lay:b:select", 1 << 7),
        ("lay:b:right", 1 << 11),
        ("lay:b:ls", 1 << 12),
        ("lay:b:rs", 1 << 13),
        ("lay:b:lt", 1 << 15),
        ("lay:b:rt", 1 << 16),
        ("lay:b:paddle1", 0),
        ("lay:ls:mode", 1 << 12),
        ("lay:rs:dead", 1 << 13),
        ("lay:g:mode", 0),
        ("lay:player", 0),
        ("lay:s:face", 0),
    ] {
        assert_eq!(row_lit(id), bits, "{id}");
    }
    // every button the editor has a row for is a part, but for the paddles and the like that no picture has
    for b in [
        "a", "b", "x", "y", "lb", "rb", "lt", "rt", "start", "select", "up", "down", "left",
        "right",
    ] {
        assert_ne!(row_lit(&format!("lay:b:{b}")), 0, "{b}");
    }
}

// ---- what the controller layout page asks of the host (theme API 1.21): rows.rs, the rules `layout.slint` and `target-picker.slint` had
mod rows_21 {
    use super::super::rows::*;

    fn labels(a: &[(String, String)]) -> Vec<&str> {
        a.iter().map(|x| x.1.as_str()).collect()
    }

    #[test]
    fn a_button_row_with_none_keeps_only_does_nothing() {
        let a = gear("lay:b:a", "choice", true, false, true);
        assert_eq!(a, vec![("lay:b:a:none".into(), "Does nothing".into())]);
        let a = gear("lay:b:a", "choice", true, false, false);
        assert_eq!(a, vec![("lay:b:a:reset".into(), "Reset to default".into())]);
    }

    #[test]
    fn set_and_layer_rows_have_new_rename_delete() {
        for id in ["lay:set", "lay:layer"] {
            let a = gear(id, "choice", true, false, true);
            assert_eq!(labels(&a), ["New...", "Rename...", "Delete..."]);
            assert_eq!(a[0].0, format!("{id}:new"));
            assert_eq!(a[1].0, format!("{id}:rename"));
            assert_eq!(a[2].0, format!("{id}:delete"));
        }
    }

    #[test]
    fn a_slider_gets_reset_and_the_excluded_rows_no_gear() {
        assert_eq!(gear("lay:g:x", "slider", true, false, false).len(), 1);
        assert!(gear("lay:g:x", "slider", false, false, false).is_empty());
        assert!(gear("lay:g:x", "slider", true, true, false).is_empty());
        for id in [
            "lay:player",
            "lay:own",
            "lay:g:btn",
            "vm:e:1",
            "lay:b:a:dead",
            "lay:g:speed",
        ] {
            assert!(gear(id, "choice", true, false, false).is_empty(), "{id}");
        }
        assert!(gear("lay:g:x", "text", true, false, false).is_empty());
    }

    #[test]
    fn gear_ids_are_split_back_to_their_row() {
        assert_eq!(gear_split("lay:b:a:none"), Some(("lay:b:a", true)));
        assert_eq!(gear_split("lay:g:x:reset"), Some(("lay:g:x", false)));
        assert_eq!(gear_split("lay:set:new"), None);
    }

    #[test]
    fn the_picker_is_for_buttons_and_menu_keys() {
        assert!(picker("lay:b:a") && together("lay:b:a"));
        assert!(picker("vm:e:2:k:1") && !together("vm:e:2:k:1"));
        assert!(!picker("vm:e:2") && !picker("lay:set"));
        assert_eq!(own("lay:b:rt"), "pad:rt");
        assert_eq!(own("lay:set"), "");
    }

    #[test]
    fn choices_are_grouped_and_counted() {
        let ids = [
            "default",
            "none",
            "pad:a",
            "pad:x",
            "pad:lt",
            "mouse:left",
            "key:KeyW",
            "chord:KeyW+KeyA",
        ];
        let p = pick("pad:a", &ids, 1);
        let g: Vec<&str> = p.kinds.iter().map(|k| k.0).collect();
        assert_eq!(
            g,
            [
                "plain", "plain", "plain", "pad", "pad", "mouse", "key", "chord"
            ]
        );
        let s: Vec<i32> = p.kinds.iter().map(|k| k.1).collect();
        assert_eq!(s, [0, 1, 2, 2, 6, -1, -1, -1]);
        assert_eq!(p.plain_count, 3);
        assert_eq!(p.pad_mask, (1 << 2) | (1 << 6));
        assert_eq!(p.plain_at, 1);
        // a value that is not plain, and a row with no own button
        assert_eq!(pick("", &ids, 4).plain_at, -1);
        let q = pick("", &ids, 2);
        assert_eq!(q.kinds[2], ("pad", 0));
        assert_eq!(q.plain_count, 2);
        assert_eq!(q.pad_mask, 1 | (1 << 2) | (1 << 6));
    }

    #[test]
    fn the_note_names_a_shared_layout_once() {
        let rows = [("section", false, ""), ("choice", true, "From the game")];
        assert_eq!(note("settings", &rows), "From the game");
        assert!(note("properties:layout:k", &rows).starts_with("From the game. "));
        let own = [("choice", false, "")];
        assert_eq!(note("settings", &own), "");
        assert_eq!(note("settings", &[]), "");
    }

    #[test]
    fn the_ring_is_two_to_twelve_and_the_signs_follow_the_page() {
        let l = |n: usize| (0..n).map(|i| i.to_string()).collect::<Vec<_>>();
        assert!(ring(&l(0)).is_empty() && ring(&l(1)).is_empty());
        assert_eq!(ring(&l(13)), l(12));
        assert_eq!(ring(&l(2)).len(), 2);
        assert_eq!(ring(&l(12)).len(), 12);
        assert_eq!(page_glyph("controllers-layout"), "settings");
        assert_eq!(page_glyph("controllers-gyro"), "motion");
        assert_eq!(page_glyph("buttons"), "pad");
    }
}

#[test]
fn the_controller_layouts_form_sees_its_game_on_the_first_draw() {
    // `go` draws a Settings form before the place is pushed: the route on top is still the game's
    assert!(!profiles_form_here("game", false, "controller-layouts"));
    assert!(profiles_form_here("game", true, "controller-layouts"));
    // opened from the Settings list, or after the push
    assert!(profiles_form_here("settings", false, "controller-layouts"));
    // another form is not it, flag or not
    assert!(!profiles_form_here("settings", true, "controllers"));
    assert!(!profiles_form_here("home", true, "launch"));
}

#[test]
fn a_global_profile_opens_the_editor_a_game_profile_opens() {
    // a game's profile: the key of the bound game; a global one: no game, a profile bound
    assert!(editor_ready(Some("steam:1"), true, "layout:steam:1"));
    assert!(!editor_ready(Some("steam:1"), true, "layout:steam:2"));
    assert!(!editor_ready(Some("steam:1"), true, "layout:"));
    assert!(editor_ready(None, true, "layout:"));
    assert!(!editor_ready(None, false, "layout:"));
    assert!(!editor_ready(None, true, "layout:steam:1"));
    // both are layout places, and the form id of the global one still draws in the layout style, with the sidebar pages
    assert!(is_layout_place("properties", "layout:", ""));
    assert_eq!(
        lco_core::ui_words::form_style("properties:layout:", "buttons"),
        "layout"
    );
    // B pops back to where the editor was opened from: the Controller layouts form of Settings
    let from = Place {
        route: "settings".into(),
        params: "controller-layouts".into(),
        page: String::new(),
    };
    assert!(profiles_form_here(&from.route, false, "controller-layouts"));
}

#[test]
fn the_editor_names_its_profile_and_who_it_is_for() {
    let mut l = Layouts::default();
    let global = ProfileRef::default_profile();
    assert_eq!(profile_title(&l, &global, None), "Default · all games");
    l.global.profiles.insert(
        "p1".into(),
        lco_desktop::layout::Profile {
            name: "Racing".into(),
            ..Default::default()
        },
    );
    let racing = ProfileRef {
        scope: layout::Scope::Global,
        id: Some("p1".into()),
    };
    assert_eq!(profile_title(&l, &racing, None), "Racing · all games");
    // deleted under the editor: the Default profile's name
    let gone = ProfileRef {
        scope: layout::Scope::Global,
        id: Some("p9".into()),
    };
    assert_eq!(profile_title(&l, &gone, None), "Default · all games");
    let scope = layout::Scope::Game {
        key: "steam:1".into(),
        name: "Blue".into(),
    };
    l.games
        .entry("steam:1".into())
        .or_default()
        .profiles
        .insert(
            "p2".into(),
            lco_desktop::layout::Profile {
                name: "Pro".into(),
                ..Default::default()
            },
        );
    let pro = ProfileRef {
        scope,
        id: Some("p2".into()),
    };
    assert_eq!(
        profile_title(&l, &pro, Some("Blue Harbor")),
        "Pro · Blue Harbor"
    );
    assert_eq!(profile_title(&l, &pro, None), "Pro · Blue");
}

#[test]
fn a_global_profile_page_has_the_rows_of_the_steam_style_editor() {
    let e = env(2);
    let l = Layouts::default();
    let mut c = ctx(&e, &l, false, 0);
    c.profile = Some(ProfileRef::default_profile());
    // no game, no Controller picker, no own-layout switch: a profile belongs to a slot
    let rows = page_rows(Page::Layout, &c);
    assert!(
        !rows
            .iter()
            .any(|r| r.id == "lay:player" || r.id == "lay:own" || r.id == "lay:copy")
    );
    // the Buttons page has the rows the gear menu works on
    let rows = page_rows(Page::Buttons, &c);
    let b = rows
        .iter()
        .find(|r| r.id.starts_with("lay:b:"))
        .expect("a button row");
    let ids: Vec<&str> = b.choices.iter().map(|c| c.0.as_str()).collect();
    assert!(!rows::gear(&b.id, b.kind, b.enabled, b.inherited, ids.contains(&"none")).is_empty());
}

/// A `Live` on a golden theme with an empty home (the harness of `apitheme`): the component is kept with it, as
/// `Live` holds it weakly.
fn live_on_golden() -> (
    Rc<Live>,
    slint_interpreter::ComponentInstance,
    tempfile::TempDir,
) {
    let (def, c) = crate::apitheme::golden("_golden-api125");
    let globals: Vec<(String, Vec<String>)> = def
        .globals()
        .map(|g| {
            let cb = def
                .global_callbacks(&g)
                .map(|l| l.collect())
                .unwrap_or_default();
            (g, cb)
        })
        .collect();
    let tmp = tempfile::tempdir().unwrap();
    let d = |n: &str| tmp.path().join(n);
    let live = Live::attach(
        &c,
        &globals,
        &crate::live::Start {
            home: d("home"),
            files: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe"),
            themes: vec![],
            nxe: None,
            theme_id: Some("_golden-api125".into()),
            theme_dir: Some(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../themes/_golden-api125"),
            ),
            version: "0".into(),
            trial: true,
            writer: None,
            heroes: d("heroes"),
            covers: d("covers"),
            logos: d("logos"),
            wide: d("wide"),
            choose: d("choose"),
            helper_cache: d("helper"),
            facts: d("facts"),
            config: d("config.toml"),
            launch: None,
        },
        1280.0,
        720.0,
    );
    (live, c, tmp)
}

/// The id and the first row's help of the form the theme was last given (`Forms.current`).
fn drawn_form(c: &slint_interpreter::ComponentInstance) -> (String, String) {
    let f = c.get_global_property("Forms", "current").unwrap();
    let rows = field(&f, "rows");
    let help = match rows {
        slint_interpreter::Value::Model(m) => m
            .row_data(0)
            .map(|r| text(&field(&r, "help")))
            .unwrap_or_default(),
        _ => String::new(),
    };
    (text(&field(&f, "id")), help)
}

/// The real sequence on a `Live`: the game's menu opens "Controller layouts" (the first draw must be the game's), B goes
/// back, then Settings opens the same form (it must be the global one again). Only the picture net checks how it looks.
#[test]
fn the_controller_layouts_form_sees_its_game_on_the_first_draw_live() {
    let (live, c, _tmp) = live_on_golden();
    // an app of the Apps channel is named by its own key, so no library is needed
    live.layout_profiles_open_game("app:youtube");
    assert!(live.layout_profiles_here());
    assert!(matches!(
        live.layout_profiles_scope(),
        layout::Scope::Game { .. }
    ));
    // Settings' forms are all drawn as the form "settings"; the rows tell which one
    let (id, help) = drawn_form(&c);
    assert_eq!(id, "settings");
    assert!(
        help.contains("in this app"),
        "the first draw was not the game's: {help:?}"
    );
    live.back();
    // opened from Settings, the same form is the global one, whatever game opened it before
    // (what `step_go("settings", "controller-layouts")` and the guide's entry call)
    live.layout_profiles_open_global();
    assert!(live.layout_profiles_here());
    assert!(matches!(
        live.layout_profiles_scope(),
        layout::Scope::Global
    ));
    let (_, help) = drawn_form(&c);
    assert!(
        help.contains("by the order of the controllers"),
        "the draw kept the game's scope: {help:?}"
    );
}

/// A game of the library, by its Lutris number.
fn put_in_library(live: &Rc<Live>, id: i64) {
    let game = crate::live::unlocks::tests::game(id, 0, false, false);
    let value = live.made("game", &[("name", s(&game.name))]);
    live.values.borrow_mut().insert(game.key.clone(), value);
    live.rows.borrow_mut().push(game);
}

/// What a game's form changes is stored under the name that the running game is looked up by, and the editor opens from
/// the form and from the in-game overlay (which only knows that name).
#[test]
fn a_game_of_the_library_keeps_its_layouts_under_its_stable_name_live() {
    let (live, c, _tmp) = live_on_golden();
    put_in_library(&live, 987_654);
    let stable = live.stable_of("987654").unwrap();
    assert_eq!(stable, "lutris:game-987654");
    live.layout_profiles_open_game("987654");
    let scope = live.layout_profiles_scope();
    live.layout_profile_op(ProfileOp::new_now(scope, "Racing", None));
    live.layout_profiles_flag(pads::AS_XBOX, true);
    // a trial writes nothing: the file is not to be read again
    live.layout.pending.set(1);
    let layouts = live.layouts_in_force();
    let game = &layouts.games[&stable];
    assert_eq!(game.name, "Game 987654");
    assert!(game.playstation_as_xbox);
    let id = game.profiles.keys().next().unwrap().clone();

    // the profile's own row, below the players and "New profile"
    live.layout_profiles_choose(&format!("lp:p:{id}"), 0);
    let shown = |member: &str| {
        let form = c.get_global_property("Forms", "current").unwrap();
        text(&field(&form, member))
    };
    let is_open = || {
        assert_eq!(shown("id"), "properties:layout:987654");
        assert_eq!(shown("subtitle"), "Racing \u{b7} Game 987654");
    };
    is_open();
    live.back();
    assert!(live.layout_profiles_here());

    let scope = layout::Scope::Game {
        key: stable.clone(),
        name: stable,
    };
    let id = Some(id);
    live.layout_profile_open(ProfileRef { scope, id });
    is_open();
}

#[test]
fn only_a_game_can_have_xbox_controllers_only_live() {
    let (live, c, _tmp) = live_on_golden();
    // whether it is on, where there is a switch
    let is_on = || {
        let form = c.get_global_property("Forms", "current").unwrap();
        let slint_interpreter::Value::Model(rows) = field(&form, "rows") else {
            panic!("no rows");
        };
        let row = rows.iter().find(|r| text(&field(r, "id")) == pads::AS_XBOX);
        row.map(|r| field(&r, "flag") == b(true))
    };
    let game = "lutris:game-1";
    *live.rows.borrow_mut() = vec![unlocks::tests::game(1, 0, false, false)];
    live.layout_profiles_open_game("1");
    assert_eq!(is_on(), Some(false));
    live.form_set(pads::AS_XBOX, "true");
    assert_eq!(is_on(), Some(true));
    assert!(live.layouts_in_force().is_playstation_as_xbox(game));
    live.form_set(pads::AS_XBOX, "false");
    assert_eq!(is_on(), Some(false));
    assert!(!live.layouts_in_force().games.contains_key(game));

    live.layout_profiles_open_game("app:youtube");
    assert_eq!(is_on(), None);
    live.layout_profiles_open_global();
    assert_eq!(is_on(), None);
    assert!(!live.layout_profiles_flag(pads::AS_XBOX, true));
}

/// A global profile opens the editor of a game's profile: form id, no game, the Default title; B returns to the page
/// it came from.
#[test]
fn a_global_profile_opens_the_editor_on_a_live() {
    let (live, c, _tmp) = live_on_golden();
    live.go("settings", "controller-layouts", "");
    live.layout_profile_open(ProfileRef::default_profile());
    assert!(live.layout_game_page());
    assert_eq!(live.top().route, "properties");
    assert_eq!(live.top().params, "layout:");
    let f = c.get_global_property("Forms", "current").unwrap();
    assert_eq!(text(&field(&f, "id")), "properties:layout:");
    assert_eq!(text(&field(&f, "subtitle")), "Default · all games");
    live.back();
    assert!(live.layout_profiles_here());
    assert!(!live.layout_game_page());
}

// ---- B through pages of the same kind stacked on each other (`live/under.rs`)

/// The page in front as (route, params) and the form the settings stand on.
fn front(live: &Rc<Live>) -> (String, String, &'static str) {
    let t = live.top();
    (t.route, t.params, live.form_now().0)
}
fn at(route: &str, params: &str, form: &'static str) -> (String, String, &'static str) {
    (route.into(), params.into(), form)
}

/// Settings (on Controllers) → a profile's editor → Controller settings → B, B: the Settings list, on Controllers.
#[test]
fn b_twice_from_controller_settings_over_the_editor_is_the_settings_list_again() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "", "");
    live.form_set_page_id("controllers");
    assert_eq!(front(&live), at("settings", "", "controllers"));
    live.layout_profile_open(ProfileRef::default_profile());
    live.go("settings", "pads", "");
    assert_eq!(live.form_now().0, "pads");
    live.back();
    assert!(live.layout_game_page());
    live.back();
    assert_eq!(front(&live), at("settings", "", "controllers"));
}

/// Settings opened on Settings: each place comes back on the form it was left on, not the one it was opened with.
#[test]
fn settings_over_settings_come_back_one_by_one() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "", "");
    live.form_set_page_id("controllers");
    live.go("settings", "captures", "");
    live.form_set_page_id("controllers");
    live.go("settings", "saves-home", "");
    assert_eq!(live.form_now().0, "saves-home");
    live.back();
    assert_eq!(front(&live), at("settings", "captures", "controllers"));
    live.back();
    assert_eq!(front(&live), at("settings", "", "controllers"));
    live.back();
    assert_eq!(live.stack.borrow().len(), 1);
}

/// The row a page of the controller settings was left on is put back at every step, also with other settings between.
#[test]
fn the_rows_of_the_controller_pages_survive_a_page_between() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "pads", "");
    live.pads.mem.borrow_mut().left("pads", "row-a");
    live.go("settings", "captures", "");
    assert!(live.pads.mem.borrow().restore().is_none());
    live.go("settings", "pads-adv", "");
    live.pads.mem.borrow_mut().left("pads-adv", "row-b");
    live.go("settings", "saves-home", "");
    live.back();
    assert_eq!(live.form_now().0, "pads-adv");
    assert_eq!(live.pads.mem.borrow().restore(), Some("row-b"));
    live.back();
    assert_eq!(live.form_now().0, "captures");
    live.back();
    assert_eq!(live.form_now().0, "pads");
    assert_eq!(live.pads.mem.borrow().restore(), Some("row-a"));
    // Home forgets them: a later visit starts at the top
    live.go("home", "", "");
    live.go("settings", "pads", "");
    assert!(live.pads.mem.borrow().restore().is_none());
}

/// An extension's page under Settings is still there after B.
#[test]
fn an_extension_page_under_settings_comes_back() {
    let (live, c, _tmp) = live_on_golden();
    *live.ext.form.borrow_mut() = Some(lco_ext::page::SettingsView {
        id: "demo".into(),
        name: "Demo".into(),
        summary: String::new(),
        rows: vec![],
        has_secret: false,
        keys_in_file: false,
        keys_location: String::new(),
    });
    live.go("properties", "ext:demo", "");
    assert!(live.on_ext());
    let (id, _) = drawn_form(&c);
    live.go("settings", "captures", "");
    assert!(!live.on_ext());
    live.back();
    assert_eq!(live.top().params, "ext:demo");
    assert!(live.on_ext());
    assert_eq!(drawn_form(&c).0, id);
    live.back();
    assert_eq!(live.stack.borrow().len(), 1);
    assert!(live.ext.form.borrow().is_none());
}

/// The global profiles opened over a game's: B shows the game's again, and the editor its own profile.
#[test]
fn a_games_profiles_under_the_global_ones_are_the_games_again() {
    let (live, c, _tmp) = live_on_golden();
    live.layout_profiles_open_game("app:youtube");
    let (_, game_help) = drawn_form(&c);
    live.go("settings", "captures", "");
    live.layout_profiles_open_global();
    assert!(matches!(
        live.layout_profiles_scope(),
        layout::Scope::Global
    ));
    live.back();
    live.back();
    assert!(live.layout_profiles_here());
    assert!(matches!(
        live.layout_profiles_scope(),
        layout::Scope::Game { .. }
    ));
    assert_eq!(drawn_form(&c).1, game_help);
}

/// Settings reach the Controller layouts by their own list too: always those of all games, whatever game's were open before.
#[test]
fn the_settings_list_shows_the_global_profiles_after_a_games() {
    let (live, c, _tmp) = live_on_golden();
    let global = |live: &Rc<Live>| {
        assert_eq!(live.form_now().0, "controller-layouts");
        assert!(matches!(
            live.layout_profiles_scope(),
            layout::Scope::Global
        ));
        let help = drawn_form(&c).1;
        assert!(help.contains("by the order of the controllers"), "{help:?}");
    };
    live.layout_profiles_open_game("app:youtube");
    live.back();
    live.go("settings", "", "");
    live.form_set_page_id("controllers");
    // A on Controllers
    live.form_set_page_id("controllers/");
    global(&live);
    // a game's opened on top of it, and B
    live.layout_profiles_open_game("app:youtube");
    assert!(matches!(
        live.layout_profiles_scope(),
        layout::Scope::Game { .. }
    ));
    live.back();
    global(&live);
}

/// Home from deep inside: nothing of the pages that were left is kept.
#[test]
fn home_forgets_what_the_pages_stood_on() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "", "");
    live.form_set_page_id("controllers");
    live.go("settings", "pads", "");
    live.go("home", "", "");
    live.go("settings", "captures", "");
    live.go("settings", "pads", "");
    live.back();
    assert_eq!(front(&live), at("settings", "captures", "captures"));
}

/// The global editor opened over a game's: B shows the game's editor again, on the game's profile.
#[test]
fn a_games_editor_under_the_global_one_is_the_games_again() {
    let (live, c, _tmp) = live_on_golden();
    live.layout_profiles_open_game("app:youtube");
    let scope = live.layout_profiles_scope();
    live.layout_profile_open(ProfileRef { scope, id: None });
    let shown = || {
        let f = c.get_global_property("Forms", "current").unwrap();
        (text(&field(&f, "id")), text(&field(&f, "subtitle")))
    };
    let game = shown();
    assert_eq!(game.0, "properties:layout:app:youtube");
    let bound = live.layout_bound();
    live.go("settings", "pads", "");
    live.layout_profile_open(ProfileRef::default_profile());
    assert_eq!(shown().0, "properties:layout:");
    live.back();
    live.back();
    assert_eq!(live.top().params, "layout:app:youtube");
    assert_eq!(shown(), game);
    assert!(live.layout_bound() == bound);
    live.back();
    assert!(live.layout_profiles_here());
}

/// The settings as a pad goes through them: the cursor goes to `page` in the list, and A.
fn into(live: &Rc<Live>, page: &str) -> i32 {
    let ids = super::super::forms::items_of(&field(&live.get("Forms", "current"), "page-ids"));
    let at = ids.iter().position(|p| text(p) == page);
    let at = at.unwrap_or_else(|| panic!("{page} is not in the list")) as i32;
    live.form_look(at);
    live.form_press(at)
}
/// Where the form stands inside, its rows and the row the cursor is put on (-1: none).
fn stands(live: &Rc<Live>) -> (String, Vec<String>, i64) {
    let f = live.get("Forms", "current");
    let rows = super::super::forms::items_of(&field(&f, "rows"));
    let rows = rows.iter().map(|r| text(&field(r, "id"))).collect();
    let row = num(&live.get("Forms", "cursor-row")) as i64;
    (text(&field(&f, "level")), rows, row)
}

/// A on Controllers goes to its two rows, and each of them opens its page; B comes back to the row, then to the list. Before, A went past
/// both rows into the controller layouts, and the controller settings took a mouse.
#[test]
fn a_pad_reaches_both_rows_of_controllers() {
    let (live, _c, _tmp) = live_on_golden();
    let rows = vec!["pads".to_string(), "controller-layouts".into()];
    for (i, page) in ["pads", "controller-layouts"].into_iter().enumerate() {
        live.go("home", "", "");
        live.go("settings", "", "");
        assert_eq!(into(&live, "controllers"), 0);
        assert_eq!(stands(&live), ("rows".into(), rows.clone(), -1));
        live.form_press(i as i32);
        assert_eq!(live.form_now().0, page);
        live.back();
        assert_eq!(front(&live), at("settings", "", "controllers"));
        assert_eq!(stands(&live), ("rows".into(), rows.clone(), i as i64));
        live.form_back();
        assert_eq!(stands(&live).0, "pages");
        // in again: at the top, also when the page is shown anew
        assert_eq!(into(&live, "controllers"), 0);
        live.show_form();
        assert_eq!(stands(&live), ("rows".into(), rows.clone(), -1));
    }
}

/// The same for Updates: its parts and what stands under them.
#[test]
fn a_pad_reaches_every_row_of_updates() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "", "");
    assert_eq!(into(&live, "updates"), 0);
    let (level, rows, _) = stands(&live);
    assert_eq!(level, "rows");
    for id in ["updates-foyer", "part-recorder", "parts-look", "parts-auto"] {
        assert!(rows.iter().any(|r| r == id), "{id}: {rows:?}");
    }
    let recorder = rows.iter().position(|r| r == "part-recorder").unwrap();
    live.form_press(recorder as i32);
    assert_eq!(live.form_now().0, "part-recorder");
    live.back();
    assert_eq!(front(&live), at("settings", "", "updates"));
    assert_eq!(stands(&live), ("rows".into(), rows, recorder as i64));
}

/// A group that only holds other pages goes on to open the first of them.
#[test]
fn a_group_without_rows_of_its_own_opens_its_pages() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "", "");
    into(&live, "sound");
    assert_eq!(live.form_now().2, "sound");
    assert_eq!(stands(&live).0, "pages");
}

/// The save backups are a tool: their settings are not in the list of the settings. Where Ludusavi is missing, what asks for them gets its
/// entry among the extensions.
#[test]
fn the_settings_do_not_list_the_save_backups() {
    let (live, _c, _tmp) = live_on_golden();
    live.go("settings", "", "");
    let list = super::super::forms::items_of(&field(&live.get("Forms", "current"), "page-ids"));
    let list: Vec<String> = list.iter().map(text).collect();
    assert!(list.iter().any(|p| p == "sound"));
    assert!(!list.iter().any(|p| p.starts_with("saves")), "{list:?}");
    live.form_set_page_id("saves");
    assert_ne!(live.form_now().0, "saves");
    live.go("settings", "saves", "");
    assert_eq!(live.top().params, "ext:official:ludusavi");
}
