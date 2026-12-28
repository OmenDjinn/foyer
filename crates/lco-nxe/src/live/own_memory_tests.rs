use super::*;

#[test]
fn the_memory_goes_out_once_after_a_while_and_is_looked_at_again() {
    let (t, s) = (Instant::now(), Duration::from_secs);
    let mut q = Quiet::default();
    // the console or the overlay is in front, or no game runs
    assert_eq!(q.look(false, t, AFTER), Look::Nothing);
    // behind a game
    assert_eq!(q.look(true, t, AFTER), Look::Nothing);
    assert_eq!(q.look(true, t + AFTER - s(1), AFTER), Look::Nothing);
    let out = t + AFTER;
    assert_eq!(q.look(true, out, AFTER), Look::Out);
    // once, and every five minutes the question whether it has grown
    assert_eq!(q.look(true, out + s(1), AFTER), Look::Nothing);
    assert_eq!(q.look(true, out + AGAIN, AFTER), Look::Again);
    assert_eq!(q.look(true, out + AGAIN + s(1), AFTER), Look::Nothing);
    assert_eq!(q.look(true, out + AGAIN * 2, AFTER), Look::Again);
}

#[test]
fn the_time_starts_anew_when_somebody_asks_for_the_console() {
    let (t, s) = (Instant::now(), Duration::from_secs);
    let mut q = Quiet::default();
    q.look(true, t, AFTER);
    // one look in which it was not away is enough
    assert_eq!(q.look(false, t + s(19), AFTER), Look::Nothing);
    assert_eq!(q.look(true, t + s(20), AFTER), Look::Nothing);
    assert_eq!(q.look(true, t + s(39), AFTER), Look::Nothing);
    assert_eq!(q.look(true, t + s(40), AFTER), Look::Out);
    // after the way back the next one goes out as the first did
    assert_eq!(q.look(false, t + s(41), AFTER), Look::Nothing);
    assert_eq!(q.look(true, t + s(42), AFTER), Look::Nothing);
    assert_eq!(q.look(true, t + s(62), AFTER), Look::Out);
}

#[test]
fn a_game_that_starts_meanwhile_shortens_the_time() {
    let (t, s) = (Instant::now(), Duration::from_secs);
    // behind another window
    let mut q = Quiet::default();
    q.look(true, t, BEHIND);
    assert_eq!(q.look(true, t + s(119), BEHIND), Look::Nothing);
    assert_eq!(q.look(true, t + s(120), BEHIND), Look::Out);
    // and a game comes, before and after the shorter time is over
    for (at, look) in [(s(10), Look::Nothing), (s(60), Look::Out)] {
        let mut q = Quiet::default();
        q.look(true, t, BEHIND);
        assert_eq!(q.look(true, t + at, AFTER), look);
    }
}

/// The hooks stay where the feature needs them (a source guard, as `halt.rs` keeps for its own).
#[test]
fn the_hooks_are_in_place() {
    fn body<'a>(src: &'a str, name: &str) -> &'a str {
        let from = src.find(name).unwrap_or_else(|| panic!("no {name}"));
        let rest = &src[from..];
        &rest[..rest.find("\n    }\n").expect("its end")]
    }
    let before = |b: &str, x: &str, y: &str| {
        let at = |w: &str| b.find(w).unwrap_or_else(|| panic!("no {w}"));
        assert!(at(x) < at(y), "{x} before {y}");
    };
    let live = include_str!("../live.rs");
    before(
        body(live, "    fn watch(self"),
        "self.heap_tick();",
        "self.memory_tick();",
    );
    // the game has ended: the memory first, then what is made anew and the raise
    let tracked = body(live, "    fn tracked(self");
    before(tracked, "self.memory_back();", "self.games_changed();");
    before(tracked, "self.memory_back();", "self.back_after_game(");
    let focus = body(include_str!("controller.rs"), "pub fn focus_changed(self");
    before(focus, "self.memory_back();", "self.halt_sync();");
    let window = include_str!("../lib.rs");
    before(
        window,
        "WindowEvent::CursorEntered",
        "l.memory_back_calmly()",
    );
    let overlay = include_str!("overlay.rs");
    // Home and a partner is a chord in the middle of a game: the press alone brings back the overlay's memory only
    let held = body(overlay, "pub(super) fn buttons_held(self");
    before(held, "self.memory_ahead();", "Edge::Tap =>");
    assert!(!held.contains("memory_back"));
    before(
        body(overlay, "pub(super) fn overlay_open_on(self"),
        "self.overlay_word(Word::Wake);",
        "self.overlay_args();",
    );
    // the overlay shows first, then the console's memory comes back
    before(
        body(overlay, "fn overlay_show(self"),
        "send(pid, libc::SIGUSR1)",
        "self.memory_soon();",
    );
    // later than its first frames, on the threads that leave the rest of them alone, and only while it is open
    assert!(SHOWN > Duration::from_millis(560));
    let own = include_str!("own_memory.rs");
    let soon = body(own, "fn memory_soon(self");
    before(soon, "h.overlay_child()", "h.memory_back_calmly()");
    // a press brings the console's memory back when it is nearly a hold (reading takes 60 ms), in time and not before:
    // one timer, so that a press that came to nothing leaves none behind for the next
    assert!(LEAD >= Duration::from_millis(100) && LEAD < pad_combo::HOLD / 4);
    let ahead = body(own, "fn memory_ahead(self");
    before(
        ahead,
        "self.own_memory.ahead.start(",
        "pad_combo::HOLD - LEAD",
    );
    before(ahead, "h.overlay_pressed()", "h.memory_back();");
    // and the look of every second waits for what a press becomes
    before(
        body(own, "fn memory_tick(&self"),
        "self.overlay_pressed()",
        "quiet.look(",
    );
    // every new waiting overlay goes to rest after the same time
    before(
        body(overlay, "fn overlay_standby_sync(self"),
        "overlay: waiting as",
        "self.memory_anew();",
    );
    before(
        body(overlay, "pub(super) fn to_console(self"),
        "self.memory_back();",
        "self.halt_then(",
    );
    // the overlay is started with both words blocked: one that comes before it listens would end it
    before(
        body(overlay, "fn spawn_child(self"),
        "for w in words",
        "libc::SIG_BLOCK",
    );
}
