use super::*;
use crate::social::{Asked, Play};

/// The user plays Portal 2.
fn playing(invite: bool, stream: bool) -> Friends {
    let s = Social {
        play: Some(Play {
            app: 620,
            game: "Portal 2".into(),
            invite,
            stream,
        }),
        asked: Some(vec![]),
        ..world()
    };
    shown(s, Place::Guide)
}

fn asked(id: &str, how: &str, along: bool) -> Asked {
    Asked {
        id: id.into(),
        how: how.into(),
        at: 1_700_000_000,
        along,
    }
}

fn way_ids(f: &Friends, id: &str) -> Vec<&'static str> {
    f.ways(id).iter().map(|w| w.id).collect()
}

fn words(f: &Friends) -> Vec<String> {
    f.view().hints.into_iter().map(|h| h.1).collect()
}

fn why(e: Effect) -> String {
    match e {
        Effect::Refused(w) => w,
        e => panic!("not refused: {e:?}"),
    }
}

#[test]
fn the_ways_are_those_steam_has() {
    for (invite, stream, are) in [
        (false, false, vec![]),
        (true, false, vec!["invite"]),
        (false, true, vec!["stream"]),
        (true, true, vec!["invite", "stream"]),
    ] {
        let f = playing(invite, stream);
        assert_eq!(way_ids(&f, "33"), are);
        assert!(f.ways("21").is_empty(), "nobody who is offline");
        assert!(f.ways("99").is_empty(), "nor somebody unknown");
    }
}

#[test]
fn x_opens_a_card_and_a_sends_it() {
    let mut f = playing(true, true);
    assert_eq!(words(&f), ["Open the chat", "Invite", "Back"]);
    assert_eq!(f.key("secondary"), Effect::Opened);
    let c = f.view().card.unwrap();
    assert_eq!(
        (c.title.as_str(), c.text.as_str(), c.cursor),
        ("Play with Fay", "Portal 2", 0)
    );
    assert_eq!(words(&f), ["Choose", "Back"]);
    assert_eq!(f.key("up"), Effect::None);
    assert_eq!(f.key("tertiary"), Effect::None, "nothing behind the card");
    assert_eq!(f.key("lb"), Effect::None);
    assert_eq!(f.key("down"), Effect::Moved);
    assert_eq!(f.key("down"), Effect::None);
    assert_eq!(f.view().card.unwrap().cursor, 1);
    assert_eq!(f.key("back"), Effect::Back);
    assert_eq!(f.view().card, None, "the list is there again");
    assert_eq!(f.place(), Some(Place::Guide));

    // in a chat as in the list
    f.show(Place::Guide, None, "32");
    assert_eq!(f.key("secondary"), Effect::Opened);
    assert_eq!(f.view().card.unwrap().title, "Play with Pat");
    assert_eq!(f.choose_way(7), Effect::None);
    assert_eq!(f.choose_way(0), Effect::Ordered);
    assert_eq!((f.view().card, f.chat()), (None, "32"));
}

#[test]
fn what_goes_out_is_what_the_user_saw() {
    let t = tempfile::tempdir().unwrap();
    let mut said = json!({"v":1,"boot":"k","state":"ready","friends":[{"id":"7","name":"Ann","is":"online"}],
        "play":{"app":620,"game":"Portal 2","invite":true,"stream":true},"asked":[]});
    let write = |v: &serde_json::Value| std::fs::write(t.path().join(FILE), v.to_string()).unwrap();
    write(&said);
    let mut f = Friends::new(Some(t.path()), From::Overlay);
    f.set_steam(Steam::There);
    let now = Instant::now();
    f.tick(now);
    f.show(Place::Guide, None, "");
    f.key("secondary");
    assert_eq!(f.key("activate"), Effect::Ordered);
    f.tick(now);
    let ask: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(t.path().join("ask-overlay.json")).unwrap())
            .unwrap();
    let c = &ask["cmds"][0];
    assert_eq!(
        (&c["do"], &c["who"], &c["text"]),
        (&"invite".into(), &"7".into(), &"620".into())
    );
    said["acks"] = json!([{"n":c["n"],"ok":true}]);
    said["asked"] = json!([{"id":"7","how":"invite","at":1_700_000_000,"in":false}]);
    write(&said);
    let k = f.tick(now);
    assert_eq!(k.told, ["Ann was invited to Portal 2."]);
    assert!(k.wrong.is_empty());
    assert_eq!(f.view().rows[0].asked, "Invited");

    f.go("stream", "7");
    f.join_now("7");
    let o = f.out.as_ref().unwrap().orders();
    let (a, b) = (o[0].id().to_string(), o[1].id().to_string());
    said["acks"] =
        json!([{"n":a,"ok":false,"why":"elsewhere"},{"n":b,"ok":false,"why":"not-installed"}]);
    write(&said);
    let k = f.tick(now);
    assert_eq!(
        k.wrong,
        ["Ann was not invited. Friends still play along in another game."]
    );
    assert_eq!(
        k.joined,
        [(
            b,
            "You could not join. The game is not installed on this PC.".to_string()
        )]
    );
}

#[test]
fn an_invitation_over_the_internet_can_be_taken_back() {
    let mut f = playing(true, true);
    f.now.asked = Some(vec![
        asked("33", "stream", false),
        asked("33", "invite", false),
    ]);
    assert_eq!(way_ids(&f, "33"), ["invite", "unstream"]);
    assert_eq!(f.ways("33")[0].label, "Invite again");
    assert_eq!(f.ways("33")[1].label, "Take the invitation back");
    assert_eq!(f.people()[0].asked, "Asked to play along");
    f.now.asked = Some(vec![asked("33", "stream", true)]);
    assert_eq!(f.ways("33")[1].label, "End playing together");
    assert_eq!(f.people()[0].asked, "Plays along");
    // somebody who plays along without being seen can be sent away too
    f.now.asked = Some(vec![asked("21", "stream", true)]);
    assert_eq!(way_ids(&f, "21"), ["unstream"]);
    assert_eq!(f.go("unstream", "21"), Effect::Ordered);
    assert_eq!(
        why(f.go("unstream", "33")),
        "That is not possible any more."
    );
}

#[test]
fn x_says_why_there_is_no_way() {
    let mut f = playing(false, false);
    assert_eq!(
        why(f.key("secondary")),
        "Portal 2 does not let friends in now. Some games do only once you play online."
    );
    assert_eq!(words(&f), ["Open the chat", "Back"]);
    f.now.play = Some(Play {
        invite: true,
        ..f.now.play.clone().unwrap()
    });
    f.show(Place::Guide, None, "21");
    assert_eq!(why(f.key("secondary")), "New is offline.");
    f.now.play = None;
    assert_eq!(
        why(f.key("secondary")),
        "You can invite friends while a game from Steam runs."
    );
    f.now.asked = None;
    assert!(why(f.key("secondary")).starts_with("The Steam add-on is too old"));
    assert_eq!(f.view().card, None);
}

#[test]
fn a_theme_without_the_card_keeps_its_keys() {
    let mut f = playing(true, true);
    f.set_cards(false);
    assert_eq!(f.key("secondary"), Effect::None);
    let mut f = f.with_menus();
    assert_eq!(
        why(f.key("secondary")),
        "You can invite them in their menu. Press Start."
    );
    assert!(!words(&f).contains(&"Invite".into()));
    assert_eq!(f.view().card, None);
    assert_eq!(f.key("down"), Effect::Moved);
}

#[test]
fn a_press_on_a_part_closes_the_card() {
    let mut f = playing(true, true);
    f.key("secondary");
    assert_eq!(f.to_tab(0), Effect::Turned);
    assert_eq!(f.view().card, None);
}

#[test]
fn the_card_goes_when_the_game_does() {
    let mut f = playing(true, false);
    f.key("secondary");
    f.now.play = None;
    f.settle_card();
    assert_eq!(f.view().card, None);
    assert_eq!(f.key("down"), Effect::Moved, "the list has the keys again");
}

/// What A does is what stood there: a way that goes takes the card with it, one that comes does not push the others down.
#[test]
fn the_rows_of_the_card_do_not_move() {
    let mut f = playing(true, true);
    f.key("secondary");
    f.now.play.as_mut().unwrap().invite = false;
    f.settle_card();
    assert_eq!(f.view().card, None, "the first row is not the second now");
    assert_eq!(f.choose_way(0), Effect::None);

    let mut f = playing(false, true);
    f.key("secondary");
    f.now.play.as_mut().unwrap().invite = true;
    f.settle_card();
    let rows = |f: &Friends| f.view().card.map(|c| c.ways.iter().map(|w| w.id).collect());
    assert_eq!(rows(&f), Some(vec!["stream"]));
    assert_eq!(f.key("activate"), Effect::Ordered);

    let mut f = playing(true, true);
    f.key("secondary");
    f.now.play.as_mut().unwrap().app = 440;
    f.settle_card();
    assert_eq!(rows(&f), None, "another game");
}

/// Who plays along is asked for while a game runs, also when the user wants nothing else of Steam.
#[test]
fn a_game_that_runs_keeps_the_add_on_listening() {
    let t = tempfile::tempdir().unwrap();
    let ask = t.path().join("ask-console.json");
    let mut f = Friends::new(Some(t.path()), From::Console);
    f.set_steam(Steam::There);
    f.tick(Instant::now());
    assert!(!ask.exists(), "nothing is wanted");
    f.mind(true);
    f.tick(Instant::now());
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&ask).unwrap()).unwrap();
    assert_eq!((&v["watch"], &v["takes"]), (&json!(false), &json!([])));
    f.mind(false);
    f.tick(Instant::now());
    assert!(!ask.exists(), "and not any more");
}

#[test]
fn the_menu_of_a_friend_has_the_ways() {
    let f = playing(true, true).with_menus();
    let m = f.menu("32");
    let ids: Vec<_> = m.iter().map(|x| x.0.as_str()).take(5).collect();
    assert_eq!(
        ids,
        [
            "friend.chat",
            "friend.join",
            "friend.invite",
            "friend.stream",
            "friend.steam"
        ]
    );
    assert_eq!(m[2].1, "Invite to your game");
}
