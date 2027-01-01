//! Tests of what the page "updates" says. SPDX-License-Identifier: GPL-3.0-only
use super::super::updates_words::Wrong;
use super::*;
use lco_parts::page::For;
use lco_update::Version;
use lco_update::fetch::Trouble;
use lco_update::place::Kind;
use lco_update::state::{Failed, Named, Next, State, Why};

const HERE: Version = Version::new(0, 1, 0);

/// What is known of Foyer, as plain as it gets.
struct Case {
    state: State,
    busy: FoyerBusy,
    wrong: Option<Wrong>,
    kind: Kind,
    game: bool,
    place: Place,
    half: bool,
    parts: Parts,
    goes: bool,
}

impl Case {
    fn new() -> Case {
        Case {
            state: State {
                looked: 1_795_200_000,
                ..State::default()
            },
            busy: FoyerBusy::No,
            wrong: None,
            kind: Kind::Home,
            game: false,
            place: Place::Itself,
            half: false,
            parts: Parts::default(),
            goes: false,
        }
    }
    /// 0.2.0 is out.
    fn newer() -> Case {
        let mut c = Case::new();
        c.state.found = Some(foyer::sample());
        c
    }
    fn with<R>(&self, f: impl FnOnce(&Seen) -> R) -> R {
        let v = View {
            kind: self.kind,
            here: &HERE,
            since: None,
            state: &self.state,
            busy: self.busy,
            wrong: self.wrong.as_ref(),
            game: self.game,
            place: self.place,
            half: self.half,
            now: UNIX_EPOCH + Duration::from_secs(1_795_203_600),
        };
        f(&Seen {
            foyer: &v,
            parts: &self.parts,
            auto: false,
            goes: self.goes,
        })
    }
    fn card(&self) -> Card {
        self.with(|s| s.card())
    }
    fn news(&self) -> (String, Vec<UpdateNews>) {
        self.with(|s| s.news())
    }
}

fn part(name: &'static str, version: &str) -> Part {
    Part {
        name,
        version: version.into(),
        notes: format!("- {name} has news."),
        size: 10 << 20,
    }
}

fn ids(c: &Card) -> Vec<&str> {
    c.buttons.iter().map(|b| b.id.as_str()).collect()
}

fn named() -> Named {
    let i = foyer::sample();
    Named {
        id: String::new(),
        version: i.version,
        db: i.db,
        time: i.time,
    }
}

#[test]
fn nothing_new_is_one_button() {
    let c = Case::new().card();
    assert_eq!((c.state, c.tone), ("current", "good"));
    assert_eq!(c.title, "Foyer is up to date");
    assert_eq!(c.lines[0], "Version 0.1.0");
    assert!(c.lines[1].starts_with("Last check: "), "{:?}", c.lines);
    assert_eq!(ids(&c), [LOOK]);
    let mut n = Case::new();
    n.state.looked = 0;
    let c = n.card();
    assert_eq!((c.state, c.title.as_str()), ("", "Foyer 0.1.0"));
    assert_eq!(ids(&c), [LOOK]);
}

#[test]
fn a_new_foyer_comes_with_all_its_parts() {
    let mut n = Case::newer();
    n.parts.new = vec![part("Lutris", "0.5.24-1")];
    let c = n.card();
    assert_eq!(
        (c.state, c.title.as_str()),
        ("ready", "Foyer 0.2.0 is ready")
    );
    assert_eq!(
        c.lines,
        ["97 MB. Foyer restarts once at the end.", "You have 0.1.0."]
    );
    assert_eq!(ids(&c), [UPDATE, LATER]);
    let (side, news) = n.news();
    assert_eq!(side, "Foyer 0.2.0");
    assert_eq!(news.len(), 3);
    assert!(news.iter().all(|p| p.kind == "item"));
}

#[test]
fn while_it_comes_it_says_how_far_it_is() {
    let mut n = Case::newer();
    n.state.wanted = true;
    n.busy = FoyerBusy::Fetching(97 << 19);
    let c = n.card();
    assert_eq!(c.state, "working");
    assert_eq!(c.title, "Foyer 0.2.0 is on its way");
    assert!((c.progress - 0.5).abs() < 0.001, "{}", c.progress);
    assert_eq!(ids(&c), [STOP]);
    assert!(c.lines[1].starts_with("You can leave"), "{:?}", c.lines);
    n.goes = true;
    assert_eq!(
        n.card().lines[1],
        "Foyer restarts by itself when it is done."
    );
    n.busy = FoyerBusy::Checking;
    assert_eq!((n.card().progress, ids(&n.card())), (-1.0, vec![STOP]));
    // a game began: it goes on after it
    n.busy = FoyerBusy::No;
    n.game = true;
    let c = n.card();
    assert_eq!(c.lines, ["The download goes on when the game is closed."]);
    assert_eq!((c.state, ids(&c)), ("working", vec![STOP]));
    // it is there
    n.game = false;
    n.state.wanted = false;
    n.state.next = Some(Next::update(named()));
    let c = n.card();
    assert_eq!(
        (c.state, c.title.as_str()),
        ("restart", "Foyer 0.2.0 is here")
    );
    assert_eq!(ids(&c), [RESTART, LATER]);
    assert!(c.buttons[0].enabled);
    n.game = true;
    assert!(!n.card().buttons[0].enabled, "not out of a game");
}

#[test]
fn what_failed_can_be_tried_again() {
    let mut n = Case::newer();
    n.wrong = Some(Wrong {
        get: true,
        why: Trouble::Room(300 << 20),
        there: 0,
    });
    let c = n.card();
    assert_eq!((c.state, c.tone), ("trouble", "warn"));
    assert_eq!(c.title, "The download did not come through");
    assert!(c.lines[0].contains("300 MB"), "{:?}", c.lines);
    assert_eq!(ids(&c), [UPDATE, LATER]);
    assert_eq!(c.buttons[0].text, "Try again");
    // the version that did not start here
    n.wrong = None;
    n.state.failed = Some(Failed {
        version: foyer::sample().version,
        why: Why::Unfit,
    });
    let c = n.card();
    assert_eq!(c.title, "Foyer 0.2.0 did not go in");
    assert_eq!(c.state, "trouble");
    // the look itself
    let mut n = Case::new();
    n.wrong = Some(Wrong {
        get: false,
        why: Trouble::Offline,
        there: 0,
    });
    let c = n.card();
    assert_eq!(
        (c.state, c.title.as_str()),
        ("trouble", "Foyer could not check")
    );
    assert_eq!(
        c.lines[0],
        "Could not check for a new version. Check the connection."
    );
    assert_eq!(ids(&c), [LOOK]);
}

#[test]
fn parts_alone_are_one_update_too() {
    let mut n = Case::new();
    n.parts.new = vec![part("Lutris", "0.5.24-1")];
    let c = n.card();
    assert_eq!(
        (c.state, c.title.as_str()),
        ("ready", "Lutris 0.5.24-1 is ready")
    );
    assert_eq!(c.lines, ["10 MB. Foyer goes on running."]);
    assert_eq!(ids(&c), [PARTS, LATER]);
    let (side, news) = n.news();
    assert_eq!((side.as_str(), news.len()), ("Lutris 0.5.24-1", 1));
    n.parts.new.push(part("Recorder", "1.2"));
    n.parts.new.push(part("Controllers", "3.0"));
    n.parts.asks = true;
    let c = n.card();
    assert_eq!(c.title, "3 updates are ready");
    assert_eq!(
        c.lines,
        [
            "Lutris, Recorder and Controllers.",
            "30 MB. Your desktop asks for your password."
        ]
    );
    // each under its name
    let kinds: Vec<_> = n.news().1.into_iter().map(|p| p.kind).collect();
    assert_eq!(kinds, ["title", "item", "title", "item", "title", "item"]);
    n.game = true;
    assert!(n.card().lines[1].ends_with("when the game is closed."));
    // one of them is at work
    n.parts.job = Some(Job {
        name: "Recorder",
        busy: Busy::Fetching(1, 4),
        more: 2,
    });
    let c = n.card();
    assert_eq!(
        (c.state, c.title.as_str()),
        ("working", "Updating: Recorder")
    );
    assert_eq!(c.progress, 0.25);
    assert_eq!(c.lines[1], "2 more come after it.");
    assert_eq!(ids(&c), [STOP_PARTS]);
    n.parts.job.as_mut().unwrap().busy = Busy::Waiting(For::Game);
    assert_eq!(n.card().lines[0], "It waits until the game is closed.");
}

#[test]
fn a_part_that_failed_says_so_beside_what_is_left() {
    let mut n = Case::new();
    n.parts.wrong = vec!["Recorder: There is not enough room on the disk.".into()];
    let c = n.card();
    assert_eq!((c.state, c.tone), ("current", "warn"));
    assert!(c.lines.last().unwrap().starts_with("Recorder: "));
    // a theme that was exchanged waits for the next start
    let mut n = Case::new();
    n.parts.old = vec![part("Lumen", "1.1.0-1")];
    let c = n.card();
    assert_eq!(
        (c.state, c.lines[0].as_str()),
        ("restart", "Lumen changes when Foyer starts again.")
    );
    assert_eq!(ids(&c), [RESTART_PARTS, LATER]);
    // and what it brings stands beside it
    let (side, news) = n.news();
    assert_eq!(side, "Lumen 1.1.0-1");
    assert_eq!(news[0].text, "Lumen has news.");
}

/// A copy of Foyer that came without its notes (a build of one's own) has those that the last look saw.
#[test]
fn the_notes_of_the_installed_version_are_taken_from_the_last_look() {
    let mut n = Case::new();
    assert!(n.news().1.is_empty());
    let mut i = foyer::sample();
    i.version = HERE;
    n.state.found = Some(i);
    let (side, news) = n.news();
    assert_eq!((side.as_str(), news.is_empty()), ("Foyer 0.1.0", false));
    assert_eq!(n.card().state, "current");
    // an older one's say nothing about it
    let mut i = foyer::sample();
    i.version = Version::new(0, 0, 9);
    n.state.found = Some(i);
    assert!(n.news().1.is_empty());
}

#[test]
fn a_look_goes_before_what_was_known() {
    let mut n = Case::newer();
    n.busy = FoyerBusy::Looking;
    let c = n.card();
    assert_eq!((c.state, c.buttons[0].enabled), ("looking", false));
    n.busy = FoyerBusy::No;
    n.parts.looking = true;
    assert_eq!(n.card().state, "looking");
}

#[test]
fn a_copy_that_cannot_change_itself_says_who_can() {
    let mut n = Case::newer();
    n.kind = Kind::Package;
    let c = n.card();
    assert_eq!((c.state, c.title.as_str()), ("ready", "Foyer 0.2.0 is out"));
    assert_eq!(ids(&c), [LOOK]);
    assert!(!c.lines[0].is_empty());
    // its parts are updated all the same
    n.parts.new = vec![part("Lutris", "0.5.24-1")];
    assert_eq!(ids(&n.card()), [PARTS, LATER]);
    assert_eq!(n.news().0, "Lutris 0.5.24-1");
}

#[test]
fn files_that_are_half_exchanged_come_first() {
    let mut n = Case::newer();
    n.half = true;
    let c = n.card();
    assert_eq!((c.state, ids(&c)), ("restart", vec![RESTART]));
    n.half = false;
    for place in [Place::Another, Place::Moved] {
        n.place = place;
        assert_eq!(n.card().state, "restart", "{place:?}");
    }
    n.place = Place::Gone;
    let c = n.card();
    assert_eq!((c.state, c.buttons.len()), ("trouble", 0));
}

fn say(t: &str) -> Vec<(String, String, String)> {
    let l = pieces(t).into_iter();
    l.map(|p| (p.kind, p.lead, p.text)).collect()
}

fn piece(kind: &str, lead: &str, text: &str) -> (String, String, String) {
    (kind.into(), lead.into(), text.into())
}

#[test]
fn the_plain_notes_of_a_release_are_items() {
    assert_eq!(
        say("- Steam takes less memory.\n- Lutris comes along. It keeps a library of its own.\n"),
        [
            piece("item", "", "Steam takes less memory."),
            piece(
                "item",
                "Lutris comes along.",
                "It keeps a library of its own."
            ),
        ]
    );
}

#[test]
fn a_page_in_markdown_keeps_what_matters_to_who_has_foyer() {
    let t = "# Foyer 0.3.1\n\nOne paragraph\nin two lines.\n\n## New\n\n- **One update.** Foyer and `all` its parts,\n  see [the guide](https://x.y/z).\n- **Lumen** has a button.\n\n## Repaired\n\n## Download\n\n- a file\n\nmore of it\n\n## Changed\n\n- **Shorter.**\n";
    assert_eq!(
        say(t),
        [
            piece("text", "", "One paragraph in two lines."),
            piece("head", "", "New"),
            piece(
                "item",
                "One update.",
                "Foyer and all its parts, see the guide."
            ),
            piece("item", "", "Lumen has a button."),
            piece("head", "", "Changed"),
            piece("item", "", "Shorter."),
        ]
    );
}

#[test]
fn headings_without_a_mark_are_headings_too() {
    assert_eq!(
        say("New:\n- a\n\nRepaired\n- b [not a link]\n\nThat is all."),
        [
            piece("head", "", "New"),
            piece("item", "", "a"),
            piece("head", "", "Repaired"),
            piece("item", "", "b [not a link]"),
            piece("text", "", "That is all."),
        ]
    );
    assert!(say("").is_empty());
}

#[test]
fn every_word_stands_without_a_long_dash() {
    for n in [Case::new(), Case::newer()] {
        let (c, b) = n.with(|s| (s.card(), s.below()));
        let words = (c.lines.into_iter().chain([c.title])).chain(
            c.buttons
                .into_iter()
                .chain(b)
                .flat_map(|r| [r.text, r.help]),
        );
        for w in words {
            assert!(!w.contains('\u{2014}') && !w.contains('\u{2013}'), "{w}");
        }
    }
}
