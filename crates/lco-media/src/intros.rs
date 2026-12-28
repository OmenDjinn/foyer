//! Startup intros from the catalogue of steamdeckrepo.com, the one the Decky plugin "Animation Changer" uses: its list, its
//! pictures, and an intro taken in to be played when the console starts. What comes from there is checked before it is kept,
//! and only the addresses of its own file server are followed. SPDX-License-Identifier: GPL-3.0-only
use crate::facts::net::Net;
use lco_ext::media;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// all intros at once, about 8 MB; no account, no key
pub const LIST: &str = "https://steamdeckrepo.com/api/posts/all";
const VIDEOS: &str = "https://cdn.steamdeckrepo.com/videos/";
const PICTURES: &str = "https://cdn.steamdeckrepo.com/thumbnails/";
const PAGES: &str = "https://steamdeckrepo.com/post/";
const LIST_MAX: usize = 32 << 20;
/// the largest intro taken in
pub const VIDEO_MAX: usize = 64 << 20;
const PICTURE_MAX: usize = 8 << 20;
/// the longest intro taken in, in seconds
pub const LONGEST: f64 = 300.0;
/// the list is asked for again after this long
const FRESH: Duration = Duration::from_secs(24 * 3600);
const KEPT: &str = "catalogue.json";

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

/// An intro on this computer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Intro {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub secs: f64,
    /// a `sound.wav` was made of it
    #[serde(default)]
    pub sound: bool,
    #[serde(skip)]
    pub dir: PathBuf,
}

impl Intro {
    pub fn video(&self) -> PathBuf {
        self.dir.join("intro.webm")
    }
    pub fn sound_file(&self) -> Option<PathBuf> {
        let p = self.dir.join("sound.wav");
        (self.sound && p.is_file()).then_some(p)
    }
    pub fn picture(&self) -> Option<PathBuf> {
        ["png", "jpg", "webp"]
            .iter()
            .map(|e| self.dir.join(format!("picture.{e}")))
            .find(|p| p.is_file())
    }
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

fn post_of(v: &Value) -> Option<Post> {
    if v.get("type")?.as_str()? != "boot_video" {
        return None;
    }
    let id = v.get("id")?.as_str()?;
    if !id_ok(id) {
        return None;
    }
    let video = address(v.get("video")?, VIDEOS, &["webm"])?;
    let picture = v
        .get("thumbnail")
        .and_then(|p| address(p, PICTURES, &["png", "jpg", "jpeg", "webp"]))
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
        .map(|s| format!("{PAGES}{s}"))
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
pub fn parse(b: &[u8]) -> Result<Vec<Post>, String> {
    let v: Value = serde_json::from_slice(b).map_err(|e| format!("not the expected list: {e}"))?;
    let posts = v
        .get("posts")
        .and_then(Value::as_array)
        .ok_or("not the expected list: no posts")?;
    let mut l: Vec<Post> = posts.iter().filter_map(post_of).collect();
    l.sort_by(|a, b| a.id.cmp(&b.id));
    l.dedup_by(|a, b| a.id == b.id);
    Ok(l)
}

fn write_atomic(to: &Path, b: &[u8]) -> Result<(), String> {
    let part = to.with_extension("part");
    std::fs::write(&part, b)
        .and_then(|()| std::fs::rename(&part, to))
        .map_err(|e| e.to_string())
}

/// The list kept in `dir`; asked for again when it is a day old and `net` is given. What was kept stands in while the site
/// cannot be reached.
pub fn catalogue(dir: &Path, net: Option<&Net>) -> Result<Vec<Post>, String> {
    let file = dir.join(KEPT);
    let kept = || -> Option<Vec<Post>> {
        let t = std::fs::read(&file).ok()?;
        serde_json::from_slice::<Vec<Post>>(&t).ok().map(|l| {
            // it is checked as if it came from the site
            l.into_iter()
                .filter(|p| {
                    id_ok(&p.id)
                        && address(&Value::from(p.video.as_str()), VIDEOS, &["webm"]).is_some()
                })
                .collect()
        })
    };
    let age = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok());
    let Some(net) = net.filter(|_| age.is_none_or(|a| a > FRESH)) else {
        return kept().ok_or_else(|| "the list is not here yet".into());
    };
    let got = net
        .bytes(LIST, LIST_MAX)
        .map_err(|e| format!("{e:?}"))
        .and_then(|b| parse(&b));
    match got {
        Ok(l) => {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let t = serde_json::to_vec(&l).map_err(|e| e.to_string())?;
            write_atomic(&file, &t)?;
            Ok(l)
        }
        Err(e) => kept().ok_or(e),
    }
}

/// "popular": most taken first; "liked": most liked; "new": newest; anything else: as it is.
pub fn sort(l: &mut [Post], by: &str) {
    match by {
        "popular" => l.sort_by(|a, b| b.downloads.cmp(&a.downloads).then(a.id.cmp(&b.id))),
        "liked" => l.sort_by(|a, b| b.likes.cmp(&a.likes).then(a.id.cmp(&b.id))),
        "new" => l.sort_by(|a, b| b.made.cmp(&a.made).then(a.id.cmp(&b.id))),
        _ => {}
    }
}

/// Those whose name or maker has all the words of `q`.
pub fn find<'a>(l: &'a [Post], q: &str) -> Vec<&'a Post> {
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    l.iter()
        .filter(|p| {
            let t = format!("{} {}", p.title, p.by).to_lowercase();
            words.iter().all(|w| t.contains(w.as_str()))
        })
        .collect()
}

/// The intros taken in, by name.
pub fn installed(root: &Path) -> Vec<Intro> {
    let mut l: Vec<Intro> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_str()?.to_string();
            if !id_ok(&id) || !e.file_type().ok()?.is_dir() {
                return None;
            }
            let dir = e.path();
            if !dir.join("intro.webm").is_file() {
                return None;
            }
            let t = std::fs::read_to_string(dir.join("intro.toml")).unwrap_or_default();
            let mut i = toml::from_str::<Intro>(&t).unwrap_or_else(|_| Intro {
                id: id.clone(),
                title: id.clone(),
                by: String::new(),
                page: String::new(),
                secs: 0.0,
                sound: false,
                dir: PathBuf::new(),
            });
            i.id = id;
            i.title = clean(&i.title, 80);
            i.by = clean(&i.by, 40);
            i.dir = dir;
            Some(i)
        })
        .collect();
    l.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    l
}

pub fn remove(root: &Path, id: &str) -> Result<(), String> {
    if !id_ok(id) {
        return Err("not an intro".into());
    }
    let d = root.join(id);
    if !d.join("intro.webm").is_file() {
        return Err("not an intro".into());
    }
    std::fs::remove_dir_all(d).map_err(|e| e.to_string())
}

/// The intro to play: "one" is `chosen` (or the first one when it is gone), "shuffle" any of them, anything else none.
pub fn pick<'a>(l: &'a [Intro], mode: &str, chosen: &str, seed: u64) -> Option<&'a Intro> {
    match mode {
        "one" => l.iter().find(|i| i.id == chosen).or(l.first()),
        "shuffle" if !l.is_empty() => l.get((seed % l.len() as u64) as usize),
        _ => None,
    }
}

/// What ffprobe says of a file: its length and whether it has sound. `None`: it has no picture or is not read.
fn probe(file: &Path) -> Option<(f64, bool)> {
    let o = Command::new("ffprobe")
        .args(["-v", "error", "-protocol_whitelist", "file"])
        .args([
            "-show_entries",
            "format=duration:stream=codec_type",
            "-of",
            "json",
        ])
        .arg(file)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let v: Value = serde_json::from_slice(&o.stdout).ok()?;
    let kinds: Vec<&str> = v
        .get("streams")?
        .as_array()?
        .iter()
        .filter_map(|s| s.get("codec_type")?.as_str())
        .collect();
    let secs: f64 = v.get("format")?.get("duration")?.as_str()?.parse().ok()?;
    (kinds.contains(&"video") && secs.is_finite() && secs > 0.0)
        .then_some((secs, kinds.contains(&"audio")))
}

/// Its sound as a plain file the music player reads, with a little silence after it: the player begins it again at its end.
fn sound_of(video: &Path, to: &Path) -> bool {
    Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(video)
        .args([
            "-vn",
            "-sn",
            "-dn",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-af",
            "apad=pad_dur=2",
        ])
        .args(["-c:a", "pcm_s16le", "-f", "wav"])
        .arg(to)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Takes an intro in: its video into a folder of its own, checked, with its sound and picture beside it. Nothing of it is in
/// `root` until all of it is there.
pub fn take(root: &Path, net: &Net, p: &Post) -> Result<Intro, String> {
    if !id_ok(&p.id) || address(&Value::from(p.video.as_str()), VIDEOS, &["webm"]).is_none() {
        return Err("not an intro of the catalogue".into());
    }
    let to = root.join(&p.id);
    if to.join("intro.webm").is_file() {
        return installed(root)
            .into_iter()
            .find(|i| i.id == p.id)
            .ok_or_else(|| "it is there but cannot be read".into());
    }
    let b = net
        .bytes(&p.video, VIDEO_MAX)
        .map_err(|e| format!("{e:?}"))?;
    if media::sniff(&b).map(|s| s.1) != Some("webm") {
        return Err("it is not a webm video".into());
    }
    media::probe_webm(&b)?;
    let part = root.join(format!(".part-{}", p.id));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let made = (|| -> Result<Intro, String> {
        let video = part.join("intro.webm");
        std::fs::write(&video, &b).map_err(|e| e.to_string())?;
        let (secs, audio) = probe(&video).ok_or("the video cannot be read (is ffmpeg there?)")?;
        if secs > LONGEST {
            return Err("it is longer than five minutes".into());
        }
        let sound = audio && sound_of(&video, &part.join("sound.wav"));
        if !p.picture.is_empty()
            && let Ok(b) = net.bytes(&p.picture, PICTURE_MAX)
            && let Ok(c) = media::validate("screenshot", &b)
        {
            let _ = std::fs::write(part.join(format!("picture.{}", c.1)), &b);
        }
        let i = Intro {
            id: p.id.clone(),
            title: p.title.clone(),
            by: p.by.clone(),
            page: p.page.clone(),
            secs: (secs * 10.0).round() / 10.0,
            sound,
            dir: to.clone(),
        };
        let t = toml::to_string(&i).map_err(|e| e.to_string())?;
        std::fs::write(part.join("intro.toml"), t).map_err(|e| e.to_string())?;
        Ok(i)
    })();
    let made = made.and_then(|i| {
        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
        Ok(i)
    });
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    }
    made
}

/// Folders of intros that were cut off while they were taken in.
pub fn tidy(root: &Path) {
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if e.file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(".part-"))
        {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
#[path = "intros_tests.rs"]
mod tests;
