use super::*;
use lco_media::facts::disk::Place;

const H: i64 = 3600;
const D: i64 = 24 * H;
/// noon of a day in this place's clock, so that hours before and after stay in one day
fn noon() -> i64 {
    let t = 1_796_200_000;
    let l = local(t);
    t - (l.3 as i64 * H + l.4 as i64 * 60) + 12 * H
}

fn entry(key: &str, name: &str, last: i64) -> Entry {
    Entry {
        game: Game {
            hidden: false,
            key: key.into(),
            slug: name.to_lowercase(),
            name: name.into(),
            place: Place::default(),
        },
        last,
        seconds: 60,
    }
}
fn copy(id: &str, at: i64, bytes: u64) -> Copy {
    Copy {
        id: id.into(),
        at,
        os: "linux".into(),
        files: 2,
        bytes,
        disk: bytes,
        ..Default::default()
    }
}
fn kept(title: &str, copies: Vec<Copy>) -> Kept {
    Kept {
        title: title.into(),
        dir: format!("/b/{title}").into(),
        copies,
    }
}
fn seen(e: &Entry, at: i64, change: &str) -> Seen {
    Seen {
        at,
        last: e.last,
        seconds: e.seconds,
        change: change.into(),
        files: 3,
        bytes: 5 << 20,
        other: 2,
        saved: at - H,
        folder: "/p/pfx/drive_c/users/me/Saved Games/X".into(),
    }
}

/// Alpha is backed up, Beta was played since, Gamma never was backed up, Delta has no saves, Eps is unknown, Zeta left out;
/// Old is not in the library any more.
fn known() -> Known {
    let now = noon();
    let games = vec![
        entry("1", "Alpha", now - 3 * D),
        entry("2", "Beta", now - H),
        entry("3", "Gamma", now - 2 * D),
        entry("4", "Delta", 0),
        entry("5", "Eps", now - 9 * D),
        entry("6", "Zeta", now - 9 * D),
    ];
    let titles = [
        ("1", "Alpha (2020)"),
        ("2", "Beta"),
        ("3", "Gamma"),
        ("4", "Delta"),
        ("5", ""),
        ("6", "Zeta"),
    ];
    Known {
        games,
        memory: Memory {
            titles: titles.map(|(a, b)| (a.into(), b.into())).into(),
            ..Default::default()
        },
        shelf: vec![
            kept(
                "Alpha (2020)",
                vec![
                    copy("a2", now - 2 * D, 600 << 20),
                    copy("a1", now - 9 * D, 400 << 20),
                ],
            ),
            kept("Beta", vec![copy("b1", now - 5 * H, 24 << 20)]),
            kept("Old", vec![copy("o1", now - 40 * D, 1 << 20)]),
        ],
        out: ["Zeta".to_string()].into(),
        set: Settings {
            on: true,
            full: 2,
            ..Default::default()
        },
        now,
        ..Default::default()
    }
}
fn stands(k: &Known) -> Vec<Stand> {
    k.games.iter().map(|e| k.stand(e)).collect()
}

#[test]
fn how_a_game_stands_is_first_guessed_and_then_known() {
    use Stand::*;
    let mut k = known();
    assert_eq!(stands(&k), [Safe, Changed, Never, Nothing, Unknown, Out]);
    // looked at: Beta was only started, Gamma has nothing to back up, and Delta has saves although it was never played here
    for (key, change) in [("2", "same"), ("3", ""), ("4", "new")] {
        let s = seen(k.entry(key).unwrap(), k.now, change);
        k.memory.seen.insert(key.into(), s);
    }
    assert_eq!(stands(&k), [Safe, Safe, Nothing, Never, Unknown, Out]);
    // it is played again, a backup is made elsewhere, the folder is emptied, a day goes by: the look does not count any more
    let looked = k.clone();
    k.games[1].last += 60;
    assert_eq!(k.stand(&k.games[1]), Changed);
    let mut k = looked.clone();
    k.shelf[1].copies[0].at = k.now + 60;
    assert!(k.seen(&k.games[1]).is_none());
    let mut k = looked.clone();
    k.shelf.remove(1);
    assert_eq!(k.stand(&k.games[1]), Never);
    let mut k = looked.clone();
    k.now += D;
    assert!(k.seen(&k.games[1]).is_none());
    // a title that was not asked yet says nothing of the game
    k.memory.titles.remove("1");
    assert_eq!(k.stand(&k.games[0]), Open);
}

/// Switched off, or before Ludusavi was asked: a backup that goes by the name of a game is that game's all the same.
#[test]
fn a_backup_is_known_by_the_game_s_name_before_the_titles_are() {
    let mut k = known();
    k.memory = Memory::default();
    let e = k.games.iter().find(|e| e.game.name == "Gamma").unwrap();
    let (key, last) = (e.game.key.clone(), e.last);
    assert_eq!(k.title(&key), None);
    k.shelf.push(kept("Gamma", vec![copy("g", last + H, 9)]));
    assert_eq!(k.title(&key), Some("Gamma"));
    assert_eq!(k.stand(k.entry(&key).unwrap()), Stand::Safe);
    // what Ludusavi says goes first, also that it does not know the game
    k.memory.titles.insert(key.clone(), String::new());
    assert_eq!(k.title(&key), Some(""));
    assert_eq!(k.stand(k.entry(&key).unwrap()), Stand::Unknown);
}

#[test]
fn who_is_looked_at_and_who_is_backed_up() {
    let mut k = known();
    let names = |l: Vec<&Entry>| -> Vec<String> {
        l.iter().map(|e| e.game.name.clone()).collect::<Vec<_>>()
    };
    // the ones that likely need it first; never the unknown and those left out
    assert_eq!(names(k.to_look()), ["Gamma", "Beta", "Alpha", "Delta"]);
    assert_eq!(names(k.to_back_up()), ["Gamma", "Beta", "Alpha", "Delta"]);
    let s = seen(&k.games[2], k.now, "");
    k.memory.seen.insert("3".into(), s);
    assert_eq!(names(k.to_look()), ["Beta", "Alpha", "Delta"]);
    // two games of the library that are one for Ludusavi are backed up once
    k.games.push(entry("9", "Beta, the second part", 0));
    k.memory.titles.insert("9".into(), "Beta".into());
    assert_eq!(names(k.to_back_up()), ["Beta", "Alpha", "Gamma", "Delta"]);
}

#[test]
fn the_overview_says_how_things_stand() {
    let mut k = known();
    k.free = Some(412 << 30);
    k.same_drive = (2, 3);
    let o = overview(&k);
    assert_eq!((o.ring, o.ring_text.as_str()), (1.0 / 3.0, "1/3"));
    assert_eq!(
        (o.verdict.as_str(), o.tone),
        ("2 games need a backup", "warn")
    );
    assert_eq!(
        o.lines,
        ["Gamma was never backed up.", "Beta has newer saves."]
    );
    let f: Vec<(&str, &str, &str)> = o
        .facts
        .iter()
        .map(|f| (f.label.as_str(), f.value.as_str(), f.note.as_str()))
        .collect();
    assert_eq!(
        f,
        [
            ("Games", "3", "with a backup"),
            ("Backups", "4", "up to 2 each"),
            ("Size", "1 GB", "412 GB free"),
            ("Last backup", "5 h ago", "Beta"),
        ]
    );
    // thirty days, today last; what is older than that is not in it
    assert_eq!(o.days.len(), DAYS);
    let made: Vec<(usize, usize)> = o
        .days
        .iter()
        .enumerate()
        .filter(|d| d.1.count > 0)
        .map(|d| (DAYS - 1 - d.0, d.1.count))
        .collect();
    assert_eq!(made, [(9, 1), (2, 1), (0, 1)]);
    assert_eq!(o.days[DAYS - 1].label, "Today");
    // one of them has its number over it: the measure of the others
    let tops: Vec<&Day> = o.days.iter().filter(|d| !d.top.is_empty()).collect();
    assert_eq!(tops.len(), 1);
    assert_eq!(
        (tops[0].share, tops[0].top.clone()),
        (1.0, tops[0].count.to_string())
    );
    assert_eq!(o.days.iter().filter(|d| !d.label.is_empty()).count(), 5);
    assert_eq!(o.days_side, "3 backups in 30 days");
    // by the name the game has here
    let p: Vec<(&str, &str)> = o
        .parts
        .iter()
        .map(|p| (p.label.as_str(), p.value.as_str()))
        .collect();
    assert_eq!(
        p,
        [("Alpha", "1000 MB"), ("Beta", "24 MB"), ("Old", "1 MB")]
    );
    assert!((o.parts.iter().map(|p| p.share).sum::<f32>() - 1.0).abs() < 1e-4);
    assert!(
        o.note.starts_with("For 2 games they are on the same drive"),
        "{}",
        o.note
    );

    // nothing left to do
    for key in ["2", "3"] {
        let s = seen(
            k.entry(key).unwrap(),
            k.now,
            if key == "2" { "same" } else { "" },
        );
        k.memory.seen.insert(key.into(), s);
    }
    k.same_drive = (0, 2);
    let o = overview(&k);
    assert_eq!(
        (o.verdict.as_str(), o.tone),
        ("Your saves are safe", "good")
    );
    assert_eq!((o.ring, o.ring_text.as_str()), (1.0, "2/2"));
    assert_eq!(o.lines.len(), 2);
    assert!(o.lines[1].contains("when you close it"));
    assert!(o.note.contains("another drive than"), "{}", o.note);
    // switched off, no folder, nothing at all
    k.set.on = false;
    assert_eq!(overview(&k).verdict, "Save backups are off");
    assert_eq!((line(&k), tile_line(&k)), ("Off".into(), "Off".into()));
    k.set.on = true;
    k.set.place = "own".into();
    assert_eq!(overview(&k).verdict, "No folder is chosen");
    let e = Known {
        set: Settings {
            on: true,
            ..Default::default()
        },
        now: noon(),
        ..Default::default()
    };
    let o = overview(&e);
    assert_eq!((o.verdict.as_str(), o.ring), ("No saves yet", -1.0));
    assert_eq!((o.parts.len(), o.note.as_str()), (0, ""));
    assert_eq!(o.facts[3].value, "None");
    assert_eq!(tile_line(&e), "No backups yet");
}

/// A new PC with the backups of the old one, or saves that are gone: the page says what the backups are good for.
#[test]
fn backups_without_saves_can_be_put_back() {
    let mut k = known();
    k.out.clear();
    for key in ["1", "2", "3", "4", "6"] {
        let s = seen(k.entry(key).unwrap(), k.now, "");
        k.memory.seen.insert(key.into(), s);
    }
    let o = overview(&k);
    assert_eq!((o.verdict.as_str(), o.tone), ("Backups of 3 games", ""));
    assert_eq!(
        o.lines,
        [
            "No saves of them were found here.",
            "Open a game to put its backup back."
        ]
    );
    assert_eq!(o.ring, -1.0);
    let rows = |k: &Known| -> Vec<(String, String, bool)> {
        let l = game_rows(k).into_iter();
        l.map(|x| (x.name, x.side, x.dim)).collect()
    };
    let of = |a: &str, b: &str, c: bool| (a.to_string(), b.to_string(), c);
    let l = rows(&k);
    assert_eq!(
        l[..3],
        [
            of("Backed up, no saves here", "2", false),
            of("Alpha", "2 days ago", false),
            of("Beta", "5 h ago", false),
        ]
    );
    assert_eq!(l[3], of("No saves found", "3", false));
    assert!(l[4].2, "a game with neither stands back");
    let d = detail(&k, "1", Path::new("/home/me")).unwrap();
    assert_eq!(
        (d.verdict.as_str(), d.few.len()),
        (
            "No saves of it were found here. A backup can put them back.",
            2
        )
    );

    // one of them has its saves: it is safe, and the other one is named
    let s = seen(k.entry("2").unwrap(), k.now, "same");
    k.memory.seen.insert("2".into(), s);
    let o = overview(&k);
    assert_eq!(o.verdict, "Your saves are safe");
    assert_eq!(o.lines[1], "Alpha has a backup, but no saves here.");

    // none of them is a game Ludusavi knows from the library: there is nothing to open
    for t in k.memory.titles.values_mut() {
        t.clear();
    }
    let o = overview(&k);
    assert_eq!(o.verdict, "Backups of 3 games");
    assert_eq!(
        o.lines,
        [
            "No saves of them were found here.",
            "Foyer backs up a game when you close it."
        ]
    );
    // before it was asked nothing is said of the saves
    k.memory = Memory::default();
    k.shelf.retain(|x| x.title != "Beta");
    let o = overview(&k);
    assert_eq!(o.verdict, "Backups of 2 games");
    assert_eq!(o.lines, ["Foyer backs up a game when you close it."]);
}

#[test]
fn the_smaller_ones_are_one_part_of_the_bar() {
    let mut k = known();
    let one = |i: u64| kept(&format!("G{i}"), vec![copy("x", 5, i << 20)]);
    k.shelf = (1..=5).map(one).collect();
    // five are named: "1 others" is no word
    assert_eq!(parts(&k).len(), 5);
    k.shelf = (1..=7).map(one).collect();
    let p = parts(&k);
    assert_eq!(p.len(), 5);
    assert_eq!(
        (p[0].label.as_str(), p[4].label.as_str()),
        ("G7", "3 others")
    );
    assert_eq!(p[4].value, "6 MB");
    assert_eq!(
        p.iter().map(|x| x.rest).collect::<Vec<_>>(),
        [false, false, false, false, true]
    );
}

fn told(l: &[Line]) -> Vec<String> {
    l.iter()
        .map(|x| format!("{} {} {}", x.kind, x.id, x.side).trim().to_string())
        .collect()
}

#[test]
fn the_rows_of_the_overview_begin_with_what_can_be_done() {
    let mut k = known();
    k.list = k.now - 7 * D;
    let l = overview_rows(&k, &Work::default());
    let from = captures::day_text(time(k.list), time(k.now));
    assert_eq!(
        told(&l),
        [
            "head".to_string(),
            "action all 4 games".into(),
            "action settings After each game".into(),
            format!("action list from {from}"),
            "head  2".into(),
            "game 3 never".into(),
            "game 2 newer saves".into(),
            "head".into(),
            "game last:2 5 h ago".into(),
            "game last:1 2 days ago".into(),
            format!("game last:gone:Old 40 days ago"),
        ]
    );
    assert_eq!(l[5].state, "never");
    // while they are backed up the first row ends it
    let w = Work {
        kind: "all",
        at: 1,
        of: 4,
        name: "Beta".into(),
    };
    assert_eq!(told(&overview_rows(&k, &w))[1], "action stop 2 of 4");
    assert_eq!(
        (w.text().as_str(), w.share()),
        ("Backing up Beta · 2 of 4", 0.25)
    );
    // switched off: the way to turn them on, and what there is stays in sight
    k.set.on = false;
    let l = told(&overview_rows(&k, &Work::default()));
    assert_eq!(l[1], "action on");
    assert!(!l.iter().any(|x| x.contains("never")) && l.iter().any(|x| x.contains("last:2")));
}

#[test]
fn the_games_are_listed_by_how_they_stand() {
    let k = known();
    let l = game_rows(&k);
    assert_eq!(
        told(&l),
        [
            "head  2",
            "game 3 never",
            "game 2 newer saves",
            "head  1",
            "game 1 2 days ago",
            "head  1",
            "game 4",
            "head  1",
            "game 5",
            "head  1",
            "game 6",
            "head  1",
            "game gone:Old 40 days ago",
        ]
    );
    let heads: Vec<&str> = l
        .iter()
        .filter(|x| x.kind == "head")
        .map(|x| x.name.as_str())
        .collect();
    assert_eq!(
        heads,
        [
            "Needs a backup",
            "Backed up",
            "No saves found",
            "Not known to Ludusavi",
            "Left out",
            "Not in the library any more",
        ]
    );
    assert_eq!(l[4].note, "2 backups · 1000 MB");
    // before every title is known a backup may be of a game that is there
    let mut k = k;
    k.memory.titles.remove("1");
    let l = told(&game_rows(&k));
    assert!(!l.iter().any(|x| x.contains("gone:")), "{l:?}");
    assert!(l.contains(&"game 1".to_string()));
}

#[test]
fn a_game_is_told_with_its_saves_and_backups() {
    let mut k = known();
    let home = Path::new("/home/me");
    let d = detail(&k, "1", home).expect("a game");
    assert_eq!(d.lines[0], "Ludusavi calls it Alpha (2020)");
    assert_eq!((d.tone, d.facts.len(), d.few.len()), ("good", 2, 2));
    assert_eq!(
        (d.facts[0].value.as_str(), d.facts[1].value.as_str()),
        ("2", "1000 MB")
    );
    assert!(d.few[0].newest && !d.few[1].newest);
    assert_eq!(d.text, "");
    // looked at: how much, when it was last saved, and where the saves are
    let s = seen(&k.games[1], k.now, "other");
    k.memory.seen.insert("2".into(), s);
    let d = detail(&k, "last:2", home).expect("a game");
    assert_eq!(
        d.verdict,
        "Saved since the last backup: 2 files are new or changed."
    );
    let f: Vec<&str> = d.facts.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(f, ["1", "24 MB", "5 MB", "1 h ago"]);
    assert_eq!(d.text, "Its saves are in Saved Games/X");
    let d = detail(&k, "3", home).expect("a game");
    assert_eq!((d.tone, d.facts[0].value.as_str()), ("warn", "0"));
    assert!(
        detail(&k, "5", home)
            .expect("a game")
            .verdict
            .contains("does not know")
    );
    let d = detail(&k, "gone:Old", home).expect("a game");
    assert_eq!((d.name.as_str(), d.few.len()), ("Old", 1));
    assert!(detail(&k, "77", home).is_none());
}

#[test]
fn a_folder_is_told_short() {
    let home = Path::new("/home/me");
    let t = |p: &str| folder_text(Path::new(p), home);
    assert_eq!(t("/g/pfx/drive_c/users/me/Saved Games/X"), "Saved Games/X");
    assert_eq!(t("/g/pfx/drive_c/Games/X/save"), "Games/X/save");
    assert_eq!(t("/home/me/.config/X"), "~/.config/X");
    assert_eq!(t("/opt/x"), "/opt/x");
}

#[test]
fn a_game_s_page_lists_its_backups_and_the_way_back() {
    let mut k = known();
    k.shelf[0].copies[0].diff = Some(Diff {
        new: 3,
        changed: 12,
        gone: 0,
    });
    k.shelf[0].copies[1].locked = true;
    k.shelf[0].copies[1].comment = "before the boss".into();
    k.safe = vec![kept("Alpha (2020)", vec![copy("s1", k.now - H, 5)])];
    let l = copies(&k, "1");
    let t: Vec<(&str, &str, &str)> = l
        .iter()
        .map(|c| (c.kind, c.id.as_str(), c.change.as_str()))
        .collect();
    assert_eq!(
        t,
        [
            ("head", "", ""),
            ("backup", "a2", "3 new, 12 changed"),
            ("backup", "a1", "The first one"),
            ("head", "", ""),
            ("safety", "s1", "The first one"),
        ]
    );
    assert!(l[2].locked && l[2].comment == "before the boss");
    let (x, c) = copy_of(&k, "1", "backup", "a2").expect("a backup");
    let f = copy_facts(&k, x, c, "backup");
    assert_eq!(
        (f[1].value.as_str(), f[1].note.as_str()),
        ("600 MB", "2 files")
    );
    // "Files · since the one before · 3 new, 12 changed"
    assert_eq!(
        [f[2].label.as_str(), f[2].note.as_str(), f[2].value.as_str()],
        ["Files", "since the one before", "3 new, 12 changed"]
    );
    // only two may be kept and one of the two there is kept for good: there is room for this one
    assert_eq!((f[3].value.as_str(), f[3].tone), ("For now", ""));
    let (x, c) = copy_of(&k, "1", "backup", "a1").expect("a backup");
    let f = copy_facts(&k, x, c, "backup");
    assert_eq!(f[3].value, "For good");
    assert_eq!(
        (f[2].value.as_str(), f[2].note.as_str()),
        ("All new", "the first backup")
    );
    k.shelf[0].copies[1].locked = false;
    let (x, c) = copy_of(&k, "1", "backup", "a1").expect("a backup");
    let f = copy_facts(&k, x, c, "backup");
    assert_eq!(
        (f[3].value.as_str(), f[3].tone),
        ("Until the next one", "warn")
    );
    assert!(copy_of(&k, "1", "safety", "s1").is_some());
    assert!(copy_of(&k, "1", "backup", "s1").is_none());
    let (head, text) = restore_text("Alpha", c, k.now);
    assert_eq!(head, "Restore the saves of Alpha?");
    assert!(
        text.starts_with("They go back to how they were on "),
        "{text}"
    );
}

#[test]
fn how_long_ago_it_was() {
    let n = noon();
    let t = |back: i64| ago(n - back, n);
    assert_eq!((t(0), t(59)), ("just now".into(), "just now".into()));
    assert_eq!((t(60), t(3599)), ("1 min ago".into(), "59 min ago".into()));
    assert_eq!((t(2 * H), t(11 * H)), ("2 h ago".into(), "11 h ago".into()));
    // eleven in the evening, seen at two in the morning
    assert_eq!(ago(n + 11 * H, n + 14 * H), "3 h ago");
    assert_eq!(
        (t(20 * H), t(2 * D)),
        ("yesterday".into(), "2 days ago".into())
    );
    assert_eq!(t(90 * D), captures::day_text(time(n - 90 * D), time(n)));
    assert_eq!(names(&["A", "B", "C", "D"]), "A and 3 others");
    assert_eq!(count(3, "copy"), "3 copies");
}

#[test]
fn what_was_seen_is_there_the_next_time() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("m.json");
    let k = known();
    let mut m = k.memory.clone();
    m.folder = "/b".into();
    m.seen.insert("1".into(), seen(&k.games[0], 5, "same"));
    m.keep(&f).expect("kept");
    assert_eq!(Memory::read(&f), m);
    // a file of another time, or none
    std::fs::write(&f, "{\"seen\":{\"1\":{\"at\":3}},\"more\":1}").unwrap();
    assert_eq!(Memory::read(&f).seen["1"].at, 3);
    std::fs::write(&f, "nonsense").unwrap();
    assert_eq!(Memory::read(&f), Memory::default());
}
