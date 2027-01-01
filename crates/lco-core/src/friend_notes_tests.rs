use super::*;

fn note(kind: &str, number: u32) -> Note {
    Note {
        n: 1,
        kind: kind.into(),
        number,
        who: "7".into(),
        name: "Ann".into(),
        ..Note::default()
    }
}

fn say(n: &Note) -> Option<Notice> {
    notice(n, Own::default(), &|_| true, &|a| {
        (a == 620).then(|| "Portal 2".into())
    })
}

fn words(n: &Note) -> (String, String, String, String) {
    let x = say(n).unwrap();
    (x.told.head, x.told.text, x.line, x.told.action)
}

fn four(a: &str, b: &str, c: &str, d: &str) -> (String, String, String, String) {
    (a.into(), b.into(), c.into(), d.into())
}

#[test]
fn what_friends_do() {
    let m = Note {
        text: "hi [emoticon]steamhappy[/emoticon]\nyou".into(),
        ..note("message", 8)
    };
    assert_eq!(
        words(&m),
        four(
            "Ann",
            "hi :steamhappy: you",
            "Ann: hi :steamhappy: you",
            CHAT
        )
    );
    assert_eq!(say(&m).unwrap().told.key, "7");
    let g = Note { group: true, ..m };
    assert_eq!(words(&g).3, "", "a group has no page");
    let i = Note {
        app: 620,
        ..note("invite", 8)
    };
    assert_eq!(
        words(&i),
        four(
            "Ann",
            "Invites you to Portal 2",
            "Ann invites you to Portal 2",
            CHAT
        )
    );
    let p = Note {
        game: "Hades".into(),
        ..note("playing", 3)
    };
    assert_eq!(
        words(&p),
        four("Ann", "Is playing Hades", "Ann is playing Hades", CHAT)
    );
    assert_eq!(say(&p).unwrap().how, How::Passing);
    assert_eq!(words(&note("request", 2)).2, "Ann wants to be your friend");
    let r = Note {
        who: "".into(),
        name: "".into(),
        count: 3,
        ..note("request", 10)
    };
    assert_eq!(
        words(&r),
        four(
            "Friends",
            "3 people want to be your friend",
            "3 people want to be your friend",
            REQUESTS
        )
    );
}

#[test]
fn achievements_have_the_picture_of_steam() {
    let a = Note {
        app: 620,
        title: "Wake Up Call".into(),
        pic: "/clientassets/achievements/620/ab12.jpg".into(),
        ..note("achievement", 5)
    };
    let n = say(&a).unwrap();
    assert_eq!(
        (
            n.told.kind.as_str(),
            n.told.head.as_str(),
            n.told.text.as_str()
        ),
        ("award", "Achievement unlocked", "Wake Up Call")
    );
    let Picture::Web(l) = n.picture else { panic!() };
    assert_eq!(
        l[0],
        "https://shared.fastly.steamstatic.com/community_assets/images/apps/620/ab12.jpg"
    );
    let p = Note {
        progress: Some((3.0, 10.0)),
        ..a.clone()
    };
    assert_eq!(words(&p).2, "Portal 2: Wake Up Call (3 of 10)");
    let odd = Note {
        pic: "/x/a b?c=..".into(),
        ..a
    };
    assert_eq!(say(&odd).unwrap().picture, Picture::None);
}

#[test]
fn every_kind_the_add_on_has_is_taken_and_says_something_or_nothing_on_purpose() {
    for k in TAKES {
        for number in 1..=70 {
            let n = Note {
                name: "".into(),
                who: "".into(),
                ..note(k, number)
            };
            match say(&n) {
                None => assert!(["quiet", "ours"].contains(&k), "{k}"),
                Some(x) => assert!(
                    !x.told.text.is_empty() && !x.told.head.is_empty() && !x.line.is_empty(),
                    "{k} {number}"
                ),
            }
        }
    }
}

#[test]
fn the_switches_and_foyers_own_captures() {
    let n = note("playing", 3);
    assert!(notice(&n, Own::default(), &|g| g != Group::People, &|_| None).is_none());
    let c = note("capture", 14);
    assert!(say(&c).is_some());
    assert!(notice(&c, Own { capture: true }, &|_| true, &|_| None).is_none());
}

#[test]
fn a_long_message_is_cut_at_a_word() {
    let m = Note {
        text: "word ".repeat(60),
        ..note("message", 8)
    };
    let t = say(&m).unwrap().told.text;
    assert!(t.ends_with("word...") && t.chars().count() <= 120, "{t}");
}

#[test]
fn faces() {
    let h = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(
        face_url(h).unwrap(),
        format!("https://avatars.fastly.steamstatic.com/{h}_full.jpg")
    );
    for bad in ["", "../../x", &"0".repeat(40), &h[1..]] {
        assert_eq!(face_url(bad), None, "{bad}");
    }
}

#[test]
fn a_friend_has_one_avatar_and_one_file() {
    let of = |n: u64| figure_of(&(76_561_190_000_000_000 + n).to_string());
    assert_eq!(of(5), of(5));
    let all: std::collections::BTreeSet<String> = (0..70).map(of).collect();
    assert!(all.len() > 60, "they do not all look alike: {}", all.len());
    let dir = Path::new("/x");
    let hash = "ab".repeat(20);
    assert_eq!(face_file(dir, &hash), Some(dir.join(format!("{hash}.jpg"))));
    assert_eq!(face_file(dir, "../../etc/passwd"), None);
    assert_eq!(face_file(dir, &"0".repeat(40)), None);
}
