use super::*;

fn put(dir: &Path, text: &str) {
    std::fs::write(dir.join(FILE), text).unwrap();
}

fn asked(dir: &Path, f: &str) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join(f)).unwrap()).unwrap()
}

#[test]
fn only_a_private_folder() {
    assert_eq!(dir_from(None), None);
    assert_eq!(dir_from(Some("".into())), None);
    assert_eq!(
        dir_from(Some("/run/user/7".into())).unwrap(),
        Path::new("/run/user/7/lutris-console/steam")
    );
}

#[test]
fn reads_what_the_add_on_wrote_and_forgives_what_is_odd() {
    let t = tempfile::tempdir().unwrap();
    let mut r = Reader::new(t.path());
    assert_eq!(r.look(), None, "no file, and there was none");
    put(
        t.path(),
        r#"{"v":1,"boot":"k","state":"ready","me":null,"later":[1],
        "friends":[{"id":"7","name":"Ann","is":"online","app":"620","game":"Portal 2","seen":null,"join":true}, 5, {"id":"8","nick":"Bo"}],
        "chats":[{"id":"7","unread":2,"at":99}],"requests":null,
        "notes":[{"n":3,"type":5,"kind":"achievement","at":1700000000000,"progress":[1,10.5]}],
        "acks":[{"n":"c-1","ok":false,"why":"late"}]}"#,
    );
    let s = r.look().unwrap();
    assert_eq!(
        (s.v, s.state.as_str(), s.me),
        (1, "ready", Person::default())
    );
    assert_eq!(s.friends.len(), 2, "the 5 is nobody");
    assert_eq!(
        (s.friends[0].app, s.friends[0].seen, s.friends[0].join),
        (620, 0, true)
    );
    assert_eq!(
        (s.friends[1].id.as_str(), s.friends[1].called()),
        ("8", "Bo")
    );
    assert_eq!(
        (s.notes[0].number, s.notes[0].progress),
        (5, Some((1.0, 10.5)))
    );
    assert!(s.requests.is_empty());
    assert_eq!(r.look(), None, "the same file");
    put(t.path(), "{ half");
    assert_eq!(r.look(), None, "it changes nothing");
    std::fs::remove_file(t.path().join(FILE)).unwrap();
    assert_eq!(r.look(), Some(Social::default()));
    assert_eq!(r.look(), None);
}

#[test]
fn a_wish_is_written_again_and_again_and_goes_with_foyer() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("ask-console.json");
    let mut o = Outbox::new(t.path(), From::Console);
    let t0 = Instant::now();
    o.beat(t0);
    assert!(!f.exists(), "nothing is wanted");
    assert_eq!(o.next(t0), None);
    o.want(Wants {
        takes: vec!["message"],
        ..Wants::default()
    });
    assert_eq!(o.next(t0), Some(t0));
    o.beat(t0);
    let v = asked(t.path(), "ask-console.json");
    assert_eq!(
        (&v["v"], &v["takes"][0], &v["watch"]),
        (&1.into(), &"message".into(), &false.into())
    );
    assert_eq!(o.next(t0), Some(t0 + BEAT));
    std::fs::remove_file(&f).unwrap();
    o.beat(t0 + BEAT / 2);
    assert!(!f.exists(), "not yet");
    o.beat(t0 + BEAT);
    assert!(f.exists());
    o.want(Wants::default());
    o.beat(t0 + BEAT);
    assert!(!f.exists());
    o.want(Wants {
        watch: true,
        ..Wants::default()
    });
    o.beat(t0 + BEAT);
    assert!(f.exists());
    drop(o);
    assert!(!f.exists(), "Steam has its pop-ups back");
}

#[test]
fn the_overlay_takes_no_pop_ups() {
    let t = tempfile::tempdir().unwrap();
    let mut o = Outbox::new(t.path(), From::Overlay);
    o.want(Wants {
        takes: vec!["message"],
        watch: true,
        ..Wants::default()
    });
    o.beat(Instant::now());
    assert_eq!(asked(t.path(), "ask-overlay.json").get("takes"), None);
}

#[test]
fn an_order_stands_until_it_was_done_and_not_for_ever() {
    let t = tempfile::tempdir().unwrap();
    let mut o = Outbox::new(t.path(), From::Console);
    let a = o.order("send", "7", "hello \"you\"");
    let b = o.order("join", "8", "");
    assert_ne!(a, b);
    let t0 = Instant::now();
    o.beat(t0);
    let v = asked(t.path(), "ask-console.json");
    assert_eq!(
        (&v["cmds"][0]["do"], &v["cmds"][0]["text"]),
        (&"send".into(), &"hello \"you\"".into())
    );
    let now = now_ms();
    assert!(o.settle(&[], now).is_empty());
    let ack = |n: &str, ok, why: &str| Ack {
        n: n.into(),
        ok,
        why: why.into(),
    };
    let d = o.settle(&[ack(&b, false, "not-open"), ack("other", true, "")], now);
    assert_eq!(
        (d.len(), d[0].order.what, d[0].why.as_str()),
        (1, "join", "not-open")
    );
    let d = o.settle(&[ack(&a, true, "")], now);
    assert_eq!((d[0].order.id(), d[0].why.as_str()), (a.as_str(), ""));
    assert!(o.orders().is_empty());
    o.beat(t0);
    assert!(!t.path().join("ask-console.json").exists());

    o.order("send", "7", "late");
    assert!(o.settle(&[], now_ms() + ORDER_MS - 1000).is_empty());
    let d = o.settle(&[], now_ms() + ORDER_MS + 1000);
    assert_eq!(d[0].why, "late");
}

#[test]
fn nobody_else_reads_what_is_written() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("steam");
    std::fs::create_dir(&d).unwrap();
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut o = Outbox::new(&d, From::Console);
    o.order("send", "7", "secret");
    o.beat(Instant::now());
    assert_eq!(
        std::fs::metadata(&d).unwrap().permissions().mode() & 0o777,
        0o700
    );
}
