use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::forms::items_of;

const NEW: State = State {
    origin: true,
    old: false,
    own: false,
    used: true,
};
const OLD: State = State {
    origin: false,
    old: true,
    own: false,
    used: true,
};

fn rig(s: State) -> Rig {
    let r = rig_on("_golden-api134");
    r.live.brave.pretend.set(s);
    r
}

fn spec(l: &Live, k: &str) -> Value {
    field(&l.get("Dialog", "spec"), k)
}

fn open(l: &Live) -> bool {
    l.layers.borrow().iter().any(|x| x.0 == "dialog")
}

fn buttons(l: &Live) -> Vec<String> {
    items_of(&spec(l, "buttons")).iter().map(text).collect()
}

#[test]
fn an_app_that_cannot_start_for_the_old_brave_asks_instead() {
    let r = rig(OLD);
    let l = &r.live;
    for app in ["app:browser", "app:youtube"] {
        l.launch(app);
        assert!(open(l), "{app}");
        assert!(l.launching.borrow().is_none(), "nothing starts: {app}");
        assert_eq!(text(&spec(l, "id")), ASK);
        assert_eq!(buttons(l), ["Replace Brave", "Not now"]);
        // B and the button in front change nothing
        assert_eq!(num(&spec(l, "default-index")), 1.0);
        assert_eq!(num(&spec(l, "cancel-index")), 1.0);
        l.close_layers();
    }
    // with Brave Origin here it starts
    r.live.brave.pretend.set(NEW);
    l.launch("app:youtube");
    assert!(!open(l));
    assert!(l.launching.borrow().is_some());
}

#[test]
fn who_uses_brave_themselves_can_keep_it() {
    let own = State { own: true, ..OLD };
    let r = rig(own);
    let l = &r.live;
    l.launch("app:browser");
    assert_eq!(buttons(l), ["Replace Brave", "Keep both", "Not now"]);
    assert_eq!(num(&spec(l, "default-index")), 2.0);
    assert!(text(&spec(l, "body")).contains("You also use Brave yourself."));
    // what each button does, in the order they are shown
    let what = |s| answers(s).iter().map(|a| a.1).collect::<Vec<_>>();
    assert_eq!(what(own), [Answer::Replace, Answer::Keep, Answer::No]);
    assert_eq!(what(OLD), [Answer::Replace, Answer::No]);
    // Brave Origin is here: only the old one is left to talk about
    let both = State {
        origin: true,
        ..OLD
    };
    assert_eq!(question(both).0, "Remove the old Brave?");
    assert_eq!(what(both), [Answer::Replace, Answer::No]);
}

#[test]
fn the_window_is_done_when_what_it_was_for_is_so() {
    let both = State {
        origin: true,
        ..OLD
    };
    assert!(!done(OLD, OLD));
    assert!(done(OLD, both), "the apps work from here on");
    assert!(done(OLD, NEW));
    assert!(!done(both, both));
    assert!(done(both, NEW));
}
