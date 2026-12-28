use super::*;
use lco_desktop::inputplumber::Pad;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn state(on: usize) -> Answer {
    let pads = (0..on)
        .map(|i| Pad {
            path: format!("/p/{i}"),
            name: format!("P{i}"),
            key: format!("k{i}"),
            on: true,
            wireless: false,
            rumble: true,
            ..Pad::default()
        })
        .collect();
    Ok(State {
        managing: true,
        pads,
    })
}

/// Past the release and the send, waiting for the answer.
fn sent(job: Job, t0: Instant) -> Change {
    let mut c = Change::new(job, t0);
    assert!(matches!(c.step(t0, false, None), Step::Send(_)));
    c
}

#[test]
fn send_fails_and_the_menu_comes_back_with_an_error() {
    let t0 = Instant::now();
    let mut c = sent(Job::On("/p/0".into(), true), t0);
    c.send_failed(t0);
    assert_eq!(c.step(t0, false, None), Step::Rescan);
    assert_eq!(c.found(t0, 1), Step::Done(Some(Err(NOT_ANSWERING.into()))));
}

#[test]
fn no_answer_in_ten_seconds_is_an_error() {
    let t0 = Instant::now();
    let mut c = sent(Job::On("/p/0".into(), true), t0);
    assert_eq!(c.step(t0 + ms(9_999), false, None), Step::Wait);
    assert_eq!(c.step(t0 + ms(10_000), false, None), Step::Rescan);
    assert_eq!(
        c.found(t0 + ms(10_000), 2),
        Step::Done(Some(Err(NOT_ANSWERING.into())))
    );
}

#[test]
fn held_buttons_wait_two_seconds_at_most() {
    let t0 = Instant::now();
    let mut c = Change::new(Job::State, t0);
    assert_eq!(c.step(t0 + ms(1_999), true, None), Step::Wait);
    assert_eq!(c.step(t0 + ms(2_000), true, None), Step::Send(Job::State));
    let mut c = Change::new(Job::State, t0);
    assert_eq!(c.step(t0 + ms(10), false, None), Step::Send(Job::State));
}

#[test]
fn no_pads_then_pads_after_a_second_is_done() {
    let t0 = Instant::now();
    let mut c = sent(Job::Order(vec![]), t0);
    assert_eq!(c.step(t0 + ms(1_200), false, Some(state(1))), Step::Rescan);
    let mut t = t0 + ms(1_200);
    assert_eq!(c.found(t, 0), Step::Wait);
    assert_eq!(c.step(t + ms(149), false, None), Step::Wait);
    t += ms(1_000);
    assert_eq!(c.step(t, false, None), Step::Rescan);
    assert_eq!(c.found(t, 1), Step::Done(Some(state(1))));
}

#[test]
fn no_pad_in_three_seconds_closes() {
    let t0 = Instant::now();
    let mut c = sent(Job::On("/p/0".into(), true), t0);
    assert_eq!(c.step(t0, false, Some(state(1))), Step::Rescan);
    let mut t = t0;
    loop {
        match c.found(t, 0) {
            Step::Wait => {}
            Step::Close => break,
            s => panic!("{s:?}"),
        }
        t += RESCAN_EVERY;
        assert!(t < t0 + RESCAN_LIMIT + RESCAN_EVERY);
        assert_eq!(c.step(t, false, None), Step::Rescan);
    }
    assert!(t >= t0 + RESCAN_LIMIT);
}

#[test]
fn fewer_pads_than_on_keeps_trying_then_accepts() {
    let t0 = Instant::now();
    let mut c = sent(Job::On("/p/0".into(), true), t0);
    assert_eq!(c.step(t0, false, Some(state(2))), Step::Rescan);
    assert_eq!(c.found(t0, 1), Step::Wait);
    assert_eq!(c.found(t0 + ms(2_900), 1), Step::Wait);
    assert_eq!(c.found(t0 + ms(3_000), 1), Step::Done(Some(state(2))));
    // with both back in time it is done at once
    let mut c = sent(Job::On("/p/0".into(), true), t0);
    c.step(t0, false, Some(state(2)));
    assert_eq!(c.found(t0, 1), Step::Wait);
    assert_eq!(c.found(t0 + ms(150), 2), Step::Done(Some(state(2))));
}

#[test]
fn an_error_or_a_disconnect_wants_any_pad() {
    let t0 = Instant::now();
    let mut c = sent(Job::Off("/p/0".into()), t0);
    c.step(t0, false, Some(state(3)));
    assert_eq!(c.found(t0, 1), Step::Done(Some(state(3))));
    let mut c = sent(Job::On("/p/0".into(), true), t0);
    c.step(t0, false, Some(Err("boom".into())));
    assert_eq!(c.found(t0, 1), Step::Done(Some(Err("boom".into()))));
}

#[test]
fn vanished_pads_rescan_without_an_answer() {
    let t0 = Instant::now();
    // one of several gone: first look after 300 ms
    let mut c = Change::rescan(t0, VANISH_DELAY, RESCAN_LIMIT);
    assert_eq!(c.step(t0 + ms(299), false, None), Step::Wait);
    assert_eq!(c.step(t0 + ms(300), false, None), Step::Rescan);
    assert_eq!(c.found(t0 + ms(300), 2), Step::Done(None));
    // ...and if all were mid-recreation then, it keeps looking instead of closing
    let mut c = Change::rescan(t0, VANISH_DELAY, RESCAN_LIMIT);
    assert_eq!(c.step(t0 + ms(300), false, None), Step::Rescan);
    assert_eq!(c.found(t0 + ms(300), 0), Step::Wait);
    assert_eq!(c.step(t0 + ms(450), false, None), Step::Rescan);
    assert_eq!(c.found(t0 + ms(450), 1), Step::Done(None));
    // all gone: every 150 ms for 3 s, then close
    let mut c = Change::rescan(t0, RESCAN_EVERY, RESCAN_LIMIT);
    assert_eq!(c.step(t0 + ms(150), false, None), Step::Rescan);
    assert_eq!(c.found(t0 + ms(150), 0), Step::Wait);
    assert_eq!(c.found(t0 + ms(3_000), 0), Step::Close);
}

#[test]
fn the_hold_exits_to_the_console_in_every_stage() {
    let t0 = Instant::now();
    let release = Change::new(Job::State, t0);
    let waiting = sent(Job::State, t0);
    let mut scanning = sent(Job::State, t0);
    scanning.send_failed(t0);
    for c in [
        release,
        waiting,
        scanning,
        Change::rescan(t0, RESCAN_EVERY, RESCAN_LIMIT),
    ] {
        assert_eq!(c.on_hold(), EXIT_TO_CONSOLE);
    }
}

#[test]
fn a_new_or_missing_input_node_is_a_change() {
    let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let mut w = NodeWatch::default();
    assert!(
        !w.changed(set(&["event1", "event2"])),
        "the first look is the baseline"
    );
    assert!(!w.changed(set(&["event1", "event2"])));
    assert!(
        w.changed(set(&["event1", "event2", "event7"])),
        "plugged in"
    );
    assert!(!w.changed(set(&["event1", "event2", "event7"])));
    assert!(w.changed(set(&["event1", "event7"])), "gone");
    w.reset();
    assert!(
        !w.changed(set(&["event3"])),
        "after a reset it is a baseline again"
    );
}
