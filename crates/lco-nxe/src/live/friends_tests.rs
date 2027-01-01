//! Tests of the friends driver: a console on the golden theme beside a Steam that is only files. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use serde_json::{Value as Json, json};

const PAT: &str = "90000000000000001";
const ZOE: &str = "90000000000000002";
const OLD: &str = "90000000000000003";

/// The add-on's side of the folder.
struct Addon {
    dir: PathBuf,
    said: Json,
}

impl Addon {
    fn new(r: &Rig) -> Addon {
        let dir = r.live.steam.dir.clone();
        std::fs::create_dir_all(&dir).unwrap();
        let someone = |id: &str, name: &str, is: &str| json!({ "id": id, "name": name, "is": is });
        let mut pat = someone(PAT, "Pat", "online");
        pat["app"] = json!(620);
        pat["game"] = json!("Portal 2");
        Addon {
            dir,
            said: json!({
                "v": 1, "boot": "a", "state": "ready", "rev": 1,
                "me": someone("90000000000000009", "Me", "online"),
                "friends": [someone(OLD, "Old", "offline"), someone(ZOE, "Zoe", "online"), pat],
                "requests": [someone("90000000000000004", "Rex", "")],
                "chats": [{ "id": ZOE, "at": 100, "unread": 2, "said": "hey" }],
            }),
        }
    }

    /// The add-on lives and says this; Foyer looks.
    fn says(&mut self, r: &Rig, change: impl FnOnce(&mut Json)) {
        change(&mut self.said);
        let rev = self.said["rev"].as_u64().unwrap() + 1;
        self.said["rev"] = json!(rev);
        // (another length each time: two files of one moment are told apart by it)
        self.said["pad"] = json!("x".repeat(rev as usize));
        let write = |f: &str, v: &Json| std::fs::write(self.dir.join(f), v.to_string()).unwrap();
        write("social.json", &self.said);
        write(
            "state.json",
            &json!({ "v": 1, "at": bridge::now_ms(), "seq": rev, "steam": true, "actions": [], "social": rev }),
        );
        r.live.friends_second();
        r.live.friends_beat();
    }

    /// What Foyer wants of it now; null: nothing.
    fn asked(&self) -> Json {
        std::fs::read_to_string(self.dir.join("ask-console.json"))
            .map(|t| serde_json::from_str(&t).unwrap())
            .unwrap_or_default()
    }
}

impl Drop for Addon {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn word(r: &Rig, p: &str) -> String {
    text(&r.get("Friends", p))
}

fn names(r: &Rig) -> Vec<String> {
    let l = r.live.friends.last.borrow();
    l.items.iter().map(|f| f.name.clone()).collect()
}

fn number(r: &Rig, p: &str) -> f64 {
    match r.get("Friends", p) {
        Value::Number(x) => x,
        v => panic!("Friends.{p} is {v:?}"),
    }
}

#[test]
fn the_page_shows_who_is_there_and_opens_a_chat() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    r.live.friends_second();
    assert_eq!(r.get("Friends", "available"), b(true));
    assert_eq!(word(&r, "state"), "closed", "nothing was written so far");
    assert_eq!(steam.asked()["watch"], Json::Null);

    steam.says(&r, |_| {});
    let brief = r.live.friends_brief().unwrap();
    assert_eq!((brief.online, brief.waiting), (Some(2), 3));
    assert!(names(&r).is_empty(), "nobody looks at them");

    r.live.friends_open("");
    r.live.friends_gate();
    assert_eq!(word(&r, "place"), "page");
    assert_eq!(word(&r, "state"), "ready");
    assert_eq!(names(&r), ["Pat", "Zoe", "Old"]);
    assert_eq!((number(&r, "online"), number(&r, "columns")), (2.0, 2.0));
    r.live.friends_beat();
    assert_eq!(steam.asked()["watch"], true);
    assert_eq!(steam.asked()["open"], "", "nothing counts as read yet");

    r.live.friends_key("right");
    r.live.friends_key("activate");
    assert_eq!(r.get("Friends", "chat-open"), b(true));
    assert_eq!(steam.asked()["open"], ZOE);
    steam.says(&r, |s| {
        s["open"] = json!([{ "id": ZOE, "ready": true,
            "lines": [{ "id": "1", "at": 100, "text": "hey" }] }]);
    });
    {
        let l = r.live.friends.last.borrow();
        assert_eq!(l.lines.len(), 1);
        assert_eq!((l.lines[0].text.as_str(), l.lines[0].mine), ("hey", false));
    }

    r.live.friends_key("back");
    assert_eq!(r.get("Friends", "chat-open"), b(false));
    assert_eq!(steam.asked()["open"], "");
    r.live.friends_key("back");
    r.live.friends_gate();
    assert_eq!(word(&r, "place"), "", "B on the list leaves the page");
    r.live.friends_beat();
    assert_ne!(steam.asked()["watch"], true);
}

#[test]
fn only_what_was_written_and_sent_goes_out_and_once() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    steam.says(&r, |_| {});
    r.live.friends_open(&format!("{CHAT}{ZOE}"));
    r.live.friends_gate();
    let orders = |a: &Addon| a.asked()["cmds"].as_array().cloned().unwrap_or_default();
    r.live.friends_key("activate");
    assert!(r.live.writes_message(), "the keyboard is up for her");
    assert!(orders(&steam).is_empty());

    r.live.friends_typed(ZOE, "   ");
    assert!(orders(&steam).is_empty(), "nothing was written");
    r.live.friends_typed(ZOE, "see you at eight");
    let l = orders(&steam);
    assert_eq!(l.len(), 1);
    assert_eq!(
        (&l[0]["do"], &l[0]["who"], &l[0]["text"]),
        (&json!("send"), &json!(ZOE), &json!("see you at eight"))
    );
    let n = l[0]["n"].clone();
    assert_eq!(
        r.live.friends.last.borrow().lines.len(),
        1,
        "it is on its way"
    );
    steam.says(&r, |s| s["acks"] = json!([{ "n": n, "ok": true }]));
    r.live.friends_beat();
    assert!(orders(&steam).is_empty(), "and goes no second time");

    // what Steam could not send is there again to be sent by the user
    r.live.friends_typed(ZOE, "are you there?");
    let n = orders(&steam)[0]["n"].clone();
    steam.says(&r, |s| {
        s["acks"] = json!([{ "n": n, "ok": false, "why": "failed" }]);
    });
    r.live.friends_beat();
    assert!(orders(&steam).is_empty());
    assert_eq!(word(&r, "draft"), "are you there?");
}

/// A controller's receiver that starts anew two seconds after Foyer did: Steam's pop-ups about it came through.
#[test]
fn what_foyer_takes_is_said_before_its_first_second() {
    let r = rig_on("_golden-api160");
    let steam = Addon::new(&r);
    let said = json!({ "v": 1, "at": bridge::now_ms(), "actions": [], "social": 7 });
    std::fs::write(steam.dir.join("state.json"), said.to_string()).unwrap();
    r.live.focused.set(true);
    r.live.friends_first();
    let takes = steam.asked()["takes"].as_array().cloned().unwrap();
    assert!(takes.contains(&json!("ours")), "{takes:?}");
}

#[test]
fn steam_keeps_its_pop_ups_unless_foyer_says_them() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    let takes = |a: &Addon| a.asked()["takes"].as_array().map_or(0, Vec::len);
    r.live.focused.set(true);
    steam.says(&r, |_| {});
    r.live.friends_beat();
    assert_eq!(takes(&steam), TAKES.len());

    r.live.focused.set(false);
    r.live.friends_focus();
    assert_eq!(takes(&steam), 0, "on the desktop they are Steam's");
    // a controller that comes or goes is Foyer's as long as it runs, and the add-on has nothing else to do for that
    let at = steam.asked()["at"].as_u64().unwrap();
    assert_eq!(
        (&steam.asked()["pads"], &steam.asked()["rest"]),
        (&json!(true), &json!(true))
    );
    std::thread::sleep(Duration::from_millis(3200));
    steam.says(&r, |_| {});
    assert!(
        steam.asked()["at"].as_u64().unwrap() > at,
        "and that is said again and again"
    );
    r.live.focused.set(true);
    r.live.friends_focus();
    assert_eq!(takes(&steam), TAKES.len());

    assert!(r.live.shared.set_steam_notices(false));
    r.live.friends_second();
    r.live.friends_beat();
    assert_eq!(takes(&steam), 0, "the user switched that off");
    assert_ne!(steam.asked()["pads"], true);
    assert!(r.live.shared.set_steam_notices(true));
    r.live.friends_second();
    r.live.friends_beat();
    assert_eq!(takes(&steam), TAKES.len());
    r.live.friends_stop();
    assert_eq!(steam.asked(), Json::Null, "Foyer ends: Steam's are back");
}

#[test]
fn the_guide_button_opens_what_a_message_is_about() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    r.live.focused.set(true);
    steam.says(&r, |_| {});
    assert!(!r.live.notice_followed(), "nothing stands");
    steam.says(&r, |s| {
        s["notes"] = json!([
            { "n": 1, "type": 8, "kind": "message", "at": 5, "who": PAT, "name": "Pat", "text": "of yesterday" },
            { "n": 2, "type": 8, "kind": "message", "at": bridge::now_ms(), "who": ZOE, "name": "Zoe", "text": "where are you?" },
        ]);
    });
    {
        let l = r.live.friends.leads.borrow();
        let l = l.as_ref().expect("it stands");
        assert_eq!((l.0.as_str(), l.1.as_str()), (words::CHAT, ZOE));
    }
    assert!(r.live.notice_followed());
    r.live.friends_gate();
    assert_eq!(r.live.friends.last.borrow().chat.name, "Zoe");
    assert!(!r.live.notice_followed(), "once");
}

/// A chat is open and the user goes to another window: what comes then is not read there, and Steam says it.
#[test]
fn a_chat_that_nobody_looks_at_does_not_count_as_read() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    r.live.focused.set(true);
    steam.says(&r, |_| {});
    r.live.friends_open(&format!("{CHAT}{ZOE}"));
    r.live.friends_gate();
    r.live.friends_beat();
    assert_eq!(steam.asked()["open"], ZOE);
    r.live.focused.set(false);
    r.live.friends_focus();
    let a = steam.asked();
    assert_eq!((&a["open"], &a["takes"]), (&json!(""), &json!([])));
    r.live.focused.set(true);
    r.live.friends_focus();
    assert_eq!(steam.asked()["open"], ZOE);
}

/// NXE has no list of notices: many messages at once are one of each friend, the newest, and nobody's is left out.
#[test]
fn many_messages_at_once_are_one_of_each_friend() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    r.live.focused.set(true);
    steam.says(&r, |_| {});
    let note = |n: u64, who: String, text: &str| json!({ "n": n, "type": 8, "kind": "message", "at": bridge::now_ms(), "who": who, "name": format!("F{who}"), "text": text });
    let mut l: Vec<Json> = (1..=7)
        .map(|n| note(n, format!("9000000000000010{n}"), "one"))
        .collect();
    l.push(note(8, "90000000000000107".into(), "two"));
    steam.says(&r, |s| s["notes"] = json!(l));
    let mut seen = vec![];
    for _ in 0..7 {
        let l = forms::items_of(&r.get("Toasts", "items"));
        seen.push(text(&field(&l[0], "text")));
        r.live.notices.until.set(None);
        r.live.notice_next();
    }
    assert_eq!(seen.len(), 7);
    assert!(
        seen[0].contains("F90000000000000101") && seen[6].contains("two"),
        "{seen:?}"
    );
    let all: std::collections::BTreeSet<_> = seen.iter().collect();
    assert_eq!(all.len(), 7, "{seen:?}");
}

#[test]
fn a_user_who_wants_no_friends_has_none() {
    let r = rig_on("_golden-api160");
    let mut steam = Addon::new(&r);
    assert!(r.live.shared.set_steam_friends(false));
    r.live.focused.set(true);
    steam.says(&r, |_| {});
    assert_eq!(r.get("Friends", "available"), b(false));
    assert!(r.live.friends_brief().is_none());
    assert!(r.live.friends_items().is_empty());
    r.live.friends_open("");
    assert_eq!(word(&r, "place"), "");
    // the pop-ups are a switch of their own, and lead nowhere then
    steam.says(&r, |s| {
        s["notes"] = json!([{ "n": 1, "type": 8, "kind": "message", "at": bridge::now_ms(),
            "who": ZOE, "name": "Zoe", "text": "hi" }]);
    });
    assert!(!r.live.notice_followed());
}

/// Pat is in Portal 2 and can be joined; with the game 1 of the library, which Steam knows as `appid`.
fn rig_to_join(appid: u32) -> (Rig, Addon) {
    let r = rig_on("_golden-api163");
    let mut g = crate::live::unlocks::tests::game(1, 0, false, false);
    (g.runner, g.appid) = ("steam".into(), appid.to_string());
    *r.live.rows.borrow_mut() = vec![g].into();
    let v = r
        .live
        .made("game", &[("key", s("1")), ("name", s("Portal 2"))]);
    r.live.values.borrow_mut().insert("1".into(), v);
    let mut steam = Addon::new(&r);
    steam.says(&r, |s| {
        s["friends"][2]["join"] = json!(true);
        s["asked"] = json!([]);
    });
    r.live.friends_open("");
    r.live.friends_gate();
    (r, steam)
}

fn orders(a: &Addon) -> Vec<Json> {
    a.asked()["cmds"].as_array().cloned().unwrap_or_default()
}

/// The add-on did it, or says why not.
fn answers(r: &Rig, steam: &mut Addon, why: &str) {
    let n = orders(steam).last().expect("an order")["n"].clone();
    steam.says(r, |s| {
        s["acks"] = json!([{ "n": n, "ok": why.is_empty(), "why": why }])
    });
}

fn toasts(r: &Rig) -> Vec<(String, String)> {
    let Value::Model(m) = r.get("Toasts", "items") else {
        return vec![];
    };
    slint::Model::iter(&m)
        .map(|t| (text(&field(&t, "text")), text(&field(&t, "kind"))))
        .collect()
}

#[test]
fn a_game_of_the_library_is_joined_from_its_start_page() {
    let (r, mut steam) = rig_to_join(620);
    r.live.friends_key("tertiary");
    let page = |k: &str| field(&r.get("Session", "splash"), k);
    assert_eq!((page("active"), page("key")), (b(true), s("1")));
    let o = orders(&steam);
    assert_eq!(o.len(), 1);
    assert_eq!((&o[0]["do"], &o[0]["who"]), (&json!("join"), &json!(PAT)));
    let ended = || r.live.launching.borrow().as_ref().map(|l| l.lutris_ended);
    assert_eq!(ended(), Some(false));
    answers(&r, &mut steam, "");
    assert_eq!(ended(), Some(true), "Steam has it, the game may come");
    assert_eq!(page("failed"), b(false));
    assert!(toasts(&r).is_empty(), "the page says enough");
    assert!(orders(&steam).is_empty(), "and once");
}

#[test]
fn a_join_that_steam_refuses_is_said_on_the_start_page() {
    let (r, mut steam) = rig_to_join(620);
    r.live.friends_key("tertiary");
    answers(&r, &mut steam, "not-installed");
    let page = r.get("Session", "splash");
    assert_eq!(field(&page, "failed"), b(true));
    assert_eq!(
        text(&field(&page, "message")),
        "You could not join. The game is not installed on this PC. Press B to go back."
    );
    // the next start of the game is one like any other
    r.live.call_off();
    r.live.launch("1");
    assert!(r.live.launching.borrow().is_some());
    assert!(orders(&steam).is_empty());
}

#[test]
fn a_join_that_was_called_off_ends_with_steams_answer() {
    let (r, mut steam) = rig_to_join(620);
    r.live.friends_key("tertiary");
    r.live.call_off();
    assert!(r.live.launching.borrow().is_none());
    assert!(r.live.is_called_off("1"), "it may still come");
    answers(&r, &mut steam, "refused");
    assert!(toasts(&r).is_empty(), "nobody waits for it any more");
    assert_eq!(field(&r.get("Session", "splash"), "active"), b(false));
}

#[test]
fn what_the_library_has_not_is_steams_alone() {
    let (r, mut steam) = rig_to_join(400);
    r.live.friends_key("tertiary");
    assert!(r.live.launching.borrow().is_none());
    assert_eq!(orders(&steam)[0]["do"], "join");
    assert_eq!(
        toasts(&r)[0],
        (
            "Steam takes you to Pat: Portal 2.".into(),
            "friend".to_string()
        )
    );
    answers(&r, &mut steam, "not-open");
    assert!(
        toasts(&r).iter().any(|t| t.1 == "error"),
        "{:?}",
        toasts(&r)
    );

    // so is a game on the friend's PC, also one of the library
    let (r, mut steam) = rig_to_join(620);
    steam.says(&r, |s| {
        s["invites"] =
            json!([{ "id": PAT, "app": 620, "game": "Portal 2", "at": 5, "stream": true }]);
    });
    r.live.friends_key("tertiary");
    assert!(r.live.launching.borrow().is_none());
    assert_eq!(toasts(&r)[0].0, "Steam connects you with Pat.");
}

#[test]
fn a_friend_is_asked_into_the_game_that_runs() {
    let (r, mut steam) = rig_to_join(620);
    let play = json!({ "app": 620, "game": "Portal 2", "invite": true, "stream": true });
    steam.says(&r, |s| s["play"] = play);
    r.live.friends_key("secondary");
    assert_eq!(r.get("Friends", "asking"), b(true));
    assert_eq!(
        (word(&r, "ask-title"), word(&r, "ask-text")),
        ("Play with Pat".into(), "Portal 2".into())
    );
    {
        let l = r.live.friends.last.borrow();
        let ids: Vec<_> = l.ask_rows.iter().map(|c| c.id.as_str()).collect();
        assert_eq!((ids, l.ask_cursor), (vec!["invite", "stream"], 0));
        assert!(l.ask_rows.iter().all(|c| c.enabled && !c.detail.is_empty()));
    }
    r.live.friends_act("way:1");
    assert_eq!(r.get("Friends", "asking"), b(false));
    let o = orders(&steam);
    assert_eq!(
        (&o[0]["do"], &o[0]["who"], &o[0]["text"]),
        (&json!("stream"), &json!(PAT), &json!("620"))
    );
    answers(&r, &mut steam, "");
    steam.says(&r, |s| {
        s["asked"] = json!([{ "id": PAT, "how": "stream", "at": 5, "in": false }])
    });
    assert_eq!(
        toasts(&r)[0],
        ("Pat was asked to play along.".into(), "friend".to_string())
    );
    assert_eq!(
        r.live.friends.last.borrow().items[0].asked,
        "Asked to play along"
    );

    // the same from the menu of the friend
    assert!(r.live.friends_menu(PAT));
    assert!(r.live.friends_invoke("friend.unstream", PAT));
    assert_eq!(orders(&steam)[0]["do"], "unstream");
}

#[test]
fn a_game_a_friend_plays_along_in_is_not_paused() {
    use lco_core::game_halt::Mode;
    let (r, mut steam) = rig_to_join(620);
    r.live.focused.set(true);
    let along = |on: bool| json!([{ "id": PAT, "how": "stream", "at": 5, "in": on }]);
    steam.says(&r, |s| s["asked"] = along(false));
    assert_eq!(r.live.halt_mode(), Mode::Pause, "asked, and not there yet");
    steam.says(&r, |s| s["asked"] = along(true));
    assert_eq!(r.live.halt_mode(), Mode::Keep);
    steam.says(&r, |s| s["asked"] = json!([]));
    assert_eq!(r.live.halt_mode(), Mode::Pause);

    // in the game, and the user wants no notices of Steam: it is known all the same
    assert!(r.live.shared.set_steam_notices(false));
    r.live.friends_leave();
    r.live.friends_gate();
    *r.live.running.borrow_mut() = vec![lco_core::tracker::RunningGame {
        uuid: "u".into(),
        game_id: Some(1),
        name: "Portal 2".into(),
        wrapper_pid: 0,
        pids: vec![],
        starts: Default::default(),
        can_stop: true,
        steam_appid: Some(620),
        steam: None,
        window_pids: vec![],
    }];
    r.live.focused.set(false);
    steam.says(&r, |s| s["asked"] = along(true));
    assert_eq!(steam.asked()["takes"], json!([]), "only listening");
    assert_eq!(r.live.halt_mode(), Mode::Keep);
    r.live.running.borrow_mut().clear();
    r.live.friends_second();
    assert_eq!(steam.asked(), Json::Null, "and nothing without a game");
}

/// The guide over a game hands it to the console, which starts the other game.
#[test]
fn a_join_from_over_a_game_is_the_consoles() {
    use crate::live::overlay::{Do, dispatch};
    use lco_core::guide::GuideRequest;
    let join = || Some(GuideRequest::JoinFriend { who: PAT.into() });
    for (code, raise) in [(10, true), (12, false)] {
        let o = dispatch(Some(code), join());
        assert_eq!((o.raise, o.act), (raise, Some(Do::Join(PAT.into()))));
    }
    let (r, steam) = rig_to_join(620);
    r.live.friends_join_who(PAT);
    assert_eq!(orders(&steam)[0]["who"], PAT);
    assert!(r.live.launching.borrow().is_some());
}
