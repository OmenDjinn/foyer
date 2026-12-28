use super::*;

#[test]
fn release_after_a_delayed_pass_fires_once() {
    let pending = AtomicBool::new(false);
    let delayed = Report::Ran(Outcome {
        delayed: vec!["k".into()],
        ..Outcome::default()
    });
    // nothing delayed: a release does nothing
    assert!(!take_release(&pending, false));
    note_report(&pending, &delayed);
    // still held: wait
    assert!(!take_release(&pending, true));
    // released: fires once
    assert!(take_release(&pending, false));
    assert!(!take_release(&pending, false));
    // a pass that ran clean (or IP off) clears the wait
    note_report(&pending, &delayed);
    note_report(&pending, &Report::Ran(Outcome::default()));
    assert!(!take_release(&pending, false));
    note_report(&pending, &delayed);
    note_report(&pending, &Report::IpOff);
    assert!(!take_release(&pending, false));
}
use crate::inputplumber::{Fake, OffHow, Pad, State};
use crate::layout::{PlayerLayout, Remap, Target};
use std::cell::Cell;

fn pad(n: u32) -> Pad {
    Pad {
        path: format!("/c{n}"),
        name: format!("P{n}"),
        key: format!("k{n}"),
        on: true,
        wireless: false,
        rumble: true,
        ..Pad::default()
    }
}

fn fake(n: u32) -> Fake {
    Fake::new(State {
        managing: true,
        pads: (0..n).map(pad).collect(),
    })
}

fn swap(from: PadButton, to: PadButton) -> PlayerLayout {
    PlayerLayout {
        buttons: vec![Remap {
            from,
            to: Target::Pad(to),
        }],
        ..PlayerLayout::default()
    }
}

fn key_layout() -> PlayerLayout {
    PlayerLayout {
        buttons: vec![Remap {
            from: PadButton::A,
            to: Target::Key("KeyW".into()),
        }],
        ..PlayerLayout::default()
    }
}

fn lays_for(game: &str, pad: &str, l: PlayerLayout) -> Layouts {
    let mut v = Layouts::default();
    v.set_game_player(game, "G", pad, l);
    v
}

fn in_game(g: &str) -> Active {
    Active {
        game: Some(g.into()),
        ui_front: false,
        overlay_open: false,
    }
}

const NOT_HELD: &dyn Fn(&[PadButton]) -> bool = &|_| false;

fn ran(r: Report) -> Outcome {
    match r {
        Report::Ran(o) => o,
        Report::IpOff => panic!("IpOff"),
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn loads_once_then_no_op() {
    let f = fake(1);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let act = in_game("steam:1");
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    assert_eq!(f.load_count(), 1);
    assert!(f.profile_of("/c0").starts_with("lco-"));
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert!(o.loaded.is_empty() && o.reverted.is_empty());
    assert_eq!(o.unchanged, 1);
    assert_eq!(f.load_count(), 1);
}

#[test]
fn no_layouts_means_no_loads() {
    let f = fake(2);
    for act in [in_game("steam:1"), Active::default(), in_game("lutris:x")] {
        let r = reconcile(&f, &Layouts::default(), &act, &[], NOT_HELD);
        assert!(!r.changed() && !r.retry());
    }
    assert_eq!(f.load_count(), 0);
    assert_eq!(f.profile_of("/c0"), "Default");
}

#[test]
fn ui_front_reverts_ours_to_neutral_only() {
    let f = fake(1);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let mut act = in_game("steam:1");
    reconcile(&f, &lay, &act, &[], NOT_HELD);
    assert!(f.profile_of("/c0").starts_with("lco-") && f.profile_of("/c0") != NEUTRAL_NAME);
    act.ui_front = true;
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.reverted, ["k0"]);
    assert_eq!(f.profile_of("/c0"), NEUTRAL_NAME);
    // Neutral already: left alone, also on the next passes.
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.unchanged, 1);
    assert_eq!(f.load_count(), 2);
    // Back in the game: the layout again.
    act.ui_front = false;
    assert!(reconcile(&f, &lay, &act, &[], NOT_HELD).changed());
    // Overlay open: neutral too; closed: back.
    act.overlay_open = true;
    assert!(reconcile(&f, &lay, &act, &[], NOT_HELD).changed());
    assert_eq!(f.profile_of("/c0"), NEUTRAL_NAME);
    act.overlay_open = false;
    assert!(reconcile(&f, &lay, &act, &[], NOT_HELD).changed());
    assert!(f.profile_of("/c0").starts_with("lco-") && f.profile_of("/c0") != NEUTRAL_NAME);
}

#[test]
fn game_ends_reverts_and_stock_profile_stays_untouched() {
    let f = fake(2);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let mut act = in_game("steam:1");
    reconcile(&f, &lay, &act, &[], NOT_HELD);
    act.game = None;
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    // Only k0 had a profile of ours; k1 keeps the stock one and was never loaded.
    assert_eq!(o.reverted, ["k0"]);
    assert_eq!(f.profile_of("/c1"), "Default");
    assert_eq!(f.load_count(), 2);
}

#[test]
fn lost_profile_is_loaded_again() {
    let f = fake(1);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let act = in_game("steam:1");
    reconcile(&f, &lay, &act, &[], NOT_HELD);
    f.clear_profiles();
    assert_eq!(f.profile_of("/c0"), "Default");
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    assert_eq!(f.load_count(), 2);
}

#[test]
fn several_pads_different_layouts() {
    let f = fake(3);
    let mut lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    lay.set_game_player("steam:1", "G", "k2", swap(PadButton::X, PadButton::Y));
    let act = in_game("steam:1");
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0", "k2"]);
    assert_eq!(o.unchanged, 1);
    assert_ne!(f.profile_of("/c0"), f.profile_of("/c2"));
    assert_eq!(f.profile_of("/c1"), "Default");
    // A pad that comes later gets its layout on the next pass.
    let mut late = pad(3);
    late.key = "k3".into();
    let f2 = fake(1);
    let lay2 = lays_for("steam:1", "k3", swap(PadButton::A, PadButton::B));
    assert_eq!(
        ran(reconcile(&f2, &lay2, &act, &[], NOT_HELD)).loaded.len(),
        0
    );
    f2.add_pad(late);
    let o = ran(reconcile(&f2, &lay2, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["k3"]);
    assert_eq!(f2.load_count(), 1);
}

#[test]
fn slot_layout_follows_player_order() {
    // A game layout for "slot1" (no pad key): the second pad in player order gets it.
    let f = fake(2);
    let lay = lays_for("steam:1", "slot1", swap(PadButton::A, PadButton::B));
    let act = in_game("steam:1");
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["k1"]);
    // Swap the player order: now k0 is the second pad.
    f.set_order(&s(&["/c1", "/c0"])).unwrap();
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    assert_eq!(o.reverted, ["k1"]);
}

/// A layout with one remap whose target key says which profile it is.
fn tagged(tag: &str) -> PlayerLayout {
    PlayerLayout {
        buttons: vec![Remap {
            from: PadButton::A,
            to: Target::Key(format!("Key{tag}")),
        }],
        ..PlayerLayout::default()
    }
}

/// Two global profiles, racing on slot 0 and story on slot 1.
fn two_profiles() -> Layouts {
    use crate::layout::{Profile, SlotRef};
    let mut l = Layouts::default();
    for (id, t) in [("racing", "R"), ("story", "S")] {
        l.global.profiles.insert(
            id.into(),
            Profile {
                name: id.into(),
                layout: tagged(t),
            },
        );
    }
    l.global.slots.insert(0, SlotRef::Global("racing".into()));
    l.global.slots.insert(1, SlotRef::Global("story".into()));
    l
}

#[test]
fn slot_profile_follows_player_order() {
    // names of its own: the other tests' passes on "k0" and "k1" share the process-wide list of generated
    // layouts, and one of them in between looks like a layout change here
    let pads = ["order-a", "order-b"]
        .into_iter()
        .zip(0..)
        .map(|(key, i)| Pad {
            key: key.into(),
            ..pad(i)
        });
    let f = Fake::new(State {
        managing: true,
        pads: pads.collect(),
    });
    let lay = two_profiles();
    let act = in_game("steam:1");
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded, ["order-a", "order-b"]);
    let (a, b) = (f.profile_of("/c0"), f.profile_of("/c1"));
    assert!(
        a.starts_with("lco-") && b.starts_with("lco-") && a != b,
        "{a} {b}"
    );
    // nothing changed: nothing loaded
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert!(o.loaded.is_empty() && o.reverted.is_empty());
    // the order swaps: each pad now has the other slot's profile
    f.set_order(&s(&["/c1", "/c0"])).unwrap();
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert_eq!(o.loaded.len(), 2);
    assert_eq!(f.profile_of("/c0"), b);
    assert_eq!(f.profile_of("/c1"), a);
    // a pad that changed slot got a new generated layout, so both pads restart their sets
    let mut r = o.reset_sets.clone();
    r.sort();
    assert_eq!(r, ["order-a", "order-b"], "{o:?}");
    // and a quiet pass resets nothing
    let o = ran(reconcile(&f, &lay, &act, &[], NOT_HELD));
    assert!(o.reset_sets.is_empty(), "{o:?}");
}

#[test]
fn game_slot_pin_beats_global_slot() {
    use crate::layout::{Profile, SlotRef};
    let f = fake(2);
    let mut lay = two_profiles();
    let g = lay.games.entry("steam:1".into()).or_default();
    g.profiles.insert(
        "own".into(),
        Profile {
            name: "Own".into(),
            layout: tagged("O"),
        },
    );
    g.slots.insert(1, SlotRef::Game("own".into()));
    // slot 0 is pinned to Default: with no Default profile that is the stock layout, nothing loaded
    g.slots.insert(0, SlotRef::Default);
    let o = ran(reconcile(&f, &lay, &in_game("steam:1"), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k1"], "{o:?}");
    assert_eq!(f.profile_of("/c0"), "Default");
    let pinned = f.profile_of("/c1");
    // another game still uses the global table
    let f2 = fake(2);
    let o = ran(reconcile(&f2, &lay, &in_game("steam:2"), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0", "k1"]);
    assert_ne!(f2.profile_of("/c1"), pinned);
}

#[test]
fn two_slots_sharing_a_profile_load_it_for_both_pads() {
    use crate::layout::SlotRef;
    let f = fake(2);
    let mut lay = two_profiles();
    lay.global.slots.insert(1, SlotRef::Global("racing".into()));
    let o = ran(reconcile(&f, &lay, &in_game("steam:1"), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0", "k1"]);
    assert_eq!(f.profile_of("/c0"), f.profile_of("/c1"));
    assert!(f.profile_of("/c0").starts_with("lco-"));
}

#[test]
fn no_game_in_front_means_no_profile() {
    let f = fake(2);
    let lay = two_profiles();
    for act in [Active::default(), in_game("steam:1")] {
        let r = reconcile(&f, &lay, &act, &[], NOT_HELD);
        assert_eq!(r.changed(), act.wanted_game().is_some());
    }
}

#[test]
fn after_order_reconciles_only_in_place() {
    let f = fake(2);
    if crate::fakes_required() {
        // sandbox or test mode: the pass never runs, whatever InputPlumber can do
        f.set_orders_in_place(true);
        assert_eq!(after_order(&f), Report::IpOff);
        return;
    }
    // stock InputPlumber: the rebuilt pads wake keep(), this does nothing
    f.set_orders_in_place(false);
    assert_eq!(after_order(&f), Report::IpOff);
    // the in-place fork: a pass runs
    f.set_orders_in_place(true);
    assert!(matches!(after_order(&f), Report::Ran(_)));
    // no pads: nothing to do either way
    let none = Fake::new(State {
        managing: true,
        pads: vec![],
    });
    none.set_orders_in_place(true);
    assert_eq!(after_order(&none), Report::IpOff);
}

#[test]
fn ip_off() {
    let f = fake(1);
    f.set_down(true);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let r = reconcile(&f, &lay, &in_game("steam:1"), &[], NOT_HELD);
    assert_eq!(r, Report::IpOff);
    assert!(!r.retry() && !r.failed());
    // No pads at all is the same.
    let none = Fake::new(State {
        managing: true,
        pads: vec![],
    });
    assert_eq!(
        reconcile(&none, &lay, &in_game("steam:1"), &[], NOT_HELD),
        Report::IpOff
    );
}

#[test]
fn failed_load_is_retried_next_pass() {
    let f = fake(1);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let act = in_game("steam:1");
    f.fail_next_load();
    let r = reconcile(&f, &lay, &act, &[], NOT_HELD);
    assert!(r.retry() && r.failed() && !r.changed());
    assert_eq!(f.profile_of("/c0"), "Default");
    let r = reconcile(&f, &lay, &act, &[], NOT_HELD);
    assert!(r.changed() && !r.retry());
    assert_eq!(f.load_count(), 2);
}

#[test]
fn held_combo_button_delays_the_load() {
    let f = fake(1);
    let lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    let act = in_game("steam:1");
    let down = Cell::new(true);
    let held = |c: &[PadButton]| down.get() && c.contains(&PadButton::Guide);
    let r = reconcile(&f, &lay, &act, &[PadButton::Guide], &held);
    assert!(r.retry() && !r.changed() && !r.failed());
    assert_eq!(f.load_count(), 0);
    down.set(false);
    let r = reconcile(&f, &lay, &act, &[PadButton::Guide], &held);
    assert!(r.changed());
    assert_eq!(f.load_count(), 1);
    // A pad that needs nothing is not delayed by a held button.
    down.set(true);
    let r = reconcile(&f, &lay, &act, &[PadButton::Guide], &held);
    assert!(!r.retry());
    // A button that is not in the combo does not delay: the closure is asked with the combo.
    let r = reconcile(
        &f,
        &lays_for("steam:1", "k0", swap(PadButton::X, PadButton::Y)),
        &act,
        &[],
        &held,
    );
    assert!(r.changed());
}

#[test]
fn vanished_pad_is_an_error_not_a_panic() {
    let lay = lays_for("steam:1", "k1", swap(PadButton::A, PadButton::B));
    let act = in_game("steam:1");
    // ProfileName fails for a pad that state() still lists.
    let f = fake(2);
    f.fail_profile_name("/c1");
    let r = reconcile(&f, &lay, &act, &[], NOT_HELD);
    let o = ran(r.clone());
    assert_eq!(o.errors.len(), 1);
    assert!(o.errors[0].starts_with("k1:"), "{:?}", o.errors);
    assert!(r.retry() && r.failed() && !r.changed());
    assert_eq!(f.load_count(), 0);
    // target_types fails: same, and the other pad is still served.
    let f = fake(2);
    let mut lay2 = lay.clone();
    lay2.set_game_player("steam:1", "G", "k0", swap(PadButton::X, PadButton::Y));
    f.fail_target_types("/c1");
    let r = reconcile(&f, &lay2, &act, &[], NOT_HELD);
    let o = ran(r.clone());
    // The default batch read fails as a whole: both pads report it, nothing is loaded.
    assert_eq!(o.errors.len(), 2, "{:?}", o.errors);
    assert!(r.retry() && !r.changed());
    assert_eq!(f.load_count(), 0);
    // Recovers once the pad answers again.
    let f = fake(2);
    let r = reconcile(&f, &lay, &act, &[], NOT_HELD);
    assert!(r.changed() && !r.retry());
}

/// A counting wrapper: how many bus reads a pass makes.
struct Counting<'a> {
    inner: &'a Fake,
    names: Cell<usize>,
    batches: Cell<usize>,
    singles: Cell<usize>,
}

impl Plumber for Counting<'_> {
    fn state(&self) -> Result<State, String> {
        self.inner.state()
    }
    fn set_order(&self, p: &[String]) -> Result<(), String> {
        self.inner.set_order(p)
    }
    fn set_on(&self, p: &str, on: bool) -> Result<(), String> {
        self.inner.set_on(p, on)
    }
    fn set_managing(&self, on: bool) -> Result<(), String> {
        self.inner.set_managing(on)
    }
    fn power_off(&self, p: &str) -> Result<OffHow, String> {
        self.inner.power_off(p)
    }
    fn identify(&self, p: &str) -> Result<(), String> {
        self.inner.identify(p)
    }
    fn load_profile(&self, p: &str, y: &str) -> Result<(), String> {
        self.inner.load_profile(p, y)
    }
    fn profile_name(&self, p: &str) -> Result<String, String> {
        self.names.set(self.names.get() + 1);
        self.inner.profile_name(p)
    }
    fn target_types(&self, p: &str) -> Result<Vec<String>, String> {
        self.singles.set(self.singles.get() + 1);
        self.inner.target_types(p)
    }
    fn all_target_types(&self) -> Result<Vec<(String, Vec<String>)>, String> {
        self.batches.set(self.batches.get() + 1);
        self.inner.all_target_types()
    }
}

#[test]
fn target_types_are_read_once_per_pass_and_only_when_wanted() {
    let f = fake(3);
    let c = Counting {
        inner: &f,
        names: Cell::new(0),
        batches: Cell::new(0),
        singles: Cell::new(0),
    };
    let mut lay = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    lay.set_game_player("steam:1", "G", "k1", swap(PadButton::X, PadButton::Y));
    // No layout wanted (console in front): one name read per pad, no target read at all.
    reconcile(&c, &lay, &Active::default(), &[], NOT_HELD);
    assert_eq!((c.names.get(), c.batches.get()), (3, 0));
    // Two pads wanted: still one batch read for the whole pass.
    reconcile(&c, &lay, &in_game("steam:1"), &[], NOT_HELD);
    assert_eq!((c.batches.get(), c.singles.get()), (1, 0));
}

#[test]
fn passes_are_serialised_and_see_the_latest_active() {
    // The hook that changes ACTIVE and the pass that reads it are one critical section.
    let f = fake(1);
    let before = active();
    update_and_reconcile(&f, |a| {
        a.game = Some("steam:1".into());
        a.ui_front = false;
    });
    assert_eq!(active().wanted_game(), Some("steam:1"));
    update_and_reconcile(&f, |a| a.overlay_open = true);
    assert_eq!(active().wanted_game(), None);
    *active_lock() = before;
}

#[test]
fn pad_down_feeds_the_combo_guard() {
    set_pad_down(&[PadButton::Guide]);
    assert!(combo_held(&[PadButton::Guide, PadButton::Start]));
    assert!(!combo_held(&[PadButton::Start]));
    assert!(!combo_held(&[]));
    set_pad_down(&[]);
    assert!(!combo_held(&[PadButton::Guide]));
}

#[test]
fn key_entries_need_live_targets() {
    let f = fake(1);
    let lay = lays_for("steam:1", "k0", key_layout());
    let act = in_game("steam:1");
    // The pad has no keyboard target: the key entry is refused, the profile is the empty one.
    f.set_target_types("/c0", &["xb360"]);
    reconcile(&f, &lay, &act, &[], NOT_HELD);
    let without = f.profile_of("/c0");
    assert!(!f.yaml_of("/c0").unwrap().contains("KeyW"));
    // Keyboard target comes back (the fake's default list has it): the entry is generated.
    f.set_target_types("/c0", &["xb360", "mouse", "keyboard"]);
    assert!(reconcile(&f, &lay, &act, &[], NOT_HELD).changed());
    assert_ne!(f.profile_of("/c0"), without);
    assert!(f.yaml_of("/c0").unwrap().contains("KeyW"));
}

#[test]
fn set_on_gives_mouse_and_keyboard_back() {
    let f = fake(1);
    f.set_on("/c0", false).unwrap();
    assert!(f.target_types("/c0").unwrap().is_empty());
    f.set_on("/c0", true).unwrap();
    let t = f.target_types("/c0").unwrap();
    assert_eq!(t, ["xb360", "mouse", "keyboard"]);
    assert!(caps_of(&t).has_mouse && caps_of(&t).has_keyboard);
}

#[test]
fn plan_start_end_two_games_restart() {
    let none = Active::default();
    let a = s(&["steam:1"]);
    let ab = s(&["steam:1", "steam:2"]);
    // start
    assert_eq!(plan(&[], &a, &none), Action::Set("steam:1".into()));
    let owns_a = Active {
        game: Some("steam:1".into()),
        ui_front: false,
        overlay_open: false,
    };
    // nothing changed
    assert_eq!(plan(&a, &a, &owns_a), Action::Nothing);
    assert_eq!(plan(&[], &[], &none), Action::Nothing);
    // second game started: the latest owns it
    assert_eq!(plan(&a, &ab, &owns_a), Action::Set("steam:2".into()));
    let owns_b = Active {
        game: Some("steam:2".into()),
        ..owns_a.clone()
    };
    // the owner ends while the other runs: the other owns it
    assert_eq!(plan(&ab, &a, &owns_b), Action::Set("steam:1".into()));
    // the non-owner ends: nothing changes
    assert_eq!(plan(&ab, &s(&["steam:2"]), &owns_b), Action::Nothing);
    // the last one ends
    assert_eq!(plan(&a, &[], &owns_a), Action::Clear);
    // restart: ended then started again, on separate passes
    assert_eq!(plan(&a, &[], &owns_a), Action::Clear);
    assert_eq!(plan(&[], &a, &none), Action::Set("steam:1".into()));
    // both start in one pass: the later one in the list wins
    assert_eq!(plan(&[], &ab, &none), Action::Set("steam:2".into()));
    // already the owner
    assert_eq!(plan(&[], &a, &owns_a), Action::Nothing);
}

#[test]
fn apply_action_changes_active() {
    // ACTIVE is global: restore it so other tests in the process are not disturbed.
    let before = active();
    assert!(apply_action(&Action::Set("steam:9".into())));
    assert!(!apply_action(&Action::Set("steam:9".into())));
    assert_eq!(active().game.as_deref(), Some("steam:9"));
    assert!(apply_action(&Action::Clear));
    assert!(!apply_action(&Action::Clear));
    assert!(!apply_action(&Action::Nothing));
    *active_lock() = before;
}

#[test]
fn layouts_cache_follows_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layouts.json");
    assert_eq!(layouts_at(&path), Layouts::default());
    let l = lays_for("steam:1", "k0", swap(PadButton::A, PadButton::B));
    l.save_to(&path).unwrap();
    let got = layouts_at(&path);
    assert!(got.games.contains_key("steam:1"));
    // unchanged file: same value (served from the cache)
    assert_eq!(layouts_at(&path), got);
    // changed file (other length): re-read
    let mut l2 = l.clone();
    l2.set_game_player(
        "steam:2",
        "Other game",
        "k0",
        swap(PadButton::X, PadButton::Y),
    );
    l2.save_to(&path).unwrap();
    assert!(layouts_at(&path).games.contains_key("steam:2"));
}

// ---- pad options ------------------------------------------------------------------------

fn lays_with_opts(opts: crate::layout::PadOpts) -> Layouts {
    let mut v = Layouts::default();
    v.global.set_opts("k0", opts);
    v
}

#[test]
fn nintendo_opts_load_in_every_state_and_keep_through_neutral() {
    let f = fake(1);
    let lay = lays_with_opts(crate::layout::PadOpts {
        nintendo: true,
        deadzone: None,
        ..crate::layout::PadOpts::default()
    });
    // not in a game: still loaded
    let o = ran(reconcile(&f, &lay, &Active::default(), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    let name = f.profile_of("/c0");
    assert!(name.starts_with("lco-") && name != "lco-neutral");
    let o = ran(reconcile(&f, &lay, &Active::default(), &[], NOT_HELD));
    assert!(o.loaded.is_empty() && o.reverted.is_empty());
    // without opts the profile goes back to neutral
    let o = ran(reconcile(
        &f,
        &Layouts::default(),
        &Active::default(),
        &[],
        NOT_HELD,
    ));
    assert_eq!(o.reverted, ["k0"]);
    assert_eq!(f.profile_of("/c0"), "lco-neutral");
}

#[test]
fn deadzone_needs_the_patched_inputplumber() {
    let dz = crate::layout::PadOpts {
        nintendo: false,
        deadzone: Some(crate::layout::Deadzone {
            left_inner: 0.1,
            ..crate::layout::Deadzone::default()
        }),
        ..crate::layout::PadOpts::default()
    };
    let lay = lays_with_opts(dz);
    let f = fake(1);
    f.set_devnodes(false);
    let o = ran(reconcile(&f, &lay, &Active::default(), &[], NOT_HELD));
    assert!(o.loaded.is_empty(), "{o:?}");
    let f = fake(1);
    f.set_devnodes(true);
    let o = ran(reconcile(&f, &lay, &Active::default(), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    assert!(f.yaml_of("/c0").unwrap().contains("inner_deadzone"));
}

#[test]
fn an_unknown_probe_leaves_a_calibrated_pad_alone() {
    let dz = crate::layout::PadOpts {
        nintendo: false,
        deadzone: Some(crate::layout::Deadzone {
            left_inner: 0.1,
            ..crate::layout::Deadzone::default()
        }),
        ..crate::layout::PadOpts::default()
    };
    let lay = lays_with_opts(dz);
    let f = fake(1);
    f.set_devnodes(true);
    let o = ran(reconcile(&f, &lay, &Active::default(), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    let calibrated = f.profile_of("/c0");
    // the bus fails (or the pad has no target yet): no flip to the plain profile
    f.set_devnodes_unknown(true);
    let o = ran(reconcile(&f, &lay, &Active::default(), &[], NOT_HELD));
    assert!(o.loaded.is_empty() && o.reverted.is_empty(), "{o:?}");
    assert_eq!(f.profile_of("/c0"), calibrated);
    // not answered is not "done": the pass asks to be run again
    assert_eq!(o.deferred, ["k0"], "{o:?}");
    assert_eq!(o.unchanged, 0);
    assert!(Report::Ran(o).retry());
    // a pad that has none yet is not loaded plain either
    let g = fake(1);
    g.set_devnodes_unknown(true);
    let o = ran(reconcile(&g, &lay, &Active::default(), &[], NOT_HELD));
    assert!(o.loaded.is_empty(), "{o:?}");
    assert!(Report::Ran(o).retry());
    // once the probe answers, the pad loads and nothing is left to retry
    g.set_devnodes_unknown(false);
    g.set_devnodes(true);
    let o = ran(reconcile(&g, &lay, &Active::default(), &[], NOT_HELD));
    assert_eq!(o.loaded, ["k0"]);
    assert!(!Report::Ran(o).retry());
}

// ---- action sets (each test has its own pad key: the generated-profile cache is shared) ----

fn named_fake(key: &str) -> Fake {
    let mut p = pad(0);
    p.key = key.to_owned();
    Fake::new(State {
        managing: true,
        pads: vec![p],
    })
}

fn with_set() -> PlayerLayout {
    let mut l = swap(PadButton::A, PadButton::B);
    l.sets.push(crate::layout::ActionSet {
        id: "s1".into(),
        name: "Two".into(),
        buttons: vec![Remap {
            from: PadButton::A,
            to: Target::Pad(PadButton::X),
        }],
        ..crate::layout::ActionSet::default()
    });
    l
}

const FEAT: LcoFeatures = LcoFeatures::ALL;

fn pass(
    f: &Fake,
    key: &str,
    lay: &Layouts,
    set: usize,
    feat: &LcoFeatures,
    held: &dyn Fn(&[PadButton]) -> bool,
    combo: &[PadButton],
) -> Report {
    let k = key.to_owned();
    reconcile_with(
        f,
        lay,
        &in_game("steam:7"),
        combo,
        held,
        feat,
        &move |p: &str| if p == k { set } else { 0 },
    )
}

#[test]
fn a_set_change_loads_the_cached_profile_once() {
    let f = named_fake("set-a");
    let lay = lays_for("steam:7", "set-a", with_set());
    let o = ran(pass(&f, "set-a", &lay, 0, &FEAT, NOT_HELD, &[]));
    assert_eq!(o.loaded, ["set-a"]);
    let base = f.profile_of("/c0");
    assert_eq!(f.load_count(), 1);
    // to set 1: exactly one more load, another profile
    let o = ran(pass(&f, "set-a", &lay, 1, &FEAT, NOT_HELD, &[]));
    assert_eq!(o.loaded, ["set-a"]);
    assert!(o.reset_sets.is_empty());
    let two = f.profile_of("/c0");
    assert_ne!(base, two);
    assert_eq!(f.load_count(), 2);
    // idempotent
    let o = ran(pass(&f, "set-a", &lay, 1, &FEAT, NOT_HELD, &[]));
    assert!(o.loaded.is_empty());
    assert_eq!(f.load_count(), 2);
    // and back
    pass(&f, "set-a", &lay, 0, &FEAT, NOT_HELD, &[]);
    assert_eq!(f.profile_of("/c0"), base);
    assert_eq!(f.load_count(), 3);
    // a set the layout does not have is clamped to the last one
    pass(&f, "set-a", &lay, 9, &FEAT, NOT_HELD, &[]);
    assert_eq!(f.profile_of("/c0"), two);
}

#[test]
fn a_feature_change_forces_a_reload() {
    let f = named_fake("set-b");
    let mut l = swap(PadButton::A, PadButton::B);
    l.buttons.push(Remap {
        from: PadButton::X,
        to: Target::Set("s1".into()),
    });
    l.sets.push(crate::layout::ActionSet {
        id: "s1".into(),
        name: "Two".into(),
        ..crate::layout::ActionSet::default()
    });
    let lay = lays_for("steam:7", "set-b", l);
    pass(&f, "set-b", &lay, 0, &LcoFeatures::NONE, NOT_HELD, &[]);
    let stock = f.profile_of("/c0");
    let n = f.load_count();
    let o = ran(pass(
        &f,
        "set-b",
        &lay,
        0,
        &LcoFeatures::NONE,
        NOT_HELD,
        &[],
    ));
    assert!(o.loaded.is_empty());
    assert_eq!(f.load_count(), n);
    // the patched InputPlumber appears: the same layout compiles to another profile
    let o = ran(pass(&f, "set-b", &lay, 0, &FEAT, NOT_HELD, &[]));
    assert_eq!(o.loaded, ["set-b"]);
    assert_ne!(f.profile_of("/c0"), stock);
    assert_eq!(f.load_count(), n + 1);
}

#[test]
fn a_layout_change_resets_the_set_and_the_console_in_front_does_not() {
    let f = named_fake("set-c");
    let lay = lays_for("steam:7", "set-c", with_set());
    pass(&f, "set-c", &lay, 0, &FEAT, NOT_HELD, &[]);
    // the console in front (no game layout wanted) and back: no reset reported
    let o = ran(reconcile_with(
        &f,
        &lay,
        &Active::default(),
        &[],
        NOT_HELD,
        &FEAT,
        &|_| 0,
    ));
    assert!(o.reset_sets.is_empty());
    let o = ran(pass(&f, "set-c", &lay, 1, &FEAT, NOT_HELD, &[]));
    assert!(o.reset_sets.is_empty());
    // another layout for the pad: back on the base, and the pad is named
    let other = lays_for("steam:7", "set-c", {
        let mut l = with_set();
        l.buttons[0].to = Target::Pad(PadButton::Y);
        l
    });
    let o = ran(pass(&f, "set-c", &other, 1, &FEAT, NOT_HELD, &[]));
    assert_eq!(o.reset_sets, ["set-c"]);
    assert_eq!(o.loaded, ["set-c"]);
}

#[test]
fn a_set_switch_waits_while_the_combo_is_held() {
    let f = named_fake("set-d");
    let lay = lays_for("steam:7", "set-d", with_set());
    pass(&f, "set-d", &lay, 0, &FEAT, NOT_HELD, &[]);
    let n = f.load_count();
    let down = Cell::new(true);
    let held = |c: &[PadButton]| down.get() && c.contains(&PadButton::Guide);
    let r = pass(&f, "set-d", &lay, 1, &FEAT, &held, &[PadButton::Guide]);
    assert!(r.retry() && !r.changed());
    assert_eq!(f.load_count(), n);
    down.set(false);
    let r = pass(&f, "set-d", &lay, 1, &FEAT, &held, &[PadButton::Guide]);
    assert!(r.changed());
    assert_eq!(f.load_count(), n + 1);
}

#[test]
fn the_overlay_opening_keeps_the_set() {
    let f = named_fake("set-e");
    let lay = lays_for("steam:7", "set-e", with_set());
    pass(&f, "set-e", &lay, 1, &FEAT, NOT_HELD, &[]);
    let two = f.profile_of("/c0");
    // overlay open: the neutral profile; closed again: the set the pad was on
    let mut act = in_game("steam:7");
    act.overlay_open = true;
    reconcile_with(&f, &lay, &act, &[], NOT_HELD, &FEAT, &|_| 1);
    assert_eq!(f.profile_of("/c0"), NEUTRAL_NAME);
    let o = ran(pass(&f, "set-e", &lay, 1, &FEAT, NOT_HELD, &[]));
    assert!(o.reset_sets.is_empty());
    assert_eq!(f.profile_of("/c0"), two);
}

#[test]
fn game_start_and_stop_reset_the_sets() {
    // other tests clear the shared state too, so only what is true after a reset is asserted
    crate::layout_sets::set_current("set-f", 2);
    crate::layout_sets::reset_all();
    assert_eq!(crate::layout_sets::current_set("set-f"), 0);
    crate::layout_sets::set_current("set-f", 1);
    crate::layout_sets::reset_pad("set-f");
    assert_eq!(crate::layout_sets::current_set("set-f"), 0);
}

#[test]
fn a_stick_correction_is_loaded_when_inputplumber_can_do_it() {
    let lay = lays_with_opts(crate::layout::PadOpts {
        sticks: Some(StickCals {
            left: Some(crate::layout::StickCal {
                center_x: 0.12,
                ..crate::layout::StickCal::default()
            }),
            right: None,
        }),
        ..crate::layout::PadOpts::default()
    });
    let pass = |f: &Fake, feat: &LcoFeatures| {
        ran(reconcile_with(
            f,
            &lay,
            &Active::default(),
            &[],
            NOT_HELD,
            feat,
            &|_| 0,
        ))
    };
    let f = fake(1);
    let cannot = LcoFeatures {
        stick_calibration: false,
        ..LcoFeatures::ALL
    };
    // an InputPlumber that cannot do it: the pad is left as it is
    let o = pass(&f, &cannot);
    assert!(o.loaded.is_empty() && o.reverted.is_empty(), "{o:?}");
    // the updated one took over: the correction is loaded, once
    let o = pass(&f, &LcoFeatures::ALL);
    assert_eq!(o.loaded, ["k0"]);
    let y = f.yaml_of("/c0").unwrap();
    assert!(y.contains("\"calibration\"") && y.contains("0.12"), "{y}");
    let o = pass(&f, &LcoFeatures::ALL);
    assert!(o.loaded.is_empty() && o.reverted.is_empty(), "{o:?}");
    // and back
    let o = pass(&f, &cannot);
    assert_eq!(o.reverted, ["k0"]);
}
