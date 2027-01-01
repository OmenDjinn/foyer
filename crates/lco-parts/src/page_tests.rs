//! What the page of a part says and offers, case by case.

use crate::check::{Report, Word};
use crate::fits::Unfit;
use crate::list::{Build, Release};
use crate::outside::Origin;
use crate::page::{Busy, Do, For, View, facts, foot, rows, size, summary};
use crate::parts::{DOWNLOADS, PRESENTMON, RECORDER};
use crate::store::Offer;
use crate::testing::k;

fn release(v: &str) -> Release {
    let sum = "0".repeat(64);
    let b = serde_json::json!({ "arch": "x86_64", "card": sum, "url": "x.zip", "size": 1_550_000, "unpacked": 2, "sha256": sum });
    let b: Build = serde_json::from_value(b).unwrap();
    let r = serde_json::json!({
        "version": v, "based_on": "thing 1", "time": 1_798_000_000_u64, "notes": format!("- What {v} brings."), "needs": { "foyer": "0.2.5" }
    });
    Release {
        builds: vec![b],
        ..serde_json::from_value(r).unwrap()
    }
}

/// One that is there, fetched on its own, with nothing newer.
fn view(word: Word) -> View {
    let there = word != Word::Missing;
    View {
        report: Report {
            word,
            version: there.then(|| "1.0-1".into()),
            based_on: if there {
                "thing 1".into()
            } else {
                String::new()
            },
            path: None,
            origin: None,
        },
        offer: Offer::default(),
        before: None,
        now: there.then(|| release("1.0-1")),
        own: false,
        ours: false,
        goes: there,
        aside: None,
        failed: None,
        service: false,
        packed: false,
    }
}

fn offers(mut v: View, version: &str) -> View {
    v.offer.fits = Some(release(version));
    v
}

/// What each row does and is called.
fn said(id: &str, v: &View, busy: Busy) -> Vec<(String, String)> {
    (rows(k(id), v, busy).into_iter())
        .map(|r| (r.act.word().to_string(), r.label))
        .collect()
}

fn words(l: &[(String, String)]) -> Vec<&str> {
    l.iter().map(|r| r.0.as_str()).collect()
}

#[test]
fn an_extension_can_be_installed_and_removed_and_a_core_part_only_updated() {
    let none = offers(view(Word::Missing), "1.0-2");
    let l = said(PRESENTMON, &none, Busy::No);
    assert_eq!(l[0], ("get".into(), "Install 1.0-2".into()));
    assert_eq!(words(&l), ["get", "news"]);
    assert_eq!(summary(Some(&none), Busy::No), "Not installed");

    let there = view(Word::Ready);
    assert_eq!(
        words(&said(PRESENTMON, &there, Busy::No)),
        ["now", "news", "check", "remove"]
    );
    assert_eq!(
        words(&said(RECORDER, &there, Busy::No)),
        ["now", "news", "check"]
    );
    assert!(foot(k(RECORDER), &there, None).contains("cannot be removed"));
    assert!(!foot(k(PRESENTMON), &there, None).contains("cannot be removed"));

    let newer = offers(
        View {
            before: Some("0.9-1".into()),
            ..view(Word::Older("1.0-2".into()))
        },
        "1.0-2",
    );
    let l = said(RECORDER, &newer, Busy::No);
    assert_eq!(l[0].1, "Update to 1.0-2");
    assert_eq!(words(&l), ["get", "news", "back", "check"]);
    assert_eq!(summary(Some(&newer), Busy::No), "1.0-2 is available");
    // the notes are those of the version one would get
    let r = &rows(k(RECORDER), &newer, Busy::No)[1];
    assert_eq!(
        (r.act.clone(), r.help.as_str()),
        (Do::News, "In version 1.0-2.")
    );
}

#[test]
fn what_the_system_package_or_foyer_brought_cannot_be_removed_here() {
    let mut v = view(Word::Ready);
    v.report.origin = Some(Origin::System);
    v.goes = false;
    assert!(!words(&said(PRESENTMON, &v, Busy::No)).contains(&"remove"));
    assert!(facts(&v).contains(&("From", "System package".into(), false)));
}

#[test]
fn an_own_build_is_never_called_old() {
    let v = offers(
        View {
            now: None,
            ..view(Word::Own)
        },
        "9.0-1",
    );
    assert!(v.newer().is_none());
    assert_eq!(summary(Some(&v), Busy::No), "Your own build");
    let l = said(PRESENTMON, &v, Busy::No);
    assert_eq!(
        l[0],
        ("get".into(), "Use Foyer's own instead, 9.0-1".into())
    );
    // ours lies here already: nothing is fetched for it
    let v = View { ours: true, ..v };
    assert_eq!(said(PRESENTMON, &v, Busy::No)[0].0, "ours");
    // and the way back
    let v = View {
        own: true,
        ..view(Word::Ready)
    };
    assert!(words(&said(PRESENTMON, &v, Busy::No)).contains(&"own"));
}

#[test]
fn the_one_of_the_system_is_exchanged_for_ours_with_one_press() {
    let v = View {
        now: None,
        ..view(Word::Spare)
    };
    assert_eq!(summary(Some(&v), Busy::No), "The one of your system");
    let v = offers(v, "9.0-1");
    assert_eq!(v.newer().unwrap().version, "9.0-1");
    assert_eq!(summary(Some(&v), Busy::No), "9.0-1 is available");
    let l = said(DOWNLOADS, &v, Busy::No);
    assert_eq!(l[0], ("get".into(), "Install Foyer's own, 9.0-1".into()));
    assert!(facts(&v).iter().all(|f| !f.2), "{:?}", facts(&v));
}

#[test]
fn a_damaged_one_is_repaired_with_the_same_version_or_a_newer_one() {
    let v = view(Word::Damaged("bin/x was changed".into()));
    assert_eq!(
        said(RECORDER, &v, Busy::No)[0],
        ("get".into(), "Repair it".into())
    );
    assert!(facts(&v).contains(&("Status", "Damaged".into(), true)));
    assert!(
        foot(k(RECORDER), &v, None)
            .starts_with("A file is not what it should be: bin/x was changed.")
    );
    let v = offers(v, "1.0-2");
    assert_eq!(said(RECORDER, &v, Busy::No)[0].1, "Update to 1.0-2");
    // the same file again would not start either
    let v = view(Word::Broken("libx.so is missing".into()));
    assert_ne!(said(RECORDER, &v, Busy::No)[0].0, "get");
}

#[test]
fn a_version_that_does_not_fit_is_named_with_its_reason_and_not_offered() {
    let mut v = view(Word::Ready);
    v.offer.not = Some((release("2.0-1"), Unfit::Foyer("0.9.0".into())));
    let l = rows(k(RECORDER), &v, Busy::No);
    assert_eq!(
        (l[0].act.clone(), l[0].label.as_str()),
        (Do::Nothing, "Up to date")
    );
    assert!(
        l[0].help.contains("2.0-1") && l[0].help.contains("0.9.0"),
        "{}",
        l[0].help
    );
    assert!(l.iter().all(|r| !matches!(r.act, Do::Get(_))));
}

#[test]
fn while_something_goes_on_it_can_only_be_stopped() {
    let v = offers(
        View {
            before: Some("0.9-1".into()),
            ..view(Word::Older("1.0-2".into()))
        },
        "1.0-2",
    );
    let l = rows(k(RECORDER), &v, Busy::Fetching(775_000, 1_550_000));
    assert_eq!((l[0].act.clone(), l[0].text.as_str()), (Do::Stop, "50 %"));
    assert_eq!(l.len(), 2);
    assert_eq!(
        summary(Some(&v), Busy::Waiting(For::Game)),
        "After the game"
    );
    assert_eq!(said(RECORDER, &v, Busy::Waiting(For::Game))[0].0, "stop");
    // the files are being exchanged: that is not cut off
    assert_eq!(words(&said(RECORDER, &v, Busy::Checking)), ["now", "news"]);
}

#[test]
fn why_a_version_was_thrown_out_stays_to_be_read() {
    let v = View {
        failed: Some(("1.0-2".into(), "no clip came.".into())),
        ..view(Word::Ready)
    };
    let t = foot(k(RECORDER), &v, Some("There is no network."));
    assert!(
        t.starts_with("There is no network.\n\nVersion 1.0-2 did not work here: no clip came.\n\n"),
        "{t}"
    );
}

#[test]
fn sizes_are_short() {
    assert_eq!(
        [size(1), size(1_550_000), size(9_999_999), size(48_000_001)],
        ["0.1 MB", "1.6 MB", "10 MB", "49 MB"]
    );
}

#[test]
fn a_version_one_went_back_from_is_no_news_and_can_be_taken_again() {
    let mut v = view(Word::Ready);
    v.offer.left = Some(release("1.0-2"));
    let l = said(RECORDER, &v, Busy::No);
    assert_eq!(words(&l), ["now", "news", "get", "check"]);
    assert_eq!(
        (l[0].1.as_str(), l[2].1.as_str()),
        ("Up to date", "Use 1.0-2 again")
    );
    assert_eq!(summary(Some(&v), Busy::No), "1.0-1");
    // a newer one comes first, and then the one before is of no interest
    assert_eq!(
        words(&said(RECORDER, &offers(v, "1.0-3"), Busy::No)),
        ["get", "news", "check"]
    );
}
