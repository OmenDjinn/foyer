use super::*;
use ChordButton as B;

fn run(evs: &[Ev], enabled: bool) -> (Vec<Out>, ChordState) {
    let t = default_table();
    let mut s = ChordState::default();
    let outs = evs
        .iter()
        .map(|e| on_event(&mut s, *e, &t, enabled))
        .collect();
    (outs, s)
}

#[test]
fn tokens_round_trip() {
    for b in ChordButton::ALL {
        assert_eq!(ChordButton::from_token(b.token()), Some(b));
    }
    for a in ChordAction::ALL {
        assert_eq!(ChordAction::from_token(a.token()), Some(a));
    }
    assert_eq!(ChordButton::from_token("guide"), None);
    assert_eq!(ChordAction::from_token("nope"), None);
    let toks: Vec<_> = ChordButton::ALL.iter().map(|b| b.token()).collect();
    assert_eq!(
        toks,
        [
            "a", "b", "x", "y", "lb", "rb", "up", "down", "left", "right", "start", "select"
        ]
    );
    assert_eq!(ChordAction::QuitGame.token(), "quit_game");
    assert_eq!(ChordAction::ControllerOff.token(), "controller_off");
    assert_eq!(ChordAction::SaveClip.token(), "save_clip");
    assert_eq!(ChordAction::SaveClip.label(), "Save what just happened");
    assert!(!ChordAction::SaveClip.held());
    assert_eq!(
        ChordAction::ControllerOff.label(),
        "Turn off this controller (hold)"
    );
    assert!(ChordAction::ControllerOff.held());
    assert!(
        ChordAction::ALL
            .iter()
            .all(|a| !a.held() || *a == ChordAction::ControllerOff)
    );
    assert_eq!(ChordAction::QuitGame.label(), "Quit game (asks first)");
    assert_eq!(ChordAction::Screenshot.label(), "Take screenshot");
    assert_eq!(ChordAction::None.label(), "Nothing");
    assert_eq!(ChordAction::Mute.label(), "Mute / unmute");
}

#[test]
fn defaults() {
    let t = default_table();
    assert_eq!(t.len(), 12);
    assert_eq!(action_for(&t, B::Rb), ChordAction::Screenshot);
    assert_eq!(action_for(&t, B::B), ChordAction::QuitGame);
    assert_eq!(action_for(&t, B::Up), ChordAction::VolumeUp);
    assert_eq!(action_for(&t, B::Down), ChordAction::VolumeDown);
    assert_eq!(action_for(&t, B::Y), ChordAction::ControllerOff);
    assert_eq!(action_for(&t, B::X), ChordAction::SaveClip);
    assert_eq!(action_for(&t, B::A), ChordAction::None);
    assert_eq!(table_from_pairs(&[]), t);
}

#[test]
fn table_from_pairs_overrides_and_skips_unknown() {
    let p = |a: &str, b: &str| (a.to_string(), b.to_string());
    let t = table_from_pairs(&[
        p("a", "mute"),
        p("rb", "none"),
        p("zz", "mute"),
        p("x", "bogus"),
        p("lb", "volume_up"),
        p("lb", "volume_down"),
    ]);
    assert_eq!(t.len(), 12);
    assert_eq!(action_for(&t, B::A), ChordAction::Mute);
    assert_eq!(action_for(&t, B::Rb), ChordAction::None);
    // an unknown action leaves the default (X saves what just happened)
    assert_eq!(action_for(&t, B::X), ChordAction::SaveClip);
    assert_eq!(action_for(&t, B::Lb), ChordAction::VolumeDown);
    assert_eq!(action_for(&t, B::B), ChordAction::QuitGame);
}

#[test]
fn tap_opens_on_release() {
    let (o, s) = run(&[Ev::GuideDown, Ev::GuideUp], true);
    assert_eq!(o, [Out::None, Out::OpenGuide]);
    assert!(!s.consumed() && !s.armed());
}

#[test]
fn chord_fires_and_release_does_not_open() {
    let (o, s) = run(
        &[
            Ev::GuideDown,
            Ev::Button(B::Rb, true),
            Ev::Button(B::Rb, false),
            Ev::GuideUp,
        ],
        true,
    );
    assert_eq!(
        o,
        [
            Out::None,
            Out::Fire(ChordAction::Screenshot),
            Out::None,
            Out::None
        ]
    );
    assert!(s.consumed());
}

#[test]
fn disabled_opens_on_press() {
    let (o, _) = run(
        &[
            Ev::GuideDown,
            Ev::Button(B::Rb, true),
            Ev::Button(B::Rb, false),
            Ev::GuideUp,
        ],
        false,
    );
    assert_eq!(o, [Out::OpenGuide, Out::None, Out::None, Out::None]);
}

#[test]
fn nothing_partner_swallows_the_tap() {
    let (o, s) = run(&[Ev::GuideDown, Ev::Button(B::A, true), Ev::GuideUp], true);
    assert_eq!(o, [Out::None, Out::None, Out::None]);
    assert!(s.consumed());
}

#[test]
fn partner_without_guide_does_nothing() {
    let (o, s) = run(&[Ev::Button(B::Rb, true), Ev::Button(B::Rb, false)], true);
    assert_eq!(o, [Out::None, Out::None]);
    assert!(!s.consumed());
}

#[test]
fn partner_held_before_guide_does_not_fire() {
    let (o, s) = run(&[Ev::Button(B::Rb, true), Ev::GuideDown, Ev::GuideUp], true);
    assert_eq!(o, [Out::None, Out::None, Out::OpenGuide]);
    assert!(!s.consumed());
}

#[test]
fn repeat_of_a_held_partner_fires_once() {
    let (o, _) = run(
        &[
            Ev::GuideDown,
            Ev::Button(B::Up, true),
            Ev::Button(B::Up, true),
            Ev::Button(B::Up, true),
            Ev::GuideUp,
        ],
        true,
    );
    assert_eq!(
        o,
        [
            Out::None,
            Out::Fire(ChordAction::VolumeUp),
            Out::None,
            Out::None,
            Out::None
        ]
    );
}

#[test]
fn two_partners_both_fire() {
    let (o, s) = run(
        &[
            Ev::GuideDown,
            Ev::Button(B::Up, true),
            Ev::Button(B::Up, false),
            Ev::Button(B::Down, true),
            Ev::GuideUp,
        ],
        true,
    );
    assert_eq!(
        o,
        [
            Out::None,
            Out::Fire(ChordAction::VolumeUp),
            Out::None,
            Out::Fire(ChordAction::VolumeDown),
            Out::None
        ]
    );
    assert!(s.consumed());
}

#[test]
fn up_pressed_again_after_release_fires_again() {
    let (o, _) = run(
        &[
            Ev::GuideDown,
            Ev::Button(B::Up, true),
            Ev::Button(B::Up, false),
            Ev::Button(B::Up, true),
        ],
        true,
    );
    assert_eq!(o[3], Out::Fire(ChordAction::VolumeUp));
}

#[test]
fn next_hold_starts_clean() {
    let t = default_table();
    let mut s = ChordState::default();
    for e in [Ev::GuideDown, Ev::Button(B::Rb, true), Ev::GuideUp] {
        on_event(&mut s, e, &t, true);
    }
    assert!(s.consumed());
    assert_eq!(on_event(&mut s, Ev::GuideDown, &t, true), Out::None);
    assert!(!s.consumed());
    // the partner is still down from before: no fire, tap still opens
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Rb, true), &t, true),
        Out::None
    );
    assert_eq!(on_event(&mut s, Ev::GuideUp, &t, true), Out::OpenGuide);
}

#[test]
fn disabled_after_arming_does_not_open_twice() {
    // chords on at the press, off at the release: armed hold still ends with one open
    let t = default_table();
    let mut s = ChordState::default();
    assert_eq!(on_event(&mut s, Ev::GuideDown, &t, true), Out::None);
    assert_eq!(on_event(&mut s, Ev::GuideUp, &t, false), Out::OpenGuide);
    // chords off at the press, on at the release: the press already opened
    assert_eq!(on_event(&mut s, Ev::GuideDown, &t, false), Out::OpenGuide);
    assert_eq!(on_event(&mut s, Ev::GuideUp, &t, true), Out::None);
}

#[test]
fn edges_from_held_sets() {
    let none = Held::NONE;
    let g = Held::from_pressed(true, []);
    let gr = Held::from_pressed(true, [B::Rb]);
    assert_eq!(edges(none, none), []);
    assert_eq!(edges(none, g), [Ev::GuideDown]);
    assert_eq!(edges(g, gr), [Ev::Button(B::Rb, true)]);
    assert_eq!(edges(gr, g), [Ev::Button(B::Rb, false)]);
    assert_eq!(edges(gr, none), [Ev::Button(B::Rb, false), Ev::GuideUp]);
    // guide up in the frame a partner comes down: the partner counts first
    assert_eq!(
        edges(g, Held::from_pressed(false, [B::B])),
        [Ev::Button(B::B, true), Ev::GuideUp]
    );
    // both at once
    assert_eq!(edges(none, gr), [Ev::GuideDown, Ev::Button(B::Rb, true)]);
}

#[test]
fn full_sequence_from_held_sets() {
    let t = default_table();
    let mut s = ChordState::default();
    let frames = [
        Held::from_pressed(true, []),
        Held::from_pressed(true, [B::B]),
        Held::from_pressed(false, [B::B]),
        Held::NONE,
    ];
    let mut prev = Held::NONE;
    let mut fired = Vec::new();
    for f in frames {
        for e in edges(prev, f) {
            match on_event(&mut s, e, &t, true) {
                Out::None => {}
                o => fired.push(o),
            }
        }
        prev = f;
    }
    assert_eq!(fired, [Out::Fire(ChordAction::QuitGame)]);
}

#[test]
fn pad_buttons_map() {
    use crate::pad_combo::PadButton as P;
    assert_eq!(ChordButton::from_pad_button(P::Back), Some(B::Select));
    assert_eq!(ChordButton::from_pad_button(P::Guide), None);
    assert_eq!(ChordButton::from_pad_button(P::Lt), None);
    let n = P::ALL
        .iter()
        .filter(|p| ChordButton::from_pad_button(**p).is_some())
        .count();
    assert_eq!(n, 12);
}

#[test]
fn a_hold_action_arms_on_the_press_and_the_host_runs_it_after_the_time() {
    let t = default_table();
    let mut s = ChordState::default();
    assert_eq!(on_event(&mut s, Ev::GuideDown, &t, true), Out::None);
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Y, true), &t, true),
        Out::Hold(ChordAction::ControllerOff)
    );
    assert_eq!(s.pending(), Some(B::Y));
    assert!(s.consumed(), "the press is a chord: the tap is swallowed");
    // a repeat of the held partner changes nothing
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Y, true), &t, true),
        Out::None
    );
    // the time ran out: the host runs it once
    assert_eq!(s.hold_elapsed(), Some(B::Y));
    assert_eq!(s.hold_elapsed(), None);
    // the release afterwards is quiet and the guide does not open
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Y, false), &t, true),
        Out::None
    );
    assert_eq!(on_event(&mut s, Ev::GuideUp, &t, true), Out::None);
}

#[test]
fn letting_the_partner_go_before_the_time_cancels_the_hold() {
    let t = default_table();
    let mut s = ChordState::default();
    on_event(&mut s, Ev::GuideDown, &t, true);
    on_event(&mut s, Ev::Button(B::Y, true), &t, true);
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Y, false), &t, true),
        Out::Cancel
    );
    assert_eq!(s.pending(), None);
    assert_eq!(s.hold_elapsed(), None, "nothing runs any more");
    // the tap stays swallowed: Guide up opens no guide
    assert_eq!(on_event(&mut s, Ev::GuideUp, &t, true), Out::None);
}

#[test]
fn letting_guide_go_before_the_time_cancels_the_hold() {
    let t = default_table();
    let mut s = ChordState::default();
    on_event(&mut s, Ev::GuideDown, &t, true);
    on_event(&mut s, Ev::Button(B::Y, true), &t, true);
    assert_eq!(on_event(&mut s, Ev::GuideUp, &t, true), Out::Cancel);
    assert_eq!(s.hold_elapsed(), None);
    // Y still down, Guide pressed again: no fire, Y was there first
    assert_eq!(on_event(&mut s, Ev::GuideDown, &t, true), Out::None);
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Y, true), &t, true),
        Out::None
    );
    assert_eq!(s.pending(), None);
}

#[test]
fn a_hold_action_on_another_button_is_a_hold_too() {
    let t = table_from_pairs(&[("a".into(), "controller_off".into())]);
    let mut s = ChordState::default();
    on_event(&mut s, Ev::GuideDown, &t, true);
    assert_eq!(
        on_event(&mut s, Ev::Button(B::A, true), &t, true),
        Out::Hold(ChordAction::ControllerOff)
    );
    // an instant partner during the hold fires as always and leaves the hold pending
    assert_eq!(
        on_event(&mut s, Ev::Button(B::Rb, true), &t, true),
        Out::Fire(ChordAction::Screenshot)
    );
    assert_eq!(s.pending(), Some(B::A));
}
