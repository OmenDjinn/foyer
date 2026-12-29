use super::*;

/// A start page and a clock that is moved by hand
struct Rig {
    page: StartPage,
    now: Instant,
    front: bool,
}

impl Rig {
    fn new() -> Rig {
        let now = Instant::now();
        Rig {
            page: StartPage::new(now),
            now,
            front: true,
        }
    }

    /// Looks once a second for `seconds`, and each look sees `seen`. True once the page has gone.
    fn run(&mut self, seconds: u64, seen: Seen) -> bool {
        (0..seconds).any(|_| {
            self.now += Duration::from_secs(1);
            self.look(seen)
        })
    }

    fn look(&mut self, seen: Seen) -> bool {
        match self.page.next(self.front, self.now) {
            Next::Leave => true,
            Next::Wait => panic!("the last look was answered"),
            Next::Look => self.page.said(seen, self.now + Duration::from_millis(3)),
        }
    }

    /// The console gets or loses the focus; somebody looks at once.
    fn focus(&mut self, front: bool, seen: Seen) -> bool {
        self.front = front;
        self.now += Duration::from_millis(500);
        self.look(seen)
    }
}

/// Cyberpunk on 2026-12-29: 74 seconds of Steam first, so the 40 seconds from the press were over long before its window came.
#[test]
fn it_waits_for_the_window_however_long_steam_took() {
    let mut r = Rig::new();
    assert!(!r.run(45, Seen::Nothing));
    assert!(!r.focus(false, Seen::Full));
    assert!(!r.run(6, Seen::Full));
    assert!(r.run(3, Seen::Full));
}

#[test]
fn a_window_that_only_passes_changes_nothing() {
    let mut r = Rig::new();
    // a dialog of Steam that is hidden at once, a helper window of Wine that stays, but not in front
    for _ in 0..5 {
        assert!(!r.focus(false, Seen::Nothing));
        assert!(!r.focus(true, Seen::Part));
        assert!(!r.run(5, Seen::Part));
    }
}

#[test]
fn a_launcher_or_a_picture_before_the_game_is_not_the_game() {
    let mut r = Rig::new();
    assert!(!r.run(2, Seen::Nothing));
    assert!(!r.focus(false, Seen::Part));
    assert!(!r.run(20, Seen::Part));
    // it closes, and the console has the focus again: the game is still on its way
    assert!(!r.focus(true, Seen::Nothing));
    assert!(!r.run(15, Seen::Nothing));
    assert!(!r.focus(false, Seen::Full));
    assert!(r.run(9, Seen::Full));
}

#[test]
fn a_change_of_the_mode_starts_the_count_anew() {
    let mut r = Rig::new();
    assert!(!r.focus(false, Seen::Full));
    assert!(!r.run(5, Seen::Full));
    assert!(!r.focus(true, Seen::Nothing));
    assert!(!r.focus(false, Seen::Full));
    assert!(!r.run(6, Seen::Full));
    assert!(r.run(3, Seen::Full));
}

#[test]
fn who_comes_back_from_the_game_finds_home() {
    // a game in a window, and one that fills the screen
    for seen in [Seen::Part, Seen::Full] {
        let mut r = Rig::new();
        assert!(!r.focus(false, seen));
        assert!(!r.run(4, seen));
        assert!(r.focus(true, seen), "{seen:?}");
    }
}

#[test]
fn a_game_in_a_window_does_not_keep_it_for_ever() {
    let mut r = Rig::new();
    assert!(!r.focus(false, Seen::Part));
    assert!(!r.run(55, Seen::Part));
    assert!(r.run(10, Seen::Part));
    // nor one whose window nobody knows as its own
    let mut r = Rig::new();
    assert!(!r.focus(false, Seen::Nothing));
    assert!(!r.run(55, Seen::Nothing));
    assert!(r.run(10, Seen::Nothing));
}

#[test]
fn without_kwin_the_focus_has_to_do() {
    let mut r = Rig::new();
    assert!(!r.run(100, Seen::Unknown));
    assert!(!r.focus(false, Seen::Unknown));
    assert!(!r.focus(true, Seen::Unknown));
    assert!(!r.focus(false, Seen::Unknown));
    assert!(!r.run(6, Seen::Unknown));
    assert!(r.run(3, Seen::Unknown));
}

/// It is busy while a game starts.
#[test]
fn a_kwin_that_misses_a_question_changes_nothing() {
    let mut r = Rig::new();
    // a launcher is in front for long
    assert!(!r.focus(false, Seen::Part));
    assert!(!r.run(15, Seen::Part));
    assert!(!r.run(2, Seen::Unknown));
    assert_eq!(r.page.seen(), Some(Seen::Part));
    // it closes: whoever comes back then is not the user, as long as nobody looked
    assert!(!r.focus(true, Seen::Unknown));
    assert!(!r.run(2, Seen::Unknown));
    assert!(!r.run(2, Seen::Nothing));
    // the game's own window: the time goes on over the gap
    assert!(!r.focus(false, Seen::Full));
    assert!(!r.run(4, Seen::Full));
    assert!(!r.run(2, Seen::Unknown));
    assert!(r.run(3, Seen::Full));
}

#[test]
fn a_game_that_never_shows_anything_ends_it_too() {
    let mut r = Rig::new();
    assert!(!r.run(175, Seen::Nothing));
    assert!(r.run(10, Seen::Nothing));
}

#[test]
fn b_ends_the_game_until_it_has_the_screen() {
    let mut r = Rig::new();
    r.run(1, Seen::Nothing);
    assert!(!r.page.is_game_there());
    r.focus(false, Seen::Part);
    assert!(!r.page.is_game_there());
    r.run(1, Seen::Full);
    assert!(r.page.is_game_there());
}

#[test]
fn one_look_at_a_time() {
    let now = Instant::now();
    let mut p = StartPage::new(now);
    assert_eq!(p.next(true, now), Next::Look);
    assert_eq!(p.next(true, now), Next::Wait);
    // one that was asked for before the console came back says nothing about who is there now
    assert_eq!(p.next(false, now), Next::Wait);
    let later = now + Duration::from_secs(10);
    assert_eq!(p.next(true, later), Next::Wait);
    assert!(!p.said(Seen::Part, later));
    assert_eq!(p.next(true, later), Next::Look);
    assert!(p.said(Seen::Part, later));
    assert_eq!(p.next(true, later), Next::Leave);
}
