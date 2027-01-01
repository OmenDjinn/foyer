//! What is new with a game, and how many play it. SPDX-License-Identifier: GPL-3.0-only
use crate::text::{line, lines};
use crate::{Host, No, json};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub key: String,
    pub title: String,
    pub text: String,
    pub at: i64,
    pub source: String,
    pub image: String,
    pub votes: u64,
    pub hot: bool,
}

/// The news of a game, and for how long they count; `None`: they are not worth keeping, what was there before is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct News {
    pub items: Vec<Item>,
    pub ttl_s: Option<i64>,
}

const HOUR: i64 = 3600;
/// what one piece shows of itself
const TEXT: usize = 1800;

/// How many play it now.
pub fn players(host: &dyn Host, id: &str) -> Result<u64, No> {
    let v = json(
        host,
        &format!(
            "https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={id}"
        ),
    )?;
    v["response"]["player_count"].as_u64().ok_or(No::NotFound)
}

fn first_text(v: &Value) -> Option<&str> {
    v.as_array()?.iter().find_map(Value::as_str)
}

fn image(e: &Value, clan: &str, body: &str) -> String {
    if clan.is_empty() || !clan.bytes().all(|c| c.is_ascii_digit()) {
        return String::new();
    }
    let data: Value = e["jsondata"]
        .as_str()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default();
    let ok = |f: &str| {
        !f.is_empty()
            && !f.contains("..")
            && f.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    let named = ["localized_capsule_image", "localized_title_image"]
        .iter()
        .filter_map(|k| first_text(&data[*k]))
        .find(|f| ok(f));
    let f = match named {
        Some(f) => f,
        // the first picture of the text
        None => {
            let mark = format!("{{STEAM_CLAN_IMAGE}}/{clan}/");
            let Some(i) = body.find(&mark) else {
                return String::new();
            };
            let rest = &body[i + mark.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || "._-".contains(c)))
                .unwrap_or(rest.len());
            if !ok(&rest[..end]) {
                return String::new();
            }
            &rest[..end]
        }
    };
    format!("https://clan.akamai.steamstatic.com/images/{clan}/{f}")
}

pub fn events(v: &Value) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for e in v["events"].as_array().into_iter().flatten() {
        let b = &e["announcement_body"];
        let body = b["body"].as_str().unwrap_or("");
        let title = line(
            b["headline"]
                .as_str()
                .filter(|t| !t.is_empty())
                .or(e["event_name"].as_str())
                .unwrap_or(""),
            140,
        );
        let at = b["posttime"]
            .as_i64()
            .or(e["rtime32_start_time"].as_i64())
            .unwrap_or(0);
        let key = e["gid"].as_str().unwrap_or("");
        if title.is_empty() || key.is_empty() || at <= 0 {
            continue;
        }
        out.push(Item {
            key: key.into(),
            title,
            text: lines(body, TEXT),
            at,
            source: match e["event_type"].as_i64() {
                Some(12..=14) => "Update",
                Some(15 | 20 | 21) => "Offer",
                _ => "News",
            }
            .into(),
            image: image(e, b["clanid"].as_str().unwrap_or(""), body),
            votes: e["votes_up"].as_u64().unwrap_or(0),
            hot: false,
        });
    }
    out
}

/// The press, and the makers themselves when the first page gave nothing.
pub fn press(v: &Value, official: bool) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for n in v["appnews"]["newsitems"].as_array().into_iter().flatten() {
        let own = n["feed_type"].as_i64() == Some(1)
            || n["feedname"].as_str() == Some("steam_community_announcements");
        let title = line(n["title"].as_str().unwrap_or(""), 140);
        // the list holds every language, and says of none which it is
        let plain = title.chars().filter(char::is_ascii).count();
        // its weekly list of sales goes to every game on it
        if n["feedname"].as_str() == Some("SteamDB") {
            continue;
        }
        if own != official || title.is_empty() || plain * 10 < title.chars().count() * 9 {
            continue;
        }
        let key = n["gid"].as_str().unwrap_or("");
        let at = n["date"].as_i64().unwrap_or(0);
        if key.is_empty() || at <= 0 {
            continue;
        }
        out.push(Item {
            key: key.into(),
            title,
            text: lines(n["contents"].as_str().unwrap_or(""), TEXT),
            at,
            source: line(n["feedlabel"].as_str().unwrap_or(""), 40),
            ..Item::default()
        });
    }
    out
}

/// Newest first; the one most people voted for is marked.
pub fn arrange(mut v: Vec<Item>) -> Vec<Item> {
    v.sort_by(|a, b| b.at.cmp(&a.at));
    v.dedup_by(|a, b| a.key == b.key || a.title == b.title);
    v.truncate(16);
    let top = v.iter().map(|i| i.votes).max().unwrap_or(0);
    if top >= 10
        && let Some(i) = v.iter_mut().find(|i| i.votes == top)
    {
        i.hot = true;
    }
    v
}

/// What is new of a game on Steam.
pub fn news(host: &dyn Host, id: &str) -> News {
    let ev = json(
        host,
        &format!(
            "https://store.steampowered.com/events/ajaxgetpartnereventspageable/?clan_accountid=0&appid={id}&offset=0&count=10&l=english&origin=https:%2F%2Fstore.steampowered.com"
        ),
    );
    let pr = json(
        host,
        &format!(
            "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={id}&count=25&maxlength=4000"
        ),
    );
    let mut v = ev.as_ref().map(events).unwrap_or_default();
    if let Ok(p) = &pr {
        if v.is_empty() {
            v = press(p, true);
        }
        v.extend(press(p, false).into_iter().take(6));
    }
    let items = arrange(v);
    let lost = |r: &Result<Value, No>| matches!(r, Err(e) if *e != No::NotFound);
    // what came half is asked for again soon
    let ttl_s = match (lost(&ev), lost(&pr)) {
        (true, true) if items.is_empty() => None,
        (false, false) => Some(HOUR),
        _ => Some(300),
    };
    News { items, ttl_s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_keep_their_picture_and_the_top_one_is_hot() {
        let v: Value = serde_json::from_str(
            r#"{"success":1,"events":[
            {"gid":"1","event_name":"Old","event_type":28,"rtime32_start_time":100,"votes_up":9000,
             "jsondata":"{\"localized_capsule_image\":[null,null]}",
             "announcement_body":{"headline":"Old","body":"[h3]Hi[/h3][img]{STEAM_CLAN_IMAGE}/77/abc.png[/img]","clanid":"77"}},
            {"gid":"2","event_name":"Patch","event_type":12,"rtime32_start_time":200,"votes_up":50,
             "jsondata":"{\"localized_capsule_image\":[\"cap.jpg\"]}",
             "announcement_body":{"headline":"Patch 1.17","body":"Fixes","clanid":"77"}},
            {"gid":"3","event_name":"Bad","rtime32_start_time":300,"votes_up":1,
             "jsondata":"{\"localized_capsule_image\":[\"../../x.jpg\"]}",
             "announcement_body":{"headline":"","body":"x","clanid":"7/7"}}]}"#,
        )
        .expect("json");
        let l = arrange(events(&v));
        let t: Vec<&str> = l.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(t, ["Bad", "Patch 1.17", "Old"]);
        assert_eq!(l[0].image, "");
        assert_eq!(
            l[1].image,
            "https://clan.akamai.steamstatic.com/images/77/cap.jpg"
        );
        assert_eq!(
            l[2].image,
            "https://clan.akamai.steamstatic.com/images/77/abc.png"
        );
        assert_eq!(
            (l[1].source.as_str(), l[2].hot, l[1].hot),
            ("Update", true, false)
        );
        assert_eq!(l[2].text, "Hi");
    }
    #[test]
    fn the_press_speaks_english() {
        let v: Value = serde_json::from_str(
            r#"{"appnews":{"newsitems":[
            {"gid":"1","title":"Слух: игра","feedlabel":"X","feed_type":0,"date":9,"contents":"a"},
            {"gid":"4","title":"Top Sellers","feedname":"SteamDB","feedlabel":"SteamDB","feed_type":0,"date":10,"contents":"a"},
            {"gid":"2","title":"A rumour","feedlabel":"PC Gamer","feed_type":0,"date":8,"contents":"<p>a <b>b</b></p>"},
            {"gid":"3","title":"Own","feedlabel":"Community Announcements","feed_type":1,"date":7,"contents":"c"}]}}"#,
        )
        .expect("json");
        let p = press(&v, false);
        assert_eq!(p.len(), 1);
        assert_eq!(
            (p[0].source.as_str(), p[0].text.as_str()),
            ("PC Gamer", "a b")
        );
        assert_eq!(press(&v, true)[0].title, "Own");
    }
}
