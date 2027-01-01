//! The catalogue of startup intros of steamdeckrepo.com, the one the Decky plugin "Animation Changer" uses. What comes from there is
//! checked, and only the addresses of its own file server are named. SPDX-License-Identifier: GPL-3.0-only
use crate::{Ask, Host, No, Shelf};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// all intros at once, about 8 MB; no account, no key
const LIST: &str = "https://steamdeckrepo.com/api/posts/all";

/// One intro of the catalogue, as far as it is believed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    pub title: String,
    pub by: String,
    pub video: String,
    /// empty: it has none
    pub picture: String,
    /// its page on the site; empty: none
    pub page: String,
    pub secs: u32,
    pub likes: u64,
    pub downloads: u64,
    /// "2022-10-08"
    pub made: String,
}

/// A short name of letters and digits: the only kind that becomes a folder.
pub fn id_ok(id: &str) -> bool {
    (1..=24).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric())
}

/// `base` and then a file name of letters and digits with one of `ends`.
fn address(v: &Value, base: &str, ends: &[&str]) -> Option<String> {
    let u = v.as_str()?;
    let name = u.strip_prefix(base)?;
    let (stem, end) = name.rsplit_once('.')?;
    let fine = (1..=96).contains(&stem.len())
        && stem.bytes().all(|c| c.is_ascii_alphanumeric())
        && ends.contains(&end);
    fine.then(|| u.to_string())
}

/// A text to be shown: no control or direction characters, one line, at most `most` characters.
pub fn clean(t: &str, most: usize) -> String {
    let t: String = t
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect();
    let t = t
        .split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    t.chars().take(most).collect()
}

fn post_of(v: &Value, at: &Shelf) -> Option<Post> {
    if v.get("type")?.as_str()? != "boot_video" {
        return None;
    }
    let id = v.get("id")?.as_str()?;
    if !id_ok(id) {
        return None;
    }
    let video = address(v.get("video")?, &at.videos, &["webm"])?;
    let picture = v
        .get("thumbnail")
        .and_then(|p| address(p, &at.pictures, &["png", "jpg", "jpeg", "webp"]))
        .unwrap_or_default();
    let title = clean(v.get("title")?.as_str()?, 80);
    if title.is_empty() {
        return None;
    }
    let by = v
        .get("user")
        .and_then(|u| u.get("steam_name"))
        .and_then(Value::as_str)
        .map(|t| clean(t, 40))
        .unwrap_or_default();
    let page = v
        .get("slug")
        .and_then(Value::as_str)
        .filter(|s| {
            (1..=160).contains(&s.len())
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        .map(|s| format!("{}{s}", at.pages))
        .unwrap_or_default();
    let count = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let made = v
        .get("created_at")
        .and_then(Value::as_str)
        .and_then(|d| d.get(..10))
        .filter(|d| d.bytes().all(|c| c.is_ascii_digit() || c == b'-'))
        .unwrap_or_default()
        .to_string();
    Some(Post {
        id: id.into(),
        title,
        by,
        video,
        picture,
        page,
        secs: count("video_duration").min(3600) as u32,
        likes: count("likes"),
        downloads: count("downloads"),
        made,
    })
}

/// The startup intros of the site's list; those of waking up from sleep and everything not as expected are left out.
pub fn parse(b: &[u8], at: &Shelf) -> Result<Vec<Post>, String> {
    let v: Value = serde_json::from_slice(b).map_err(|e| format!("not the expected list: {e}"))?;
    let posts = v
        .get("posts")
        .and_then(Value::as_array)
        .ok_or("not the expected list: no posts")?;
    let mut l: Vec<Post> = posts.iter().filter_map(|p| post_of(p, at)).collect();
    l.sort_by(|a, b| a.id.cmp(&b.id));
    l.dedup_by(|a, b| a.id == b.id);
    Ok(l)
}

/// The intros of the site now.
pub fn catalogue(host: &dyn Host, at: &Shelf) -> Result<Vec<Post>, No> {
    let ask = Ask {
        large: true,
        ..Ask::page(LIST)
    };
    parse(host.send(&ask)?.as_bytes(), at).map_err(No::Other)
}

/// Is what it names on the site's own file server?
pub fn from_there(p: &Post, at: &Shelf) -> bool {
    let is = |u: &str, base, ends: &[&str]| address(&Value::from(u), base, ends).is_some();
    id_ok(&p.id)
        && is(&p.video, &at.videos, &["webm"])
        && (p.picture.is_empty() || is(&p.picture, &at.pictures, &["png", "jpg", "jpeg", "webp"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn post(id: &str, kind: &str) -> Value {
        json!({"id": id, "slug": format!("{id}-a-title"), "title": format!("Intro {id}"), "type": kind,
            "user": {"steam_name": "Maker"}, "video": format!("https://cdn.steamdeckrepo.com/videos/abc{id}.webm"),
            "thumbnail": format!("https://cdn.steamdeckrepo.com/thumbnails/p{id}.png"), "video_duration": 9, "likes": 3, "downloads": 40,
            "created_at": "2022-10-08T09:51:04.000000Z"})
    }

    #[test]
    fn only_startup_intros_of_its_own_server() {
        let at = &crate::Set::built_in().intros;
        let mut bad_video = post("B1", "boot_video");
        bad_video["video"] = json!("https://evil.example/x.webm");
        let mut up = post("B2", "boot_video");
        up["video"] = json!(format!("https://cdn.steamdeckrepo.com/videos/../../x.webm"));
        let mut odd_id = post("x", "boot_video");
        odd_id["id"] = json!("../etc");
        let mut no_pic = post("B3", "boot_video");
        no_pic["thumbnail"] = json!("http://cdn.steamdeckrepo.com/thumbnails/a.png");
        let mut loud = post("B4", "boot_video");
        loud["title"] = json!("  A\u{202e}gnol \n\t title\u{0007} ");
        let list = json!({"posts": [post("A1", "boot_video"), post("S1", "suspend_video"), bad_video, up, odd_id, no_pic, loud,
            post("A1", "boot_video"), {"id": 5}], "last_cached_at": "x"});
        let l = parse(list.to_string().as_bytes(), at).expect("a list");
        let ids: Vec<&str> = l.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["A1", "B3", "B4"]);
        assert_eq!(
            l[0].page,
            format!("https://steamdeckrepo.com/post/A1-a-title")
        );
        assert_eq!(
            (l[0].secs, l[0].downloads, l[0].made.as_str()),
            (9, 40, "2022-10-08")
        );
        assert_eq!(l[1].picture, "");
        assert_eq!(l[2].title, "Agnol title");
        assert!(parse(b"[1, 2]", at).is_err());
        assert!(parse(b"not json", at).is_err());
    }
}
