//! The user's friends on Steam in the guide over a game (Theme API 1.60), on each of our looks: a Steam that is only files is read, the
//! list and a chat are drawn, and what is asked of the add-on is what the user did. `LCO_OVERLAY_PNG_DIR` keeps the pictures.

use lco_core::guide::GuideMotion;
use lco_core::notices::Told;
use lco_overlay::preview::Preview;
use serde_json::{Value as Json, json};
use slint::Model;
use slint_interpreter::Value;
use std::path::PathBuf;

mod common;
use common::{data, guide_of, picture, seen, word};

const STILL: GuideMotion = GuideMotion {
    scale: 1.0,
    reduced: true,
};
const ZOE: &str = "90000000000000002";

/// The add-on's folder with made-up friends.
struct Steam {
    tmp: tempfile::TempDir,
    said: Json,
}

impl Steam {
    fn new() -> Steam {
        let tmp = tempfile::tempdir().unwrap();
        let faces = tmp.path().join("faces");
        std::fs::create_dir(&faces).unwrap();
        let hash = "ab".repeat(20);
        let f = picture(&faces, "a.png", 184, 184);
        std::fs::rename(f, faces.join(format!("{hash}.jpg"))).unwrap();
        let someone = |n: usize, name: &str, is: &str| json!({ "id": format!("{}", 90_000_000_000_000_000 + n), "name": name, "is": is, "pic": hash });
        let mut l = vec![
            someone(1, "Marlow Finch", "online"),
            someone(2, "Zephyr", "online"),
        ];
        l[0]["app"] = json!(620);
        l[0]["game"] = json!("Blue Harbor");
        l.extend((3..30).map(|n| someone(n, &format!("Friend {n:02}"), "offline")));
        let mut s = Steam {
            tmp,
            said: json!({
                "v": 1, "boot": "a", "state": "ready", "rev": 1, "me": someone(99, "Me", "online"), "friends": l,
                "requests": [someone(98, "Rex", "")],
                "chats": [{ "id": ZOE, "at": 100, "unread": 2, "said": "are you coming?" }],
            }),
        };
        s.says(|_| {});
        s
    }

    fn dir(&self) -> PathBuf {
        self.tmp.path().into()
    }

    fn says(&mut self, change: impl FnOnce(&mut Json)) {
        change(&mut self.said);
        let rev = self.said["rev"].as_u64().unwrap() + 1;
        self.said["rev"] = json!(rev);
        // (another length each time: two files of one moment are told apart by it)
        self.said["pad"] = json!("x".repeat(rev as usize));
        std::fs::write(self.dir().join("social.json"), self.said.to_string()).unwrap();
        self.lives();
    }

    /// Its sign of life, which is old after some seconds: on a PC with much to do the pictures take longer than that.
    fn lives(&self) {
        let rev = &self.said["rev"];
        let state = json!({ "v": 1, "at": lco_core::steam_bridge::now_ms(), "seq": rev, "steam": true, "actions": [], "social": rev });
        std::fs::write(self.dir().join("state.json"), state.to_string()).unwrap();
    }

    fn asked(&self) -> Json {
        std::fs::read_to_string(self.dir().join("ask-overlay.json"))
            .map(|t| serde_json::from_str(&t).unwrap())
            .unwrap_or_default()
    }
}

fn list(p: &Preview, name: &str) -> Vec<Value> {
    match p.global_value("Friends", name) {
        Some(Value::Model(m)) => m.iter().collect(),
        v => panic!("Friends.{name} is no list: {v:?}"),
    }
}

fn said(p: &Preview, name: &str) -> Value {
    p.global_value("Friends", name).unwrap()
}

/// So many pixels are others now.
fn changed(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
}

fn guide(look: &str) -> Preview {
    let d = data("Halo Infinite", None, true, STILL);
    if look != "nxe" {
        return guide_of(look, 1920, 1080, d);
    }
    // (that one is not under `themes`)
    let style = common::repo().join("nxe/nxe/overlay/overlay.slint");
    let mut p = Preview::new(&style, 1920, 1080, d).unwrap();
    p.settle();
    p
}

fn on_this_look(look: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let see = |p: &mut Preview, what: &str| seen(p, &format!("{look}-friends-{what}"), tmp.path());
    let mut steam = Steam::new();
    let mut p = guide(look);
    let guide = see(&mut p, "0-guide");

    assert!(p.friends(&steam.dir(), ""), "{look} has a place for them");
    let people = see(&mut p, "1-list");
    assert!(changed(&guide, &people) > 40_000, "{look}: they are drawn");
    let names: Vec<String> = list(&p, "items").iter().map(|f| word(f, "name")).collect();
    assert_eq!(
        (names[0].as_str(), names[1].as_str(), names.len()),
        ("Marlow Finch", "Zephyr", 29)
    );
    let Value::Struct(first) = &list(&p, "items")[0] else {
        panic!("no friend");
    };
    assert_eq!(first.get_field("has-picture"), Some(&Value::Bool(true)));
    let asked = steam.asked();
    assert_eq!(
        (&asked["watch"], &asked["open"]),
        (&json!(true), &json!(""))
    );
    assert_eq!(asked.get("takes"), None, "the pop-ups are the console's");

    // the list goes on under the edge, and the cursor stays in sight
    for _ in 0..20 {
        steam.lives();
        p.friends_key("down");
        p.settle();
    }
    assert_eq!(said(&p, "cursor"), Value::Number(20.0));
    let far = see(&mut p, "2-far");
    assert!(changed(&people, &far) > 5_000, "{look}: the list moved");

    // a chat: it counts as read when it is on the screen, and not before
    assert!(p.friends(&steam.dir(), &format!("chat:{ZOE}")));
    assert_eq!(steam.asked()["open"], ZOE);
    let line = |id: usize, mine: bool, text: &str| json!({ "id": id.to_string(), "at": 100 + id, "mine": mine, "text": text });
    let mut l: Vec<Json> = (0..30)
        .map(|n| line(n, n % 3 == 0, "a line of some length that says little"))
        .collect();
    l.push(line(40, false, "are you coming?"));
    steam.says(|s| s["open"] = json!([{ "id": ZOE, "ready": true, "lines": l }]));
    p.friends_look();
    let chat = see(&mut p, "3-chat");
    assert!(changed(&far, &chat) > 10_000, "{look}: the chat is drawn");
    assert_eq!(list(&p, "lines").len(), 31);
    p.friends_hear();
    p.friends_key("up");
    p.friends_key("up");
    let older = see(&mut p, "4-older");
    assert!(changed(&chat, &older) > 500, "{look}: older lines come in");

    // A asks for the keyboard; only what is sent goes out
    assert_eq!(p.friends_key("activate"), "write");
    assert_eq!(steam.asked()["cmds"], json!([]));
    p.friends_send(ZOE, "on my way");
    let o = steam.asked()["cmds"].clone();
    assert_eq!(
        (
            o.as_array().unwrap().len(),
            &o[0]["do"],
            &o[0]["who"],
            &o[0]["text"]
        ),
        (1, &json!("send"), &json!(ZOE), &json!("on my way"))
    );
    see(&mut p, "5-sent");
    steam.says(|s| s["acks"] = json!([{ "n": o[0]["n"], "ok": true }]));
    p.friends_look();
    assert_eq!(steam.asked()["cmds"], json!([]), "and once");

    // the card about playing together: over the chat as over the list
    steam.says(|s| {
        s["play"] = json!({ "app": 620, "game": "Blue Harbor", "invite": true, "stream": true });
        s["asked"] = json!([]);
        s["friends"][0]["join"] = json!(true);
    });
    p.friends_look();
    let before = see(&mut p, "5a-before-card");
    assert_eq!(p.friends_key("secondary"), "nothing");
    assert_eq!(said(&p, "asking"), Value::Bool(true));
    assert_eq!(list(&p, "ask-rows").len(), 2);
    let card = see(&mut p, "5b-card");
    assert!(changed(&before, &card) > 8_000, "{look}: the card is drawn");
    p.friends_key("down");
    let second = see(&mut p, "5c-card-second");
    assert!(changed(&card, &second) > 500, "{look}: its cursor is seen");
    p.friends_key("activate");
    assert_eq!(said(&p, "asking"), Value::Bool(false));
    let o = steam.asked()["cmds"].clone();
    assert_eq!(
        (&o[0]["do"], &o[0]["who"], &o[0]["text"]),
        (&json!("stream"), &json!(ZOE), &json!("620"))
    );
    steam.says(|s| {
        s["acks"] = json!([{ "n": o[0]["n"], "ok": true }]);
        s["asked"] = json!([{ "id": ZOE, "how": "stream", "at": 100, "in": false }]);
    });
    p.friends_look();
    let gone = see(&mut p, "5d-asked");
    let left = changed(&before, &gone);
    assert!(left < 30_000, "{look}: {left} pixels of the card are left");

    // back to the list, then to the guide, which is as it was
    assert_eq!(p.friends_key("back"), "nothing");
    assert_eq!(said(&p, "chat-open"), Value::Bool(false));
    assert_eq!(steam.asked()["open"], "");
    // joining is the console's: with the game that runs, or with another one
    assert!(p.friends(&steam.dir(), ""));
    see(&mut p, "5e-list-asked");
    assert_eq!(p.friends_key("tertiary"), "join here");
    steam.says(|s| s["play"] = Json::Null);
    p.friends_look();
    assert_eq!(p.friends_key("tertiary"), "join");
    assert_eq!(p.friends_key("back"), "closed");
    let after = see(&mut p, "6-guide");
    let left = changed(&guide, &after);
    assert!(
        left < 500,
        "{look}: {left} pixels of them are left over the guide"
    );
    assert_eq!(
        steam.asked(),
        Json::Null,
        "nothing is wanted of Steam any more"
    );

    // Steam is closed: that is said, with what helps
    std::fs::remove_file(steam.dir().join("state.json")).unwrap();
    assert!(p.friends(&steam.dir(), ""));
    see(&mut p, "7-closed");
    assert_eq!(said(&p, "state"), Value::String("closed".into()));
    assert!(list(&p, "items").is_empty());
}

/// A notice comes in, or goes, by timers of the theme, too.
fn comes(p: &mut Preview) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        p.settle();
    }
}

/// What Steam would have popped up over a game: a message with the friend's picture, an achievement with its own, and something without one.
fn notices_on(look: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let face = picture(tmp.path(), "face.png", 184, 184);
    let mut p = guide(look);
    p.shut();
    p.settle();
    let game = seen(&mut p, &format!("{look}-notice-0-none"), tmp.path());
    for (kind, head, text, art) in [
        (
            "message",
            "Marlow Finch",
            "are you coming? we start at eight, and there is room for one more",
            true,
        ),
        ("friend", "Zephyr", "Playing Blue Harbor", true),
        ("award", "Achievement", "A better view", true),
        ("steam", "Steam", "You have a new gift", false),
    ] {
        let told = Told {
            picture: art.then(|| face.clone()),
            ..Told::of(kind, head, text)
        };
        let n = told.notice(5000);
        p.notice(Some(&n));
        comes(&mut p);
        let up = seen(&mut p, &format!("{look}-notice-{kind}"), tmp.path());
        let n = changed(&game, &up);
        assert!((3_000..400_000).contains(&n), "{look}: {kind}: {n} pixels");
        p.notice(None);
        comes(&mut p);
    }
    let after = seen(&mut p, &format!("{look}-notice-9-gone"), tmp.path());
    assert_eq!(changed(&game, &after), 0, "{look}: nothing of them is left");
}

#[test]
fn notices_on_nxe() {
    notices_on("nxe");
}

#[test]
fn notices_on_lumen() {
    notices_on("lumen");
}

#[test]
fn notices_on_iris() {
    notices_on("iris");
}

#[test]
fn on_nxe() {
    on_this_look("nxe");
}

#[test]
fn on_lumen() {
    on_this_look("lumen");
}

#[test]
fn on_iris() {
    on_this_look("iris");
}
