//! The rules of the items that are earned: each side of every limit, the words, and the file.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// 1 June: no window is open
const JUNE: (u32, u32) = (6, 1);
const H: i64 = 3600;

fn facts(total: i64, longest: i64, favourites: usize) -> Facts {
    Facts {
        played: Some(Played {
            total,
            longest,
            favourites,
        }),
        today: JUNE,
    }
}

/// a day, with a library that is not known
fn on(month: u32, day: u32) -> Facts {
    Facts {
        played: None,
        today: (month, day),
    }
}

fn all(_: &str, _: &str) -> bool {
    true
}

fn none() -> BTreeSet<String> {
    BTreeSet::new()
}

fn set(l: &[&str]) -> BTreeSet<String> {
    l.iter().map(|s| s.to_string()).collect()
}

/// what is earned by these facts alone
fn by(f: Facts) -> Vec<String> {
    newly(&RULES, &f, &none(), all)
}

fn words(f: Facts, key: &str) -> String {
    locks(&RULES, &f, &none(), all)
        .into_iter()
        .find(|l| format!("{}={}", l.row, l.choice) == key)
        .map(|l| l.words)
        .unwrap_or_else(|| panic!("{key} is not locked"))
}

#[test]
fn each_side_of_every_limit() {
    assert!(by(facts(0, 0, 0)).is_empty());
    // 2 hours in one game
    assert!(by(facts(2 * H - 1, 2 * H - 1, 0)).is_empty());
    assert_eq!(by(facts(2 * H, 2 * H, 0)), ["top=fan"]);
    // 100 hours in one game
    assert_eq!(by(facts(100 * H, 100 * H - 1, 0)), ["top=fan"]);
    assert_eq!(
        by(facts(100 * H, 100 * H, 0)),
        ["scarf-color=gold", "top=fan"]
    );
    // 500 hours in total: many short games will do
    assert!(by(facts(500 * H - 1, H, 0)).is_empty());
    assert_eq!(by(facts(500 * H, H, 0)), ["hat=crown"]);
    // 10 favourites
    assert!(by(facts(0, 0, 9)).is_empty());
    assert_eq!(by(facts(0, 0, 10)), ["prop-color=gold"]);
    // everything at once, in the table's order
    assert_eq!(
        by(facts(9000 * H, 9000 * H, 99)),
        [
            "hat=crown",
            "scarf-color=gold",
            "prop-color=gold",
            "top=fan"
        ]
    );
}

#[test]
fn the_party_hat_window_goes_over_new_year() {
    for (m, d) in [(12, 20), (12, 24), (12, 31), (1, 1), (1, 5)] {
        assert_eq!(by(on(m, d)), ["hat=party"], "{d}.{m}.");
    }
    for (m, d) in [(12, 19), (1, 6), (2, 1), (11, 20), (6, 20), (10, 3)] {
        assert!(by(on(m, d)).is_empty(), "{d}.{m}.");
    }
    // a window inside one year
    let summer = Need::Between((6, 10), (8, 2));
    for (m, d, is) in [
        (6, 9, false),
        (6, 10, true),
        (7, 31, true),
        (8, 2, true),
        (8, 3, false),
        (1, 1, false),
    ] {
        assert_eq!(summer.holds(&on(m, d)), is, "{d}.{m}.");
    }
}

#[test]
fn a_library_that_is_not_known_earns_nothing() {
    let l = locks(&RULES, &on(6, 1), &none(), all);
    assert_eq!(l.len(), RULES.len());
    assert!(by(on(6, 1)).is_empty());
    // and nothing is said about how far one is
    for x in &l {
        assert!(!x.words.contains("far"), "{}", x.words);
    }
}

#[test]
fn the_words() {
    let f = facts(312 * H + 1800, 62 * H + 3599, 4);
    for (key, want) in [
        (
            "hat=crown",
            "Play for 500 hours in total. So far: 312 hours.",
        ),
        (
            "scarf-color=gold",
            "Play one game for 100 hours. Longest so far: 62 hours.",
        ),
        ("prop-color=gold", "Mark 10 games as favourites. So far: 4."),
        ("hat=party", "Open Foyer between 20 December and 5 January."),
    ] {
        assert_eq!(words(f, key), want);
    }
    let fan = |s| words(facts(s, s, 0), "top=fan");
    for (s, far) in [
        (45 * 60 + 59, "45 minutes"),
        (60, "1 minute"),
        (H, "1 hour"),
        (2 * H - 1, "1 hour"),
        (59, "0 hours"),
        (0, "0 hours"),
        // a damaged library may say nonsense
        (-5, "0 hours"),
        (i64::MIN, "0 hours"),
    ] {
        assert_eq!(
            fan(s),
            format!("Play any game for 2 hours. Longest so far: {far}.")
        );
    }
    // never the full number while it is locked
    assert_eq!(
        words(facts(500 * H - 1, 0, 0), "hat=crown"),
        "Play for 500 hours in total. So far: 499 hours."
    );
    // the library is not known: only how to get it
    assert_eq!(
        words(on(6, 1), "scarf-color=gold"),
        "Play one game for 100 hours."
    );
}

#[test]
fn a_rule_counts_only_where_the_pack_has_the_item() {
    let f = facts(9_000_000, 9_000_000, 99);
    let hats = |r: &str, _: &str| r == "hat";
    assert_eq!(newly(&RULES, &f, &none(), hats), ["hat=crown"]);
    assert_eq!(
        locks(&RULES, &f, &none(), hats),
        [Lock {
            row: "hat".into(),
            choice: "party".into(),
            words: "Open Foyer between 20 December and 5 January.".into()
        }]
    );
    assert!(newly(&RULES, &f, &none(), |_, _| false).is_empty());
    assert!(locks(&RULES, &f, &none(), |_, _| false).is_empty());
}

#[test]
fn what_was_earned_stays_earned() {
    // the games are gone, the day has passed
    let f = facts(0, 0, 0);
    let had = set(&["hat=party", "hat=crown", "prop-color=gold"]);
    let l: Vec<String> = locks(&RULES, &f, &had, all)
        .into_iter()
        .map(|l| format!("{}={}", l.row, l.choice))
        .collect();
    assert_eq!(l, ["scarf-color=gold", "top=fan"]);
    // and it is not earned a second time
    assert!(newly(&RULES, &facts(9_000_000, 0, 99), &had, all).is_empty());
    // earned by the facts but not written yet (the disk is full): not locked
    assert_eq!(locks(&RULES, &facts(0, 9_000_000, 0), &had, all), []);
}

#[test]
fn what_was_earned_has_words() {
    let of = |n: Need| n.met();
    assert_eq!(of(Need::Total(500)), "500 hours played in total");
    assert_eq!(of(Need::Longest(1)), "1 hour played in one game");
    assert_eq!(of(Need::Favourites(10)), "10 favourites");
    assert_eq!(
        of(Need::Between((12, 20), (1, 5))),
        "Here between 20 December and 5 January"
    );
    assert_eq!(item("Hat", "Crown"), "Crown");
    assert_eq!(item("Scarf colour", "Gold"), "Gold scarf");
}

#[test]
fn a_file_can_begin_with_nothing_in_it() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("avatars");
    assert!(begin(&d, &[]).unwrap());
    assert!(d.join(FILE).exists());
    assert_eq!(load(&d).unwrap(), none());
    assert!(!begin(&d, &[]).unwrap(), "once");
    assert!(begin(&d, &["top=fan".into()]).unwrap());
    assert_eq!(load(&d).unwrap(), set(&["top=fan"]));
}

#[test]
fn the_file_is_written_only_for_something_new() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("avatars");
    assert_eq!(load(&d).unwrap(), none(), "no folder");
    assert!(!keep(&d, &[]).unwrap());
    assert!(!d.exists(), "nothing earned, nothing made");

    assert!(keep(&d, &["hat=party".into()]).unwrap());
    assert_eq!(load(&d).unwrap(), set(&["hat=party"]));
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000);
    let f = std::fs::File::options()
        .write(true)
        .open(d.join(FILE))
        .unwrap();
    f.set_modified(old).unwrap();
    assert!(!keep(&d, &["hat=party".into()]).unwrap());
    let at = std::fs::metadata(d.join(FILE)).unwrap().modified().unwrap();
    assert_eq!(at, old, "not written again");

    // the next one is added to what is there
    assert!(keep(&d, &["top=fan".into(), "hat=party".into()]).unwrap());
    assert_eq!(load(&d).unwrap(), set(&["hat=party", "top=fan"]));
    let l: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(l, [FILE], "nothing is left lying there");
    // and it is TOML for whoever opens it
    let v: toml::Table = toml::from_str(&std::fs::read_to_string(d.join(FILE)).unwrap()).unwrap();
    assert_eq!(v["earned"].as_array().unwrap().len(), 2);
}

#[test]
fn a_damaged_file_gives_what_is_left_of_it() {
    for (t, want) in [
        ("", vec![]),
        ("\0\0\0\0", vec![]),
        ("earned = [", vec![]),
        ("earned = 5", vec![]),
        // cut in the middle of a name
        (
            "earned = [\n  \"hat=crown\",\n  \"hat=pa",
            vec!["hat=crown", "hat=pa"],
        ),
        ("]]]\"top=fan\" #\"", vec!["top=fan"]),
        ("= == a= =b a=b=c", vec![]),
        // a name of a newer Foyer is kept
        ("earned = [\"hat=halo-2\"]", vec!["hat=halo-2"]),
    ] {
        assert_eq!(parse(t), set(&want), "{t:?}");
    }
    let t = tempfile::tempdir().unwrap();
    // not text at all, with a name in it
    std::fs::write(t.path().join(FILE), b"\xff\xfe\"hat=crown\"\xc3\x28").unwrap();
    assert_eq!(load(t.path()).unwrap(), set(&["hat=crown"]));
    // it is mended by the next one that is earned
    assert!(keep(t.path(), &["top=fan".into()]).unwrap());
    assert_eq!(load(t.path()).unwrap(), set(&["hat=crown", "top=fan"]));
    // a file without end is not read to its end
    let mut long = b"\"hat=party\"\n".to_vec();
    long.resize(10 << 20, b'x');
    std::fs::write(t.path().join(FILE), long).unwrap();
    assert_eq!(load(t.path()).unwrap(), set(&["hat=party"]));
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir(t.path().join(FILE)).unwrap();
    assert!(load(t.path()).is_err());
    assert!(keep(t.path(), &["top=fan".into()]).is_err());
    assert!(t.path().join(FILE).is_dir());
}

#[test]
fn two_at_the_same_time_do_not_lose_each_other() {
    let t = tempfile::tempdir().unwrap();
    std::thread::scope(|s| {
        for i in 0..8 {
            let d = t.path();
            s.spawn(move || keep(d, &[format!("hat=h{i}")]).unwrap());
        }
    });
    assert_eq!(load(t.path()).unwrap().len(), 8);
}
