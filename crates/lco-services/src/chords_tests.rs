use super::*;

use lco_desktop::inputplumber::{Fake, Pad};

use std::cell::RefCell;

fn set(b: &[PadButton]) -> BTreeSet<PadButton> {
    b.iter().copied().collect()
}

fn table() -> gc::ChordTable {
    gc::default_table()
}

#[test]
fn a_tap_of_guide_opens_the_guide_when_the_console_is_in_front() {
    let mut d = Driver::default();
    let t = table();
    let p = d.step(&set(&[PadButton::Guide]), &t, true, true);
    assert_eq!(p, Plan::default());
    let p = d.step(&set(&[]), &t, true, true);
    assert!(p.open_guide && p.fire.is_empty());
}

#[test]
fn the_guide_press_that_woke_attract_mode_opens_no_guide() {
    let mut d = Driver::default();
    let t = table();
    // `PadEvent::Guide` ended attract mode, then the held set follows
    d.woke_by_guide();
    d.step(&set(&[PadButton::Guide]), &t, true, true);
    let p = d.step(&set(&[]), &t, true, true);
    assert!(!p.open_guide);
    // the next press is a normal one
    d.step(&set(&[PadButton::Guide]), &t, true, true);
    assert!(d.step(&set(&[]), &t, true, true).open_guide);
}

#[test]
fn a_tap_with_a_game_in_front_opens_no_guide_here() {
    // the overlay's own press takes it
    let mut d = Driver::default();
    let t = table();
    d.step(&set(&[PadButton::Guide]), &t, true, false);
    let p = d.step(&set(&[]), &t, true, false);
    assert!(!p.open_guide);
}

#[test]
fn a_partner_fires_once_and_swallows_the_hold() {
    let mut d = Driver::default();
    let t = table();
    d.step(&set(&[PadButton::Guide]), &t, true, false);
    let p = d.step(&set(&[PadButton::Guide, PadButton::Rb]), &t, true, false);
    assert_eq!(p.fire.len(), 1);
    assert!(p.swallow);
    // held on for a second: no new event, still swallowed
    let p = d.step(&set(&[PadButton::Guide, PadButton::Rb]), &t, true, false);
    assert!(p.fire.is_empty() && p.swallow);
    // partner then Guide let go: the guide does not open
    let p = d.step(&set(&[PadButton::Guide]), &t, true, false);
    assert!(p.fire.is_empty() && !p.open_guide);
    let p = d.step(&set(&[]), &t, true, false);
    assert!(!p.open_guide && !p.swallow);
}

#[test]
fn chords_off_never_fire_and_leave_the_guide_to_the_pad_event() {
    let mut d = Driver::default();
    let t = table();
    d.step(&set(&[PadButton::Guide]), &t, false, true);
    let p = d.step(&set(&[PadButton::Guide, PadButton::Rb]), &t, false, true);
    assert_eq!(p, Plan::default());
    let p = d.step(&set(&[]), &t, false, true);
    assert_eq!(p, Plan::default());
}

#[test]
fn a_partner_without_guide_is_a_plain_button() {
    let mut d = Driver::default();
    let t = table();
    let p = d.step(&set(&[PadButton::Rb]), &t, true, true);
    assert_eq!(p, Plan::default());
}

#[test]
fn a_hold_partner_starts_the_timer_and_fires_when_it_runs_out() {
    let mut d = Driver::default();
    let t = table();
    d.step(&set(&[PadButton::Guide]), &t, true, false);
    let p = d.step(&set(&[PadButton::Guide, PadButton::Y]), &t, true, false);
    assert_eq!(p.hold_start, Some(ChordAction::ControllerOff));
    assert!(p.fire.is_empty(), "nothing runs on the press");
    assert!(p.swallow, "the press is a chord all the same");
    // still held when the timer runs out: the action, once
    assert_eq!(d.hold_elapsed(), Some(ChordAction::ControllerOff));
    assert_eq!(d.hold_elapsed(), None);
    // the release afterwards is quiet
    let p = d.step(&set(&[PadButton::Guide]), &t, true, false);
    assert!(!p.hold_stop && p.fire.is_empty());
    let p = d.step(&set(&[]), &t, true, false);
    assert!(!p.open_guide);
}

#[test]
fn a_hold_let_go_early_stops_the_timer_and_runs_nothing() {
    let mut d = Driver::default();
    let t = table();
    d.step(&set(&[PadButton::Guide]), &t, true, true);
    d.step(&set(&[PadButton::Guide, PadButton::Y]), &t, true, true);
    // Y up first
    let p = d.step(&set(&[PadButton::Guide]), &t, true, true);
    assert!(p.hold_stop);
    assert_eq!(d.hold_elapsed(), None);
    // the guide does not open on a swallowed tap
    let p = d.step(&set(&[]), &t, true, true);
    assert!(!p.open_guide);
    // Guide up first, Y still down
    d.step(&set(&[PadButton::Guide]), &t, true, true);
    d.step(&set(&[PadButton::Guide, PadButton::Y]), &t, true, true);
    let p = d.step(&set(&[PadButton::Y]), &t, true, true);
    assert!(p.hold_stop && !p.open_guide);
    assert_eq!(d.hold_elapsed(), None);
    // a pad that went away in the hold
    d.step(&set(&[]), &t, true, true);
    d.step(&set(&[PadButton::Guide]), &t, true, true);
    d.step(&set(&[PadButton::Guide, PadButton::Y]), &t, true, true);
    d.reset();
    assert_eq!(d.hold_elapsed(), None);
}

#[derive(Default)]
struct Spy(RefCell<Vec<String>>);
impl pad_actions::Runner for Spy {
    fn which(&self, _: &str) -> bool {
        true
    }
    fn run(&self, prog: &str, args: &[String]) -> Result<(), String> {
        self.0
            .borrow_mut()
            .push(format!("{prog} {}", args.join(" ")));
        Ok(())
    }
}

#[test]
fn actions_go_through_the_runner_and_the_quit_is_the_hosts() {
    let spy = Spy::default();
    let f = Fake::new(Fake::demo());
    let home = std::env::temp_dir();
    let then = run_action(ChordAction::Mute, &spy, &f, None, &home, "x");
    assert!(matches!(then, Then::Toast(Some(_))));
    assert_eq!(spy.0.borrow().len(), 1);
    assert_eq!(
        run_action(ChordAction::QuitGame, &spy, &f, None, &home, "x"),
        Then::Quit
    );
    assert_eq!(
        run_action(ChordAction::None, &spy, &f, None, &home, "x"),
        Then::Toast(None)
    );
    assert_eq!(
        run_action(ChordAction::SaveClip, &spy, &f, None, &home, "x"),
        Then::SaveClip
    );
    // no pad known: a toast, not a guess
    let off = run_action(
        ChordAction::ControllerOff,
        &spy,
        &f,
        None::<&Pad>,
        &home,
        "x",
    );
    assert_eq!(off, Then::Toast(Some("No controller to turn off".into())));
}
