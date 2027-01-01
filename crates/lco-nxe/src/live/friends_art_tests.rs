//! Tests of the pictures of friends. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::social::{Person, Social};

fn with(face: &str) -> Person {
    Person {
        pic: face.into(),
        ..Person::default()
    }
}

#[test]
fn every_picture_is_asked_for_ahead_once() {
    let (a, b, c) = ("aa".repeat(20), "bb".repeat(20), "cc".repeat(20));
    let mut s = Social {
        me: with(&c),
        friends: vec![with(&b), with(&a), with(&b), with(""), with("../../x")],
        requests: vec![with(&"0".repeat(40))],
        ..Social::default()
    };
    let mut asked = BTreeSet::new();
    assert_eq!(ahead(&s, &asked), [a.clone(), b.clone(), c.clone()]);
    asked.extend([a, b, c]);
    assert_eq!(ahead(&s, &asked), [""; 0]);
    let d = "dd".repeat(20);
    s.requests.push(with(&d));
    assert_eq!(ahead(&s, &asked), [d]);
    s.friends = (0..1000)
        .map(|i| with(&format!("{:040x}", i + 1)))
        .collect();
    assert_eq!(ahead(&s, &asked).len(), AHEAD);
}

#[test]
fn a_file_that_is_there_is_not_fetched_and_none_is_made_up() {
    let tmp = tempfile::tempdir().unwrap();
    let h = "ab".repeat(20);
    assert_eq!(face(tmp.path(), None, &h), None);
    let f = words::face_file(tmp.path(), &h).unwrap();
    image::RgbImage::from_pixel(300, 300, image::Rgb([1, 2, 3]))
        .save(&f)
        .unwrap();
    assert_eq!(face(tmp.path(), None, &h), Some(f.clone()));
    assert_eq!(face(tmp.path(), None, "../../etc/passwd"), None);
    let p = pixels(&f).unwrap();
    assert_eq!((p.w, p.h), (WIDE, WIDE));
    std::fs::write(&f, "no picture").unwrap();
    assert!(pixels(&f).is_none());
}
