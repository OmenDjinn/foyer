//! What has to be earned, in the editor: a `Live` on the newest golden theme with games of the test's own. The items
//! of the real rules are not in the pack yet, so these rules are about items that are.
//! SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::forms::items_of;
use lco_core::avatar_unlocks::Need;
use slint_interpreter::ComponentInstance;

/// a cap for three favourites, a mustard scarf for ten hours in one game
const SOME: [Rule; 2] = [
    Rule {
        row: "hat",
        choice: "cap",
        need: Need::Favourites(3),
    },
    Rule {
        row: "scarf-color",
        choice: "mustard",
        need: Need::Longest(10),
    },
];

struct Rig {
    live: Rc<Live>,
    c: ComponentInstance,
    tmp: tempfile::TempDir,
}

pub(in crate::live) fn game(id: i64, hours: i64, favourite: bool, hidden: bool) -> Row {
    Row {
        id,
        key: id.to_string(),
        name: format!("Game {id}"),
        sort_name: format!("game {id}"),
        slug: format!("game-{id}"),
        runner: "linux".into(),
        runner_label: "Linux".into(),
        platform: "Linux".into(),
        source: "linux".into(),
        source_label: "Linux".into(),
        service: String::new(),
        appid: String::new(),
        year: None,
        dir: String::new(),
        config: String::new(),
        favourite,
        hidden,
        categories: vec![],
        last: None,
        new: false,
        seconds: hours * 3600,
        art: None,
        no_large: None,
        no_square: false,
        banner: lco_media::heroes::Cover {
            file: None,
            mark: String::new(),
        },
    }
}

/// The editor of the avatar, open, with these games and these rules.
fn rig(games: Vec<Row>, rules: &'static [Rule], earned: Option<&str>) -> Rig {
    let (def, c) = crate::apitheme::golden("_golden-api134");
    let globals: Vec<(String, Vec<String>)> = def
        .globals()
        .map(|g| {
            let cb = (def.global_callbacks(&g))
                .map(|l| l.collect())
                .unwrap_or_default();
            (g, cb)
        })
        .collect();
    let tmp = tempfile::tempdir().unwrap();
    let d = |n: &str| tmp.path().join(n);
    if let Some(t) = earned {
        std::fs::create_dir_all(d("home/avatars")).unwrap();
        std::fs::write(d("home/avatars").join(rules::FILE), t).unwrap();
    }
    let live = Live::attach(
        &c,
        &globals,
        &crate::live::Start {
            home: d("home"),
            files: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe"),
            themes: vec![],
            nxe: None,
            theme_id: Some("_golden-api134".into()),
            theme_dir: Some(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/_golden-api134"),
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
    // `attach` read the library of whoever runs the tests
    live.art.borrow_mut().clear();
    live.unlocks.rules.set(rules);
    *live.rows.borrow_mut() = games;
    live.avatars();
    live.form_set_page_id("avatar");
    Rig { live, c, tmp }
}

impl Rig {
    fn rows(&self) -> Vec<Value> {
        items_of(&field(&self.live.get("Forms", "current"), "rows"))
    }

    /// a row of the form as the theme gets it
    fn row(&self, id: &str) -> Value {
        (self.rows().into_iter())
            .find(|r| text(&field(r, "id")) == id)
            .unwrap_or_else(|| panic!("no row {id}"))
    }

    /// (can be opened, the words under its name)
    fn row_says(&self, id: &str) -> (bool, String) {
        let r = self.row(id);
        (field(&r, "enabled") == b(true), text(&field(&r, "help")))
    }

    /// the rows in the grid that this one is in
    fn grid_of(&self, id: &str) -> Vec<String> {
        let rows = self.rows();
        (items_of(&self.live.get("Avatar", "edit-cards")).iter())
            .map(|c| -> Vec<String> {
                (items_of(&field(c, "parts")).iter())
                    .map(|i| text(&field(&rows[num(i) as usize], "id")))
                    .collect()
            })
            .find(|g| g.iter().any(|x| x == id))
            .unwrap_or_default()
    }

    fn unsaved(&self) -> bool {
        field(&self.live.get("Forms", "current"), "dirty") == b(true)
    }

    /// a choice of the form as the theme gets it, and its place
    fn choice(&self, row: &str, id: &str) -> (usize, Value) {
        items_of(&field(&self.row(row), "choices"))
            .into_iter()
            .enumerate()
            .find(|(_, c)| text(&field(c, "id")) == id)
            .unwrap_or_else(|| panic!("no choice {id}"))
    }

    /// (can be chosen, the sign, the words)
    fn said(&self, row: &str, id: &str) -> (bool, String, String) {
        let (_, c) = self.choice(row, id);
        (
            field(&c, "enabled") == b(true),
            text(&field(&c, "icon")),
            text(&field(&c, "detail")),
        )
    }

    fn worn(&self, row: &str) -> String {
        let v = self.live.avatar.get().unwrap();
        v.with(|x, now| x.with_cast(now, |c| c.look().0.get(row).cloned()))
            .unwrap_or_default()
    }

    /// A on this choice, as the page does it
    fn press(&self, row: &str, id: &str) {
        let (i, _) = self.choice(row, id);
        self.c
            .invoke_global("Forms", "choose", &[s(row), n(i as f64)])
            .unwrap();
    }

    fn look(&self) -> lco_avatar::choices::Look {
        let v = self.live.avatar.get().unwrap();
        v.with(|x, now| x.with_cast(now, |c| c.look()))
    }

    /// the folder of the looks was read (nothing is saved before that)
    fn known(&self) {
        let v = self.live.avatar.get().unwrap();
        v.with(|x, now| x.with_cast(now, |c| c.folder(vec![], None)));
    }

    fn dir(&self) -> PathBuf {
        self.tmp.path().join("home/avatars")
    }

    fn file(&self) -> PathBuf {
        self.dir().join(rules::FILE)
    }

    /// The file is written on a thread of its own: waits until none is at work, and says what is still to be written.
    fn owed(&self) -> BTreeSet<String> {
        let end = Instant::now() + Duration::from_secs(20);
        while Arc::strong_count(&self.live.unlocks.owed) > 1 {
            assert!(Instant::now() < end, "the writing does not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        still_owed(&self.live.unlocks.owed).clone()
    }

    fn written(&self) -> BTreeSet<String> {
        assert_eq!(self.owed(), BTreeSet::new());
        rules::load(&self.dir()).unwrap()
    }
}

#[test]
fn a_locked_choice_says_why_and_the_others_do_not() {
    let r = rig(
        vec![game(1, 4, true, false), game(2, 90, true, true)],
        &SOME,
        None,
    );
    // the hidden game counts for nothing
    assert_eq!(
        r.said("hat", "cap"),
        (
            false,
            "lock".into(),
            "Mark 3 games as favourites. So far: 1.".into()
        )
    );
    assert_eq!(
        r.said("scarf-color", "mustard"),
        (
            false,
            "lock".into(),
            "Play one game for 10 hours. Longest so far: 4 hours.".into()
        )
    );
    assert_eq!(
        r.said("hat", "beanie"),
        (true, String::new(), String::new())
    );
    // it can still be tried on
    let (_, c) = r.choice("hat", "cap");
    assert_eq!(text(&field(&c, "figure")), "try:hat=cap");
    // and nothing was earned, so nothing was written
    assert!(!r.file().exists());
}

#[test]
fn a_refused_press_leaves_the_look_alone() {
    let r = rig(vec![game(1, 4, false, false)], &SOME, None);
    r.press("hat", "beanie");
    assert_eq!(r.worn("hat"), "beanie");
    r.press("hat", "cap");
    assert_eq!(r.worn("hat"), "beanie");
    // the way under it refuses too
    let (i, _) = r.choice("hat", "cap");
    r.live.form_choose("hat", i);
    assert_eq!(r.worn("hat"), "beanie");
    // and it is not refused with the sound of a press that did something
    assert!(r.live.avatar_refused("hat", i));
    let (i, _) = r.choice("hat", "bucket");
    assert!(!r.live.avatar_refused("hat", i));
    r.press("hat", "bucket");
    assert_eq!(r.worn("hat"), "bucket");
}

#[test]
fn a_step_goes_past_what_is_locked() {
    let r = rig(vec![game(1, 4, false, false)], &SOME, None);
    r.press("hat", "none");
    let mut seen = vec![];
    for _ in 0..4 {
        r.live.form_step("hat", 1.0);
        seen.push(r.worn("hat"));
    }
    assert!(!seen.contains(&"cap".to_owned()), "{seen:?}");
    assert!(seen.contains(&"beanie".to_owned()), "{seen:?}");
    for _ in 0..4 {
        r.live.form_step("hat", -1.0);
        assert_ne!(r.worn("hat"), "cap");
    }
}

#[test]
fn the_next_that_can_be_made() {
    assert_eq!(next_open(0, 1, &[true, false, true]), Some(2));
    assert_eq!(next_open(2, 1, &[true, false, true]), Some(0));
    assert_eq!(next_open(0, -1, &[true, false, true]), Some(2));
    assert_eq!(next_open(2, -1, &[true, false, true]), Some(0));
    // everything else is locked
    assert_eq!(next_open(0, 1, &[true, false, false]), None);
    assert_eq!(next_open(0, -1, &[false]), None);
    // nothing is locked: as in every other row, and a row of one choice is not refused
    assert_eq!(next_open(2, 1, &[true, true, true]), Some(0));
    assert_eq!(next_open(0, -1, &[true, true, true]), Some(2));
    assert_eq!(next_open(0, 1, &[true]), Some(0));
    // a row without choices
    assert_eq!(next_open(0, 1, &[]), None);
}

#[test]
fn what_is_earned_is_free_at_once_is_written_and_stays() {
    let games = |n: i64| (1..=n).map(|i| game(i, 1, true, false)).collect();
    let r = rig(games(2), &SOME, None);
    assert!(!r.said("hat", "cap").0);
    // the third favourite
    *r.live.rows.borrow_mut() = games(3);
    r.live.unlocks_check();
    r.live.show_form();
    assert_eq!(r.said("hat", "cap"), (true, String::new(), String::new()));
    r.press("hat", "cap");
    assert_eq!(r.worn("hat"), "cap");
    assert_eq!(r.written(), BTreeSet::from(["hat=cap".to_owned()]));
    // a favourite less: it stays earned
    *r.live.rows.borrow_mut() = games(1);
    r.live.unlocks_check();
    r.live.show_form();
    assert!(r.said("hat", "cap").0);

    // so it does in the next run, whose library says nothing of it
    let t = std::fs::read_to_string(r.file()).unwrap();
    let r = rig(vec![], &SOME, Some(&t));
    assert!(r.said("hat", "cap").0);
    // the other one is still locked, and an unknown library is not "0 hours"
    assert_eq!(
        r.said("scarf-color", "mustard").2,
        "Play one game for 10 hours."
    );
    // read only: the file is as it was
    assert_eq!(std::fs::read_to_string(r.file()).unwrap(), t);
}

#[test]
fn what_is_worn_already_stays_though_it_is_locked() {
    let r = rig(vec![game(1, 4, false, false)], &[], None);
    r.known();
    r.press("hat", "cap");
    r.live.form_save();
    // the rules come (or the file of what was earned is lost)
    r.live.unlocks.rules.set(&SOME);
    r.live.unlocks_check();
    r.live.show_form();
    assert_eq!(r.worn("hat"), "cap");
    assert_eq!(r.said("hat", "cap"), (true, String::new(), String::new()));
    // another is tried, and the worn one can be gone back to
    r.press("hat", "beanie");
    r.press("hat", "cap");
    assert_eq!(r.worn("hat"), "cap");
}

#[test]
fn the_real_rules_lock_only_what_the_pack_has() {
    let (found, missing): (Vec<&Rule>, Vec<&Rule>) =
        RULES.iter().partition(|r| there(r.row, r.choice));
    println!(
        "in the pack: {:?}, not in the pack: {:?}",
        found.iter().map(|r| r.key()).collect::<Vec<_>>(),
        missing.iter().map(|r| r.key()).collect::<Vec<_>>()
    );
    // nothing played, in June: every item that is there is locked, and nothing else
    let none = Facts {
        played: Some(Played::default()),
        today: (6, 15),
    };
    let locked = |l: &[Lock]| -> Vec<String> {
        (l.iter())
            .map(|l| format!("{}={}", l.row, l.choice))
            .collect()
    };
    assert_eq!(
        locked(&rules::locks(&RULES, &none, &BTreeSet::new(), there)),
        found.iter().map(|r| r.key()).collect::<Vec<_>>()
    );
    // in the editor of today (the party hat is open around New Year)
    let r = rig(vec![game(1, 0, false, false)], &RULES, None);
    let facts = r.live.unlock_facts();
    let shut: Vec<&&Rule> = found.iter().filter(|r| !r.need.holds(&facts)).collect();
    assert_eq!(
        locked(&r.live.unlocks.locks.borrow()),
        shut.iter().map(|r| r.key()).collect::<Vec<_>>()
    );
    for u in shut {
        let (open, sign, words) = r.said(u.row, u.choice);
        assert!(!open && sign == "lock" && words == u.need.words(&facts));
    }
}

/// A rule whose id is not the one the art was merged under would lock nothing, and nobody would see it.
#[test]
fn every_rule_is_about_an_item_of_the_pack() {
    let missing: Vec<String> = (RULES.iter())
        .filter(|r| !there(r.row, r.choice))
        .map(Rule::key)
        .collect();
    assert!(
        missing.is_empty(),
        "not in the pack, or the usual choice of its row: {missing:?}"
    );
    assert!(there(FAN.0, FAN.1), "{FAN:?}");
}

#[test]
fn a_file_that_cannot_be_read_is_read_again_later() {
    let games = |n: i64| (1..=n).map(|i| game(i, 1, true, false)).collect();
    let r = rig(games(1), &SOME, None);
    // a folder in its place cannot be read, by nobody (as if the first look had been this one)
    std::fs::create_dir_all(r.file()).unwrap();
    assert!(rules::load(&r.dir()).is_err());
    *r.live.unlocks.earned.borrow_mut() = None;
    r.live.unlocks_again();
    assert!(!r.said("hat", "cap").0 && !r.said("scarf-color", "mustard").0);
    // what is earned meanwhile is free, stays free, and is still to be written
    *r.live.rows.borrow_mut() = games(3);
    r.live.unlocks_again();
    *r.live.rows.borrow_mut() = games(1);
    r.live.unlocks_again();
    assert!(r.said("hat", "cap").0 && !r.said("scarf-color", "mustard").0);
    assert_eq!(r.owed(), BTreeSet::from(["hat=cap".to_owned()]));
    assert!(r.live.unlocks.earned.borrow().is_none());
    // it can be read again: what it says counts from the next look on, and nothing of it is lost
    std::fs::remove_dir(r.file()).unwrap();
    std::fs::write(r.file(), "earned = [\"scarf-color=mustard\"]\n").unwrap();
    r.live.form_open();
    r.live.show_form();
    assert!(r.said("hat", "cap").0 && r.said("scarf-color", "mustard").0);
    assert_eq!(
        r.written(),
        BTreeSet::from(["hat=cap".to_owned(), "scarf-color=mustard".to_owned()])
    );
}

#[test]
fn a_write_that_failed_is_tried_again_at_the_next_look() {
    let r = rig(vec![game(1, 1, true, false)], &SOME, None);
    // something in the way of the new file: nothing can be written
    let way = r.dir().join(".earned.toml.new");
    std::fs::create_dir_all(way.join("x")).unwrap();
    *r.live.rows.borrow_mut() = (1..=3).map(|i| game(i, 1, true, false)).collect();
    r.live.unlocks_again();
    assert!(r.said("hat", "cap").0);
    let cap = BTreeSet::from(["hat=cap".to_owned()]);
    assert_eq!(r.owed(), cap);
    assert!(!r.file().exists());
    // still in the way
    r.live.form_open();
    assert_eq!(r.owed(), cap);
    // out of the way: nothing runs by itself, the next look writes it
    std::fs::remove_dir_all(&way).unwrap();
    assert_eq!(r.owed(), cap);
    assert!(!r.file().exists());
    r.live.form_open();
    assert_eq!(r.written(), cap);
    // and that was the last time
    std::fs::remove_file(r.file()).unwrap();
    r.live.unlocks_again();
    r.live.form_open();
    assert_eq!(r.owed(), BTreeSet::new());
    assert!(!r.file().exists());
}

#[test]
fn the_open_editor_says_what_the_library_says_now() {
    let games = |n: i64| (1..=n).map(|i| game(i, 1, true, false)).collect();
    let r = rig(games(1), &SOME, None);
    r.press("hat", "beanie");
    let words = |n: i64| format!("Mark 3 games as favourites. So far: {n}.");
    assert_eq!(r.said("hat", "cap").2, words(1));
    *r.live.rows.borrow_mut() = games(2);
    r.live.unlocks_again();
    assert_eq!(r.said("hat", "cap"), (false, "lock".into(), words(2)));
    *r.live.rows.borrow_mut() = games(3);
    r.live.unlocks_again();
    assert_eq!(r.said("hat", "cap"), (true, String::new(), String::new()));
    // what was being chosen is still on
    assert_eq!(r.worn("hat"), "beanie");
    // nothing new, or another page: the form is left alone
    assert!(!r.live.unlocks_check());
    r.live.form_set_page_id("motion");
    let page = || text(&field(&r.live.get("Forms", "current"), "id"));
    let was = page();
    r.live.rows.borrow_mut().push(game(9, 5, false, false));
    r.live.unlocks_again();
    assert_eq!(page(), was);
    assert_ne!(was, "avatar");
}

#[test]
fn the_colours_of_the_top_leave_with_the_fan_tee_and_come_back_after_it() {
    let mut most = game(2, 9, false, false);
    most.name = "Two".into();
    let r = rig(vec![game(1, 3, false, false), most], &SOME, None);
    r.known();
    // the plain tee stands in for the fan tee
    r.live.unlocks.tee.set(("top", "tee"));
    r.live.unlocks_again();
    let free = (true, String::new(), String::new());
    r.press("top", "hoodie");
    r.press("top-color", "red");
    let before = r.look();
    assert_eq!(r.said("top-color", "navy"), free);
    let grid = r.grid_of("top");
    assert!(grid.contains(&"top-color".to_owned()), "{grid:?}");
    assert_eq!(r.row_says("top"), (true, String::new()));

    r.press("top", "tee");
    let on = r.look();
    assert_eq!(on.0["top"], "tee");
    // his colour would change nothing: its row is not there, as with every other one, and the row of the tops says why
    let less: Vec<_> = (grid.iter()).filter(|x| *x != "top-color").collect();
    assert_eq!(r.grid_of("top").iter().collect::<Vec<_>>(), less);
    let why = "The fan T-shirt is in the colours of Two.".to_owned();
    assert_eq!(r.row_says("top"), (true, why));
    // only this row, and no top is said to be out of reach
    assert_eq!(r.said("hat", "beanie"), free);
    assert_eq!(r.said("top", "hoodie"), free);
    assert_eq!(r.said("top", "tee"), free);
    assert_eq!(r.row_says("hat"), (true, String::new()));
    // a theme that still shows it: neither a press nor a step does anything there
    let (i, _) = r.choice("top-color", "navy");
    assert!(r.live.avatar_refused("top-color", i));
    r.press("top-color", "navy");
    r.live.form_step("top-color", 1.0);
    r.live.form_step("top-color", -1.0);
    assert_eq!(r.look(), on);

    // another top: his colour is there as it was, and the row is back
    r.press("top", "hoodie");
    assert_eq!(r.look(), before);
    assert_eq!(r.grid_of("top"), grid);
    assert_eq!(r.row_says("top"), (true, String::new()));
    assert_eq!(r.said("top-color", "navy"), free);
    r.press("top-color", "navy");
    assert_eq!(r.worn("top-color"), "navy");
}

#[test]
fn without_a_game_the_colours_of_the_fan_tee_are_the_players() {
    // no game was played, so there are no colours of one: the row works on this tee as on the others
    let r = rig(vec![game(1, 0, false, false)], &SOME, None);
    r.known();
    r.live.unlocks.tee.set(("top", "tee"));
    r.live.unlocks_again();
    assert!(r.live.unlocks.fan.borrow().is_none());
    r.press("top", "tee");
    assert!(r.grid_of("top").contains(&"top-color".to_owned()));
    assert_eq!(r.row_says("top"), (true, String::new()));
    r.press("top-color", "navy");
    assert_eq!(r.worn("top-color"), "navy");
}

/// The host refuses what a closed row would give, whoever asks: the page, the shoulder buttons or another theme.
#[test]
fn a_row_that_is_hidden_whole_refuses_every_choice() {
    let r = rig(vec![game(1, 4, false, false)], &[], None);
    r.known();
    let v = r.live.avatar.get().unwrap();
    r.press("hat", "beanie");
    r.press("top", "hood");
    let on = r.look();
    assert_eq!(
        (r.worn("top"), r.worn("hat")),
        ("hood".into(), "beanie".into())
    );
    for (row, other) in [("hat", "bucket"), ("hair", "bob")] {
        assert_eq!(r.row_says(row), (false, "Hidden by the hood".into()));
        let (i, _) = r.choice(row, other);
        assert!(r.live.avatar_refused(row, i), "{row}");
        r.press(row, other);
        r.live.form_choose(row, i);
        r.live.form_step(row, 1.0);
        r.live.form_step(row, -1.0);
        assert_eq!(r.look(), on, "{row}");
    }
    // the rows that show are as open as ever
    let (i, _) = r.choice("glasses", "glasses");
    assert!(!r.live.avatar_refused("glasses", i));
    r.press("glasses", "glasses");
    assert_eq!(r.worn("glasses"), "glasses");
    r.live.form_step("glasses", 1.0);
    assert_ne!(r.worn("glasses"), "glasses");

    // what sets a whole look does not go through the rows: Start again and Random change the hidden rows too
    r.live.form_activate("reset");
    assert_eq!(r.worn("hat"), "none");
    assert_ne!(r.worn("top"), "hood");
    let mut hats = BTreeSet::new();
    for i in 0..200u64 {
        r.press("top", "hood");
        v.with(|x, now| x.with_cast(now, |c| c.form_random(i * 7919)));
        r.live.show_form();
        hats.insert(r.worn("hat"));
    }
    assert!(hats.len() > 1, "{hats:?}");

    // and a kept look with a hood and a hat comes back whole
    r.live.form_activate("reset");
    r.press("hat", "beanie");
    r.press("top", "hood");
    r.live.form_save();
    let kept = r.look();
    r.live.form_close();
    r.live.form_open();
    r.live.form_set_page_id("avatar");
    assert_eq!(r.look(), kept);
    assert_eq!(r.worn("hat"), "beanie");
    // without the hood the hat can be changed again
    r.press("top", "hoodie");
    r.press("hat", "bucket");
    assert_eq!(r.worn("hat"), "bucket");
}

/// A choice that would not show can still be made: it is open, and only its words say that it is hidden. The theme draws
/// such a one faint.
#[test]
fn a_choice_that_would_not_show_is_open_and_says_so() {
    let r = rig(vec![game(1, 4, false, false)], &[], None);
    let open = |why: &str| (true, String::new(), why.to_owned());
    let phones = ["headphones", "both"];
    for on in phones {
        assert_eq!(r.said("glasses", on), open(""));
    }
    r.press("hat", "beanie");
    for on in phones {
        assert_eq!(r.said("glasses", on), open("The hat hides the headphones"));
    }
    assert_eq!(r.said("glasses", "glasses"), open(""));
    r.press("top", "hood");
    for on in phones {
        assert_eq!(r.said("glasses", on), open("The hood hides the headphones"));
    }
    // it is made, and the row says what it said on the choice
    r.press("glasses", "headphones");
    assert_eq!(r.worn("glasses"), "headphones");
    assert_eq!(
        r.row_says("glasses"),
        (true, "The hood hides the headphones".into())
    );
    r.press("top", "trench");
    assert_eq!(
        r.said("bottom", "shorts"),
        open("The coat hides the shorts")
    );
    assert_eq!(r.said("bottom", "skirt"), open("The coat hides the skirt"));
    assert_eq!(r.said("bottom", "jeans"), open(""));
}

/// Only to look into the editor asks for nothing on the way out, also when the figure in use is a file of the user's own.
#[test]
fn a_file_of_ones_own_is_not_unsaved_before_something_changed() {
    let r = rig(vec![game(1, 4, false, false)], &[], None);
    let v = r.live.avatar.get().unwrap();
    r.live.form_close();
    let mine = lco_avatar::cast::OwnFile {
        id: format!("{:016x}", 1),
        label: "Mine".into(),
        stamp: 1,
    };
    let id = format!("file:{}", mine.id);
    v.with(|x, now| {
        x.with_cast(now, |c| {
            c.folder(vec![mine], None);
            c.take(&id);
        })
    });
    let source = || v.with(|x, now| x.with_cast(now, |c| c.source().to_owned()));
    assert_eq!(source(), "file");
    r.live.form_open();
    r.live.form_set_page_id("avatar");
    assert!(!r.unsaved(), "only opened");
    r.press("hat", "beanie");
    assert!(r.unsaved(), "changed");
    r.press("hat", "none");
    assert!(!r.unsaved(), "changed back");
    r.live.form_close();
    assert_eq!(source(), "file");
}

#[test]
fn what_is_only_looked_at_is_never_kept() {
    let r = rig(vec![game(1, 1, false, false)], &SOME, None);
    r.known();
    r.press("hat", "beanie");
    let v = r.live.avatar.get().unwrap();
    // the page looks at it: its tile and the mirror ask for this picture
    let (_, c) = r.choice("hat", "cap");
    let tried = v.with(|x, now| x.with_cast(now, |c_| c_.spec(&text(&field(&c, "figure")))));
    assert_eq!(tried.unwrap().look.unwrap().0["hat"], "cap");
    r.press("hat", "cap");
    r.live.form_save();
    r.live.form_set_page_id("avatar");
    assert_eq!(r.worn("hat"), "beanie");
    // nor does Random or Reset bring it
    let none = || {
        let l = r.look();
        SOME.iter()
            .all(|u| l.0.get(u.row).is_none_or(|c| c != u.choice))
    };
    for i in 0..300u64 {
        v.with(|x, now| x.with_cast(now, |c| c.form_random(i * 7919)));
        assert!(none(), "{i}");
    }
    r.live.form_activate("reset");
    assert!(none());
}

#[test]
fn the_fan_tee_is_of_the_most_played_game() {
    let mut most = game(2, 9, false, false);
    most.name = "Two".into();
    let r = rig(
        vec![game(1, 3, false, false), most, game(3, 50, false, true)],
        &SOME,
        None,
    );
    let fan = || r.live.unlocks.fan.borrow().clone();
    // no cover: the colour its tile is drawn in
    r.live.fan_look();
    let a = lco_api::media::accent_of("2");
    let plain = from_one([a.red(), a.green(), a.blue()]).map(hex);
    let f = fan().unwrap();
    assert_eq!((f.id, f.name.as_str(), &f.colours), (2, "Two", &plain));

    // its cover: red with a blue band
    let mut p = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(60, 90);
    let wide = p.width() as usize;
    for (i, px) in p.make_mut_slice().iter_mut().enumerate() {
        *px = if i / wide < 60 {
            slint::Rgba8Pixel::new(190, 30, 30, 255)
        } else {
            slint::Rgba8Pixel::new(30, 60, 190, 255)
        };
    }
    let i = Image::from_rgba8(p);
    let art = (Some(i.clone()), i, false);
    // the cover of another game changes nothing
    r.live.art.borrow_mut().insert(1, art.clone());
    r.live.unlocks_cover(1);
    assert_eq!(fan().unwrap().colours, plain);
    r.live.art.borrow_mut().insert(2, art);
    r.live.unlocks_cover(2);
    let c = fan().unwrap().colours;
    assert_ne!(c, plain);
    let part = |c: &str, n: usize| u8::from_str_radix(&c[n..n + 2], 16).unwrap();
    assert!(part(&c[0], 1) > 2 * part(&c[0], 5), "a red cloth: {c:?}");
    assert!(part(&c[1], 5) > part(&c[1], 1), "a blue trim: {c:?}");

    // a library that is not read keeps it; one where nothing was played has none
    r.live.rows.borrow_mut().clear();
    r.live.fan_look();
    assert!(fan().is_some());
    *r.live.rows.borrow_mut() = vec![game(1, 0, false, false)];
    r.live.fan_look();
    assert_eq!(fan(), None);
}
