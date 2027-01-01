use super::*;
use crate::social::{Ack, Chat, FILE, Invite, Open};
use serde_json::json;

#[path = "friends_play_tests.rs"]
mod playing_together;

fn someone(id: &str, name: &str, is: &str) -> Person {
    Person {
        id: id.into(),
        name: name.into(),
        is: is.into(),
        ..Person::default()
    }
}

fn world() -> Social {
    Social {
        v: 1,
        state: "ready".into(),
        me: someone("1", "Me", "online"),
        friends: vec![
            Person {
                seen: 10,
                ..someone("20", "Old", "offline")
            },
            Person {
                seen: 99,
                ..someone("21", "New", "offline")
            },
            someone("30", "zoe", "online"),
            someone("31", "Abe", "away"),
            Person {
                app: 620,
                game: "Portal 2".into(),
                line: "Chapter 3".into(),
                join: true,
                ..someone("32", "Pat", "online")
            },
            Person {
                fav: true,
                ..someone("33", "Fay", "online")
            },
        ],
        chats: vec![
            Chat {
                id: "21".into(),
                at: 500,
                said: "later".into(),
                mine: true,
                ..Chat::default()
            },
            Chat {
                id: "30".into(),
                at: 100,
                unread: 2,
                said: "hey\nthere".into(),
                ..Chat::default()
            },
            Chat {
                id: "31".into(),
                ..Chat::default()
            },
        ],
        requests: vec![someone("40", "Rex", "")],
        ..Social::default()
    }
}

/// Friends that are shown, without any files.
fn shown(s: Social, place: Place) -> Friends {
    let mut f = Friends::new(None, From::Console);
    f.steam = Steam::There;
    f.now = s;
    f.settle_cursors();
    f.show(place, None, "");
    f
}

fn ids(r: &[Row]) -> Vec<&str> {
    r.iter().map(|r| r.id.as_str()).collect()
}

#[test]
fn how_it_stands_with_steam() {
    let b = BridgeState {
        v: 1,
        at: 1_000_000,
        ..BridgeState::default()
    };
    let new = BridgeState {
        social: Some(4),
        ..b.clone()
    };
    let long = START_WAIT * 2;
    let short = Duration::from_secs(5);
    let of = |w, b, r, d| Steam::of(w, b, 1_000_500, r, d);
    assert_eq!(of(false, Some(&new), true, long), Steam::Off);
    assert_eq!(of(true, Some(&new), true, long), Steam::There);
    assert_eq!(of(true, Some(&b), true, long), Steam::Old);
    assert_eq!(of(true, None, false, long), Steam::Closed);
    assert_eq!(of(true, None, true, short), Steam::Starting);
    assert_eq!(of(true, None, true, long), Steam::Without);
    assert_eq!(
        Steam::of(true, Some(&new), 9_000_000, false, long),
        Steam::Closed,
        "an old file"
    );
}

#[test]
fn who_is_there_comes_first() {
    let f = shown(world(), Place::Guide);
    let l = f.people();
    assert_eq!(ids(&l), ["33", "32", "30", "31", "21", "20"]);
    assert_eq!(
        (
            l[0].heading.as_str(),
            l[1].heading.as_str(),
            l[4].heading.as_str()
        ),
        ("Online: 4", "", "Offline: 2")
    );
    assert_eq!(
        (l[1].line.as_str(), l[1].detail.as_str(), l[1].joins),
        ("Portal 2", "Chapter 3", true)
    );
    assert!(l[5].line.starts_with("Last online "), "{}", l[5].line);
    assert_eq!(
        l[5].line.matches(' ').count(),
        2,
        "the time is kept together: {}",
        l[5].line
    );
    let v = f.view();
    assert_eq!(
        (v.online, v.online_text.as_str(), v.unread, v.requests),
        (4, "Online: 4", 2, 1)
    );
    assert_eq!(v.count_text, "1 of 6");
    assert_eq!(
        v.tabs.iter().map(|t| t.2.as_str()).collect::<Vec<_>>(),
        ["4", "2", "1"]
    );
}

#[test]
fn the_cursor_stays_on_its_friend() {
    let mut f = shown(world(), Place::Guide);
    assert_eq!(f.key("down"), Effect::Moved);
    assert_eq!(f.view().rows[f.view().cursor as usize].id, "32");
    // they stop playing and go down in the list
    f.now.friends[4].app = 0;
    f.now.friends[4].game.clear();
    f.settle_cursors();
    let v = f.view();
    assert_eq!(
        (v.cursor, v.rows[v.cursor as usize].id.as_str()),
        (1, "32"),
        "by name before zoe"
    );
    f.now.friends.remove(4);
    f.settle_cursors();
    assert_eq!(f.view().rows[1].id, "30", "somebody else stands there now");
    for _ in 0..9 {
        f.key("down");
    }
    assert_eq!((f.view().cursor, f.key("down")), (4, Effect::None));
}

#[test]
fn a_page_has_columns() {
    assert_eq!(step("right", 0, 10, 4), Some(1));
    assert_eq!(step("right", 3, 10, 4), None);
    assert_eq!(step("left", 4, 10, 4), None);
    assert_eq!(step("down", 3, 10, 4), Some(7));
    assert_eq!(step("down", 7, 10, 4), Some(9), "the last line is short");
    assert_eq!(step("down", 8, 10, 4), None);
    assert_eq!(step("up", 2, 10, 4), None);
    assert_eq!(step("right", 9, 10, 4), None);
    assert_eq!(step("right", 0, 2, 1), None);
}

#[test]
fn chats_and_requests() {
    let mut f = shown(world(), Place::Guide);
    assert_eq!(f.key("lb"), Effect::None);
    assert_eq!(f.key("rb"), Effect::Turned);
    let v = f.view();
    assert_eq!(
        ids(&v.rows),
        ["30", "21"],
        "what was not read first; one without a word is none"
    );
    assert_eq!(
        (v.rows[0].line.as_str(), v.rows[1].line.as_str()),
        ("hey there", "You: later")
    );
    assert!(f.wants().chats);
    f.key("rb");
    assert_eq!(
        f.view().hints,
        [
            ("a", "Accept".to_string()),
            ("x", "Ignore".into()),
            ("b", "Back".into())
        ]
    );
    assert_eq!(f.key("tertiary"), Effect::None);
    assert_eq!(f.key("secondary"), Effect::Ordered);
    assert_eq!(f.key("back"), Effect::Leave);
}

#[test]
fn a_chat_opens_and_closes() {
    let mut s = world();
    let line = |id: &str, mine, at, t: &str| Line {
        id: id.into(),
        mine,
        at,
        text: t.into(),
        is: "sent".into(),
    };
    s.open = vec![Open {
        id: "33".into(),
        ready: true,
        more: true,
        loading: false,
        lines: vec![
            line("a", false, 1000, "hi"),
            line("b", false, 1010, "you?"),
            line("c", true, 1020, "\\[x\\]"),
            line("d", true, 9000, "ok"),
        ],
    }];
    let mut f = shown(s, Place::Guide);
    assert_eq!(f.key("activate"), Effect::Opened);
    assert_eq!(f.wants().open, "33");
    let v = f.view();
    assert_eq!(
        (v.chat.name.as_str(), v.chat_state, v.lines.len()),
        ("Fay", "ready", 4)
    );
    assert_eq!(
        v.lines.iter().map(|l| l.first).collect::<Vec<_>>(),
        [true, false, true, true]
    );
    assert_eq!(
        v.lines
            .iter()
            .map(|l| !l.when.is_empty())
            .collect::<Vec<_>>(),
        [true, false, false, true]
    );
    assert_eq!(v.lines[2].text, "[x]");
    // up: first what is there, then older ones
    f.set_room(1);
    assert_eq!(
        (f.key("up"), f.view().scroll, f.wants().older),
        (Effect::Moved, 1, 0)
    );
    assert_eq!((f.key("up"), f.wants().older), (Effect::None, 1));
    assert_eq!(
        (f.key("down"), f.key("down")),
        (Effect::Moved, Effect::None)
    );
    let Effect::Write { who, name, text } = f.key("activate") else {
        panic!()
    };
    assert_eq!(
        (who.as_str(), name.as_str(), text.as_str()),
        ("33", "Fay", "")
    );
    f.typing("33", "half");
    assert!(f.wants().typing > 0);
    assert_eq!(f.view().draft, "half");
    assert_eq!((f.key("back"), f.chat()), (Effect::Back, ""));
    assert_eq!(f.wants().typing, 0);
    f.key("activate");
    assert_eq!(f.view().draft, "half", "it is kept");
}

/// Another window is in front: nobody reads the chat, so it does not count as read; it is still there when the user comes back.
#[test]
fn a_chat_behind_another_window_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    let write = |open: serde_json::Value| {
        let v = json!({"v":1,"boot":"k","state":"ready","friends":[{"id":"7","name":"Ann","is":"online"}],"open":open});
        std::fs::write(t.path().join(FILE), v.to_string()).unwrap();
    };
    let asked = || -> serde_json::Value {
        let s = std::fs::read_to_string(t.path().join("ask-console.json")).unwrap();
        serde_json::from_str(&s).unwrap()
    };
    write(json!([{"id":"7","ready":true,"lines":[{"id":"1","at":5,"text":"hello"}]}]));
    let mut f = Friends::new(Some(t.path()), From::Console);
    f.set_steam(Steam::There);
    let t0 = Instant::now();
    f.show(Place::Page, None, "7");
    f.typing("7", "hm");
    f.tick(t0);
    assert_eq!((&asked()["open"], f.view().lines.len()), (&"7".into(), 1));

    f.set_behind(true);
    f.tick(t0);
    let a = asked();
    assert_eq!((&a["open"], &a["typing"]), (&"".into(), &0.into()));
    assert_eq!(a["watch"], true, "who is there is still wanted");
    write(json!([]));
    assert!(f.tick(t0).changed);
    let v = f.view();
    assert_eq!((v.lines.len(), v.chat_state), (1, "ready"));

    f.set_behind(false);
    f.tick(t0);
    assert_eq!(asked()["open"], "7");
}

/// Foyer ends right after the user sent something: that is waited for, and not longer than a moment.
#[test]
fn what_was_sent_right_before_the_end_still_goes_out() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().to_path_buf();
    let said =
        json!({"v":1,"boot":"k","state":"ready","friends":[{"id":"7","name":"Ann","is":"online"}]});
    std::fs::write(dir.join(FILE), said.to_string()).unwrap();
    let mut f = Friends::new(Some(&dir), From::Console);
    f.set_steam(Steam::There);
    f.tick(Instant::now());
    assert!(f.send("7", "bye"));
    let addon = std::thread::spawn(move || {
        let file = dir.join("ask-console.json");
        for _ in 0..100 {
            if let Ok(s) = std::fs::read_to_string(&file)
                && let Ok(a) = serde_json::from_str::<serde_json::Value>(&s)
            {
                let mut said = said;
                said["acks"] = json!([{"n": a["cmds"][0]["n"], "ok": true}]);
                std::fs::write(dir.join(FILE), said.to_string()).unwrap();
                return a["cmds"][0]["text"] == "bye" && a["takes"] == json!([]);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    });
    let t0 = Instant::now();
    f.stop();
    assert!(addon.join().unwrap(), "the add-on read it");
    assert!(!f.ordered());
    assert!(
        t0.elapsed() < LAST_ORDER,
        "nobody waits for longer than that"
    );
    assert!(!t.path().join("ask-console.json").exists());

    // nobody answers: it ends all the same
    f.send("7", "anyone?");
    let t0 = Instant::now();
    f.stop();
    assert!(t0.elapsed() < LAST_ORDER * 2);
}

#[test]
fn a_message_goes_through_the_files_once() {
    let t = tempfile::tempdir().unwrap();
    let write = |acks: serde_json::Value, lines: serde_json::Value| {
        let v = json!({"v":1,"boot":"k","state":"ready","friends":[{"id":"7","name":"Ann","is":"online"}],
            "open":[{"id":"7","ready":true,"lines":lines}],"acks":acks});
        std::fs::write(t.path().join(FILE), v.to_string()).unwrap();
    };
    write(json!([]), json!([]));
    let mut f = Friends::new(Some(t.path()), From::Console);
    assert!(f.set_steam(Steam::There));
    let t0 = Instant::now();
    assert!(f.tick(t0).changed);
    f.show(Place::Page, None, "7");
    assert!(!f.send("7", "  "));
    assert!(!f.send("8", "hello"), "that is nobody");
    f.typing("7", "hello");
    assert!(f.send("7", " hello "));
    f.tick(t0);
    let v = f.view();
    assert_eq!(
        (v.lines.len(), v.lines[0].state, v.draft.as_str()),
        (1, "sending", "")
    );
    let ask: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(t.path().join("ask-console.json")).unwrap())
            .unwrap();
    let n = ask["cmds"][0]["n"].as_str().unwrap().to_string();
    assert_eq!(
        (&ask["cmds"][0]["text"], &ask["open"]),
        (&"hello".into(), &"7".into())
    );
    write(
        json!([{"n":n,"ok":true}]),
        json!([{"id":"1","mine":true,"at":5,"text":"hello","is":"sent"}]),
    );
    let k = f.tick(t0);
    assert!(k.changed && k.wrong.is_empty());
    assert_eq!(
        f.view().lines.iter().map(|l| l.state).collect::<Vec<_>>(),
        ["sent"]
    );

    // one that does not get through is there to be sent again
    f.send("7", "again");
    let n = f.out.as_ref().unwrap().orders()[0].id().to_string();
    write(json!([{"n":n,"ok":false,"why":"refused"}]), json!([]));
    assert_eq!(
        f.tick(t0).wrong,
        ["Your message was not sent. Steam refused it."]
    );
    assert_eq!(f.view().draft, "again");
}

#[test]
fn pop_ups_are_told_once_and_only_fresh_ones() {
    let n = |n, at| Note {
        n,
        at,
        ..Note::default()
    };
    let mut heard = Default::default();
    let s = Social {
        boot: "a".into(),
        notes: vec![n(1, 50), n(2, 1_000), n(3, 20_000)],
        ..Social::default()
    };
    let l = news(&s, &mut heard, 100, 21_000);
    assert_eq!(
        l.iter().map(|n| n.n).collect::<Vec<_>>(),
        [3],
        "one is from before, one is old"
    );
    assert!(news(&s, &mut heard, 100, 21_000).is_empty());
    let s = Social {
        boot: "b".into(),
        notes: vec![n(1, 22_000)],
        ..Social::default()
    };
    assert_eq!(
        news(&s, &mut heard, 100, 22_500).len(),
        1,
        "Steam started again and counts from one"
    );
}

#[test]
fn without_a_list_a_is_what_helps() {
    let mut f = shown(world(), Place::Page);
    for (s, e) in [
        (Steam::Off, Effect::Settings),
        (Steam::Closed, Effect::StartSteam),
        (Steam::Starting, Effect::None),
        (Steam::Without, Effect::Setup),
        (Steam::Old, Effect::Setup),
    ] {
        f.steam = s;
        let v = f.view();
        assert!(!v.state_text.is_empty() && v.rows.is_empty(), "{s:?}");
        assert_eq!(f.key("activate"), e);
        assert_eq!(v.hints.len(), if e == Effect::None { 1 } else { 2 });
        assert_eq!(f.key("back"), Effect::Leave);
        assert_eq!((f.online(), f.waiting()), (None, (0, 0)));
    }
    f.steam = Steam::There;
    f.now.state = "signed-out".into();
    assert_eq!(f.key("activate"), Effect::Ordered);
}

#[test]
fn joining() {
    let mut f = shown(world(), Place::Guide);
    assert_eq!(
        f.key("tertiary"),
        Effect::Refused("They are not in a game.".into())
    );
    f.key("down");
    let to = |who: &str, name: &str, stream| {
        Effect::Join(Into {
            who: who.into(),
            name: name.into(),
            app: 620,
            game: "Portal 2".into(),
            stream,
        })
    };
    assert_eq!(f.key("tertiary"), to("32", "Pat", false));
    f.now.invites = vec![Invite {
        id: "31".into(),
        app: 620,
        game: "Portal 2".into(),
        at: 1,
        stream: false,
    }];
    assert_eq!(ids(&f.people())[0], "31", "who asks the user stands first");
    f.show(Place::Guide, None, "31");
    assert_eq!(f.view().chat_note, "Abe invites you to Portal 2");
    assert_eq!(f.key("tertiary"), to("31", "Abe", false));
    f.now.invites[0].stream = true;
    assert_eq!(
        f.view().chat_note,
        "Abe asks you to play along on their PC: Portal 2"
    );
    assert_eq!(f.key("tertiary"), to("31", "Abe", true));
}

#[test]
fn the_menu_of_a_friend() {
    let mut f = shown(world(), Place::Page);
    assert_eq!(f.key("start"), Effect::None, "the overlay has no menus");
    f = f.with_menus();
    assert_eq!(f.key("start"), Effect::Menu("33".into()));
    let m = f.menu("32");
    assert_eq!(
        m.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        [
            "friend.chat",
            "friend.join",
            "friend.steam",
            "friend.status.online",
            "friend.status.away",
            "friend.status.invisible"
        ]
    );
    assert!(m[3].2, "that is how the user is seen now");
}

#[test]
fn codes_of_steam_are_words() {
    let g = |a| (a == 620).then(|| "Portal 2".to_string());
    for (raw, is) in [
        ("plain", "plain"),
        (r"\[b\] and \\", r"[b] and \"),
        ("[emoticon]:steamhappy:[/emoticon]!", ":steamhappy:!"),
        (
            "[gameinvite appid=\"620\" connect=\"x\"][/gameinvite]",
            "I invite you to Portal 2",
        ),
        ("[lobbyinvite appid=5]", "I invite you to a game"),
        (
            "[gameinvite appid=620 remoteplay=\"a=1\"][/gameinvite]",
            "Play along on my PC: Portal 2",
        ),
        ("[url=https://a.b/c]here[/url]", "here"),
        ("[url]https://a.b/c[/url]", "https://a.b/c"),
        ("[img src=\"https://a.b/c.png\"][/img]", "(picture)"),
        ("[B]bold[/B] x", "bold x"),
        ("[sticker type=\"Hi\" limit=\"0\"][/sticker]", "(sticker)"),
        ("a [thing] b", "a [thing] b"),
        ("open [", "open ["),
        ("tail \\", "tail \\"),
        ("[spoiler]ü[/spoiler] é [quote=me]q", "ü é q"),
    ] {
        assert_eq!(plain(raw, &g), is, "{raw}");
    }
}

#[test]
fn no_folder_no_friends() {
    let mut f = Friends::new(None, From::Console);
    f.set_steam(Steam::There);
    assert_eq!(f.steam(), Steam::Without);
    assert_eq!(f.next(Instant::now()), None);
    assert!(!f.tick(Instant::now()).changed);
    let _ = Ack::default();
}
