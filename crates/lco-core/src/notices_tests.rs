//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn told(kind: &str, text: &str, at: i64) -> Told {
    Told {
        kind: kind.into(),
        head: "Head".into(),
        text: text.into(),
        at,
        ..Told::default()
    }
}

fn texts(b: &Book) -> Vec<&str> {
    b.list.iter().map(|t| t.text.as_str()).collect()
}

#[test]
fn the_newest_is_the_first_and_only_so_many_are_kept() {
    let mut b = Book::default();
    for i in 0..MOST + 5 {
        b.tell(told(DOWNLOAD, &format!("file {i}"), i as i64));
    }
    assert_eq!(b.list.len(), MOST);
    assert_eq!(b.list[0].text, format!("file {}", MOST + 4));
    assert_eq!(b.list[MOST - 1].text, "file 5");
    assert_eq!(b.unseen, MOST, "never more than there are");
    let mut ids: Vec<&str> = b.list.iter().map(|t| t.id.as_str()).collect();
    ids.dedup();
    assert_eq!(ids.len(), MOST, "each has an id of its own");
}

#[test]
fn the_same_once_more_only_came_later() {
    let mut b = Book::default();
    b.tell(told(PAD, "Pad connected", 10));
    b.answer(&Ask::Seen);
    let id = b.list[0].id.clone();
    b.tell(told(PAD, "Pad connected", 25));
    assert_eq!(texts(&b), ["Pad connected"]);
    assert_eq!(
        (b.list[0].at, b.unseen, &b.list[0].id),
        (25, 1, &id),
        "seen before, new again"
    );
    b.tell(told(PAD, "Pad connected", 26));
    assert_eq!(b.unseen, 1, "it counts once");
    // with another one between them it is told again
    b.tell(told(PAD, "Pad disconnected", 30));
    b.tell(told(PAD, "Pad connected", 31));
    assert_eq!(
        texts(&b),
        ["Pad connected", "Pad disconnected", "Pad connected"]
    );
    assert_eq!(b.unseen, 3);
}

#[test]
fn what_the_user_does_with_the_list() {
    let mut b = Book::default();
    b.tell(told(DOWNLOAD, "a", 1));
    b.tell(told(DOWNLOAD, "b", 2));
    b.answer(&Ask::Seen);
    assert_eq!((b.unseen, b.list.len()), (0, 2));
    b.answer(&Ask::Quiet(true));
    b.tell(told(DOWNLOAD, "c", 3));
    assert!(b.quiet);
    assert_eq!((b.unseen, b.list.len()), (1, 3), "it is kept all the same");
    b.answer(&Ask::Forget);
    assert_eq!((b.unseen, b.list.len(), b.quiet), (0, 0, true));
    b.answer(&Ask::Tell(Box::new(told(CAPTURE, "d", 4))));
    assert_eq!(texts(&b), ["d"]);
}

#[test]
fn it_goes_through_the_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("notices.json");
    assert_eq!(Book::read(&p), Book::default(), "no file: nothing came");
    let mut b = Book::default();
    b.tell(Told {
        picture: Some("/x/cover.jpg".into()),
        action: "nav.game".into(),
        key: "12".into(),
        ..told(DOWNLOAD, "a", 1)
    });
    b.write(&p).unwrap();
    let back = Book::read(&p);
    assert_eq!((&back.list, back.unseen), (&b.list, 1));
    std::fs::write(&p, r#"{"version":99,"list":[],"unseen":4}"#).unwrap();
    assert_eq!(Book::read(&p), Book::default(), "of another version");
}

#[test]
fn how_long_ago() {
    let noon = 1_798_362_000; // some day at noon or so, whatever the clock of the machine is set to
    assert_eq!(when_text(noon, noon), "Just now");
    assert_eq!(when_text(noon + 5, noon), "Just now", "a clock set back");
    assert_eq!(when_text(noon - 59, noon), "Just now");
    assert_eq!(when_text(noon - 60, noon), "1 min ago");
    assert_eq!(when_text(noon - 3599, noon), "59 min ago");
    let hours = when_text(noon - 3600, noon);
    assert!(
        hours.starts_with("Today ") || hours.starts_with("Yesterday "),
        "{hours}"
    );
}

#[test]
fn the_datagrams_say_what_was_meant() {
    let t = Told {
        picture: Some("/v/a b.mp4".into()),
        ..told(CAPTURE, "Clip saved", 9)
    };
    for a in [
        Ask::Seen,
        Ask::Forget,
        Ask::Quiet(true),
        Ask::Quiet(false),
        Ask::Tell(Box::new(t)),
    ] {
        let d = a.datagram();
        assert_eq!(Ask::parse(&d), Some(a));
        // what else comes to that socket is not mistaken for it, nor this for something else
        assert!(crate::guide_sound::parse_slot(&d).is_none());
        assert!(crate::guide_sound::parse_set(&d).is_none());
        assert!(crate::guide_sound::parse_soft(&d).is_none());
        assert!(!crate::guide_sound::is_layouts_saved(&d));
    }
    assert_eq!(Ask::parse(b"accept"), None);
    assert_eq!(Ask::parse(b"notices\tquiet\t2"), None);
    assert_eq!(Ask::parse(b"notices\ttell\t{"), None);
    // only a capture is told this way
    let other = Ask::Tell(Box::new(told(AWARD, "Everything", 9))).datagram();
    assert_eq!(Ask::parse(&other), None);
}
