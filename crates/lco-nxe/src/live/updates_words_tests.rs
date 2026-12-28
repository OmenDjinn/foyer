use super::NOW as HOW;
use super::*;
use lco_update::state::{About, Failed, Named, Next};

fn v(t: &str) -> Version {
    Version::parse(t).unwrap()
}

/// 2026-11-20, a day after the sample's release.
const TODAY: u64 = 1_795_200_000;

fn set(version: &str) -> Named {
    Named {
        id: "x".into(),
        version: v(version),
        db: 5,
        time: 0,
    }
}

/// The page of a home copy of 0.1.0; a test changes what it is about.
struct Page {
    kind: Kind,
    here: Version,
    state: State,
    busy: Busy,
    wrong: Option<Wrong>,
    game: bool,
    place: Place,
    half: bool,
}

impl Page {
    fn new(state: State) -> Page {
        Page {
            kind: Kind::Home,
            here: v("0.1.0"),
            state,
            busy: Busy::No,
            wrong: None,
            game: false,
            place: Place::Itself,
            half: false,
        }
    }

    /// One that has seen version 0.2.0.
    fn out() -> Page {
        Page::new(State {
            looked: TODAY - 60,
            found: Some(sample()),
            ..State::default()
        })
    }

    fn view<R>(&self, f: impl FnOnce(&View) -> R) -> R {
        f(&View {
            kind: self.kind,
            here: &self.here,
            since: None,
            state: &self.state,
            busy: self.busy,
            wrong: self.wrong.as_ref(),
            game: self.game,
            place: self.place,
            half: self.half,
            now: time(TODAY),
        })
    }

    fn main(&self) -> Row {
        self.view(|v| v.rows()).remove(0)
    }

    /// The ids of the rows, a greyed one in brackets.
    fn ids(&self) -> Vec<String> {
        self.view(|v| v.rows())
            .iter()
            .map(|r| {
                if r.on {
                    r.id.into()
                } else {
                    format!("({})", r.id)
                }
            })
            .collect()
    }

    fn wrong(mut self, get: bool, why: Trouble, there: u64) -> Page {
        self.wrong = Some(Wrong { get, why, there });
        self
    }
}

#[test]
fn without_a_newer_version_the_page_offers_a_look() {
    let mut p = Page::new(State::default());
    assert_eq!(p.ids(), [LOOK]);
    assert_eq!(p.main().label, "Check for updates");
    assert_eq!(p.main().help, "See if there is a new version of Foyer.");
    p.state.looked = TODAY;
    assert_eq!(p.main().help, "No version has been published yet.");
    p.state.found = Some(sample());
    p.here = v("0.2.0");
    assert_eq!(p.main().help, "Foyer is up to date.");
    p.here = v("0.2.0+abc");
    assert_eq!(p.main().help, "Foyer is up to date.");
    p.here = v("0.3.0");
    assert_eq!(
        p.main().help,
        "Your copy is newer than the published one, 0.2.0."
    );
    assert_eq!(p.ids(), [LOOK], "the notes of an older version are no news");
    p.busy = Busy::Looking;
    assert_eq!(p.ids(), [HOW]);
    // a version without a package for this copy
    let mut p = Page::out();
    p.state.found.as_mut().unwrap().files.clear();
    assert_eq!(p.main().id, LOOK);
    assert_eq!(p.main().help, "0.2.0 is out, but not for this kind of PC.");
}

#[test]
fn a_newer_version_goes_from_the_offer_to_the_restart() {
    let mut p = Page::out();
    assert_eq!(p.ids(), [GET, NEWS]);
    assert_eq!(p.main().label, "Update to 0.2.0");
    assert_eq!(
        p.main().help,
        "Downloads 97 MB. It goes in when Foyer restarts."
    );
    // pressed: until the first bytes, while they come, while they are checked
    p.state.wanted = true;
    assert_eq!(p.ids(), [HOW, STOP, NEWS]);
    assert_eq!(p.main().label, "Starting the download...");
    p.busy = Busy::Looking;
    assert_eq!(
        p.main().label,
        "Starting the download...",
        "it reads the list anew"
    );
    p.busy = Busy::Fetching(43 << 20);
    assert_eq!(p.main().label, "Downloading 44 %");
    assert_eq!(p.ids(), [HOW, STOP, NEWS]);
    p.busy = Busy::Fetching(200 << 20);
    assert_eq!(p.main().label, "Downloading 100 %");
    assert!(p.main().help.starts_with("97 MB of 97 MB."));
    p.busy = Busy::Checking;
    assert_eq!(p.main().label, "Checking the download...");
    // a game: it waits
    p.busy = Busy::No;
    p.game = true;
    assert_eq!(p.main().label, "Waiting for the game to close");
    assert_eq!(p.ids(), [HOW, STOP, NEWS]);
    // ready
    p.state.wanted = false;
    p.state.next = Some(Next::update(set("0.2.0")));
    assert_eq!(p.ids(), [&format!("({RESTART})"), NEWS]);
    assert_eq!(p.main().help, CLOSE_GAME);
    p.game = false;
    assert_eq!(p.ids(), [RESTART, NEWS]);
    assert_eq!(p.main().label, "Restart now");
    assert!(p.main().help.starts_with("0.2.0 is ready."));
}

#[test]
fn a_ready_version_stays_when_a_newer_one_comes_out() {
    let mut p = Page::out();
    p.state.next = Some(Next::update(set("0.1.5")));
    assert_eq!(p.ids(), [RESTART, GET, NEWS]);
    let second = p.view(|v| v.rows()).remove(1);
    assert_eq!(second.label, "Download 0.2.0 instead");
    assert!(second.help.ends_with("The download is 97 MB."));
    let p = p.wrong(true, Trouble::Room(300 << 20), 0);
    assert_eq!(p.main().label, "Restart now");
    assert_eq!(
        p.view(|v| v.rows()).remove(1).help,
        "Not enough room on the disk. 300 MB are needed."
    );
}

#[test]
fn what_went_wrong_is_said_in_words() {
    let get = |why, there| Page::out().wrong(true, why, there).main();
    let room = get(Trouble::Room(300 << 20), 0);
    assert_eq!((room.id, room.label.as_str()), (GET, "Try again"));
    assert_eq!(
        get(Trouble::Cut, 50 << 20).help,
        "The connection was lost at 51 %. The download goes on by itself."
    );
    assert_eq!(
        get(Trouble::Offline, 0).help,
        "No connection. Foyer tries again by itself."
    );
    assert_eq!(
        get(Trouble::Unfit("exit 1".into()), 0).help,
        "It does not run on this PC. You keep 0.1.0."
    );
    let look = |why| Page::out().wrong(false, why, 0);
    // the look failed, but what was found before can still be had
    assert_eq!(look(Trouble::Offline).main().label, "Update to 0.2.0");
    let mut p = Page::new(State::default()).wrong(false, Trouble::Offline, 0);
    assert_eq!(
        (p.main().id, p.main().label.as_str()),
        (LOOK, "Check for updates")
    );
    assert_eq!(
        p.main().help,
        "Could not check for a new version. Check the connection."
    );
    p = p.wrong(false, Trouble::Newer(2), 0);
    assert_eq!(p.main().help, TOO_OLD);
    // a look on the way to a download that is wanted
    let mut p = look(Trouble::Broken("x".into()));
    p.state.wanted = true;
    assert_eq!(p.ids(), [GET, STOP, NEWS]);
    assert_eq!(p.main().help, "The list of versions could not be read.");
    // everything that can go wrong has words, except what the person did
    for why in [
        Trouble::Offline,
        Trouble::Unsafe,
        Trouble::Nothing,
        Trouble::Gone,
        Trouble::Status(503),
        Trouble::Cut,
        Trouble::Broken("x".into()),
        Trouble::Newer(2),
        Trouble::Disk("x".into()),
        Trouble::Room(1),
        Trouble::Unfit("x".into()),
    ] {
        assert!(look_trouble(&why).ends_with('.'), "{why:?}");
        assert!(get(why, 0).help.ends_with('.'));
    }
}

#[test]
fn a_version_that_failed_here_can_be_tried_again() {
    let mut p = Page::out();
    for (why, says) in [
        (Why::Unfit, "0.2.0 does not run on this PC. You keep 0.1.0."),
        (
            Why::Start,
            "0.2.0 did not start properly, so Foyer went back to 0.1.0.",
        ),
        (
            Why::Files,
            "Foyer could not replace its files. Nothing was changed.",
        ),
    ] {
        p.state.failed = Some(Failed {
            version: v("0.2.0"),
            why,
        });
        assert_eq!(p.main().label, "Try again");
        assert_eq!(p.main().help, says);
    }
    p.state.failed.as_mut().unwrap().version = v("0.1.9");
    assert_eq!(p.main().label, "Update to 0.2.0");
}

#[test]
fn the_way_back_is_there_as_long_as_a_version_is_kept() {
    let mut p = Page::new(State {
        previous: Some(set("0.0.9")),
        ..State::default()
    });
    assert_eq!(p.ids(), [LOOK, BACK]);
    assert_eq!(p.view(|v| v.rows())[1].label, "Go back to 0.0.9");
    let (title, body, button) = p.view(|v| v.back_question(None)).unwrap();
    assert_eq!((title.as_str(), button), ("Go back to 0.0.9?", "Go back"));
    assert_eq!(body, "Foyer restarts with the version you had before.");
    let (_, body, _) = p
        .view(|v| v.back_question(Some(time(TODAY - 5 * 86_400))))
        .unwrap();
    assert!(body.contains("how they were on 15 Nov"), "{body}");
    p.game = true;
    assert_eq!(p.ids(), [LOOK, &format!("({BACK})")]);
    // after a way back the newer one is the one that is kept
    p.game = false;
    p.state.previous = Some(set("0.2.0"));
    assert_eq!(p.view(|v| v.rows())[1].label, "Return to 0.2.0");
    let (title, _, button) = p.view(|v| v.back_question(None)).unwrap();
    assert_eq!((title.as_str(), button), ("Return to 0.2.0?", "Return"));
}

#[test]
fn the_version_that_is_kept_is_not_downloaded_again() {
    let mut p = Page::out();
    p.state.previous = Some(set("0.2.0"));
    assert_eq!(p.ids(), [BACK, LOOK, NEWS]);
    assert_eq!(p.main().label, "Return to 0.2.0");
    // one that went out by itself says why
    p.state.failed = Some(Failed {
        version: v("0.2.0"),
        why: Why::Start,
    });
    assert_eq!((p.main().id, p.main().label.as_str()), (BACK, "Try again"));
    assert_eq!(
        p.main().help,
        "0.2.0 did not start properly, so Foyer went back to 0.1.0."
    );
    let (title, body, button) = p.view(|v| v.back_question(None)).unwrap();
    assert_eq!((title.as_str(), button), ("Try 0.2.0 again?", "Try again"));
    assert!(body.contains("goes back to 0.1.0 by itself"), "{body}");
    p.game = true;
    assert_eq!(p.ids(), [&format!("({BACK})"), LOOK, NEWS]);
    assert_eq!(p.main().help, CLOSE_GAME);
    // a newer one that is out is an update, and the kept one is still there
    p.game = false;
    p.state.previous = Some(set("0.1.5"));
    assert_eq!(p.ids(), [GET, NEWS, BACK]);
}

#[test]
fn a_copy_that_changed_on_the_disk_only_offers_the_restart() {
    for (half, place, says) in [
        (true, Place::Itself, "could not be exchanged"),
        (false, Place::Another, "Another copy of Foyer was installed"),
        (false, Place::Moved, "was moved"),
    ] {
        let mut p = Page::out();
        p.state.previous = Some(set("0.0.9"));
        (p.half, p.place) = (half, place);
        assert_eq!(p.ids(), [RESTART, NEWS]);
        assert!(p.main().help.contains(says), "{}", p.main().help);
        p.game = true;
        assert_eq!(p.main().help, CLOSE_GAME);
    }
    // there is nothing a restart would find
    let mut p = Page::out();
    p.state.previous = Some(set("0.0.9"));
    p.place = Place::Gone;
    p.state.next = p.state.previous.clone().map(Next::update);
    assert_eq!(p.ids(), [HOW, NEWS]);
    assert!(p.main().help.contains("Start Foyer from its file"));
}

/// An AppImage changes itself as a home copy does. It has a download of its own.
#[test]
fn an_appimage_has_the_page_of_a_home_copy() {
    let mut p = Page::out();
    (p.kind, p.state.image) = (Kind::Image, true);
    assert_eq!(p.main().id, LOOK);
    assert_eq!(p.main().help, "0.2.0 is out, but not for this kind of PC.");
    let files = &mut p.state.found.as_mut().unwrap().files;
    let image = lco_update::index::Package {
        size: 175 << 20,
        ..files[lco_update::index::HOME].clone()
    };
    files.insert(lco_update::index::IMAGE.into(), image);
    assert_eq!(p.ids(), [GET, NEWS]);
    assert_eq!(
        p.main().help,
        "Downloads 175 MB. It goes in when Foyer restarts."
    );
    p.state.wanted = true;
    p.busy = Busy::Fetching(35 << 20);
    assert_eq!(p.main().label, "Downloading 20 %");
    assert_eq!(p.ids(), [HOW, STOP, NEWS]);
    p.busy = Busy::No;
    p.state.wanted = false;
    p.state.next = Some(Next::update(set("0.2.0")));
    p.state.previous = Some(set("0.0.9"));
    assert_eq!(p.ids(), [RESTART, NEWS, BACK]);
    let home = Page::out();
    assert_eq!(p.view(|v| v.foot()), home.view(|v| v.foot()));
}

#[test]
fn a_copy_that_cannot_change_itself_says_who_does() {
    for (kind, says) in [
        (
            Kind::Package,
            "0.2.0 is out. Update Foyer with your system's package manager.",
        ),
        (
            Kind::Other,
            "0.2.0 is out. Download it from github.com/OmenDjinn/foyer/releases.",
        ),
    ] {
        let mut p = Page::out();
        p.kind = kind;
        // whatever a home copy left there
        p.state.previous = Some(set("0.0.9"));
        p.half = true;
        assert_eq!(p.ids(), [LOOK, NEWS]);
        assert_eq!(p.main().help, says);
        assert!(!p.view(|v| v.foot()).is_empty());
        p.busy = Busy::Looking;
        assert_eq!(p.main().label, "Checking for updates...");
    }
}

#[test]
fn the_notes_are_those_of_the_version_that_can_be_had() {
    let mut p = Page::out();
    let about = About {
        version: v("0.1.0"),
        time: TODAY - 3 * 86_400,
        notes: "Old news".into(),
        db: 5,
    };
    p.state.about = Some(about);
    p.view(|w| assert_eq!(w.news().unwrap().0, &v("0.2.0")));
    p.state.found = None;
    p.view(|w| assert_eq!(w.news().unwrap(), (&v("0.1.0"), "Old news")));
    // notes of a version that is not the one that runs
    p.here = v("0.1.1");
    p.view(|w| assert_eq!(w.news(), None));
    assert_eq!(p.ids(), [LOOK]);
}

#[test]
fn the_facts_name_the_versions_and_the_last_look() {
    let p = Page::new(State::default());
    let facts = p.view(|v| v.facts());
    assert_eq!(
        facts,
        [
            ("This version", "0.1.0".to_string()),
            ("Last check", "not yet".to_string())
        ]
    );
    let mut p = Page::out();
    p.state.about = Some(About {
        version: v("0.1.0"),
        time: TODAY - 86_400,
        notes: String::new(),
        db: 5,
    });
    let facts = p.view(|v| v.facts());
    assert_eq!(facts[0].1, "0.1.0, 19 Nov");
    assert_eq!(facts[1], ("Newest", "0.2.0, 19 Nov".to_string()));
    assert!(facts[2].1.starts_with("Today "), "{facts:?}");
}

#[test]
fn the_question_says_what_it_takes_before_the_notes() {
    let mut i = sample();
    let (title, body) = question(&i, 97 << 20, &v("0.1.0"));
    assert_eq!(title, "Update Foyer?");
    let (first, notes) = body.split_once("\n\n").unwrap();
    assert_eq!(
        first,
        "Version 0.2.0 is out. You have 0.1.0. The download is 97 MB, and it goes in when Foyer restarts."
    );
    assert_eq!(notes, format!("What is new:\n{}", i.notes));
    i.notes.clear();
    assert!(!question(&i, 1, &v("0.1.0")).1.contains('\n'));
}

#[test]
fn what_is_told_once_is_a_notice_unless_it_has_to_be_read() {
    let say = |s: Say| said(&s, "~/kept");
    let version = || "0.2.0".to_string();
    assert_eq!(
        say(Say::Updated {
            version: version(),
            changed: 0
        }),
        Said::Notice("Foyer is now 0.2.0.".into())
    );
    assert_eq!(
        say(Say::Back {
            version: "0.1.0".into()
        }),
        Said::Notice("Foyer is back on 0.1.0.".into())
    );
    for (s, part) in [
        (
            Say::Updated {
                version: version(),
                changed: 2,
            },
            "changed by hand: 2. The changed ones are kept in ~/kept.",
        ),
        (
            Say::Undone {
                version: version(),
                back: "0.1.0".into(),
            },
            "Foyer 0.2.0 did not start properly, so Foyer went back to 0.1.0.",
        ),
        (Say::NotIn { version: version() }, "Nothing was changed."),
        (Say::Stuck, "tries again when it starts."),
    ] {
        match say(s) {
            Said::Dialog { title, body } => {
                assert!(!title.is_empty() && body.contains(part), "{body}");
            }
            Said::Notice(t) => panic!("{t}"),
        }
    }
}

/// After a way back nothing but a look finds the version that repairs the one that was left. The rows stay where they are.
#[test]
fn below_the_way_back_to_the_newest_version_one_can_look_for_a_newer_one() {
    let mut p = Page::out();
    p.state.previous = Some(set("0.2.0"));
    let look = |p: &Page| p.view(|v| v.rows()).remove(1);
    assert_eq!(look(&p).label, "Check for updates");
    assert_eq!(look(&p).help, "0.2.0 is the newest version so far.");
    p.busy = Busy::Looking;
    assert_eq!(p.ids(), [BACK, HOW, NEWS]);
    assert_eq!(look(&p).label, "Checking for updates...");
    p.busy = Busy::No;
    p = p.wrong(false, Trouble::Offline, 0);
    assert_eq!(p.ids(), [BACK, LOOK, NEWS]);
    assert!(look(&p).help.contains("Check the connection"));
    // it waits to go in: the restart is what there is to do
    p.state.next = Some(Next::update(set("0.2.0")));
    assert_eq!(p.main().id, RESTART);
}

/// The page has one line for it: a folder is told by the end of its path.
#[test]
fn where_the_versions_come_from_fits_on_one_line() {
    let of = |t: &str| comes_from(&Source::parse(t).unwrap());
    assert_eq!(of("https://example.org/a/latest.json"), "example.org");
    assert_eq!(of("/srv/made/here/foyer"), "…/here/foyer");
    assert_eq!(of("/srv/made/foyer/"), "…/made/foyer");
    assert_eq!(of("/srv/foyer"), "/srv/foyer");
    assert_eq!(of("/srv"), "/srv");
    assert_eq!(of("/"), "/");
}
