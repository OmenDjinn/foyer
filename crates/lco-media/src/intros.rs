//! Startup intros: videos of the user's own, played before the console comes. They lie in one folder, which the user fills: every video
//! file in it is an intro. What the playing needs of each (how long it is, its sound as a plain file) is made once and kept beside them,
//! in `.made`. An intro that an earlier Foyer downloaded there, in a folder of its own, counts as before. Nothing of the user's is
//! changed, moved or deleted here. SPDX-License-Identifier: GPL-3.0-only
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::UNIX_EPOCH;

/// the longest intro, in seconds
pub const LONGEST: f64 = 300.0;
/// the files that count as videos
pub const KINDS: [&str; 7] = ["mp4", "webm", "mkv", "mov", "m4v", "avi", "ogv"];
const MADE: &str = ".made";
const FACTS: &str = "facts.toml";
const SOUND: &str = "sound.wav";

/// An intro that can be played.
#[derive(Clone, Debug, PartialEq)]
pub struct Intro {
    /// the name of its file or folder
    pub id: String,
    pub title: String,
    pub secs: f64,
    pub video: PathBuf,
    /// its sound alone; `None`: it has none
    pub sound: Option<PathBuf>,
}

/// What is known of a video file, and of which state of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Facts {
    bytes: u64,
    changed: u64,
    secs: f64,
    /// a `sound.wav` was made of it
    sound: bool,
    /// why it is not played; empty: it is
    not: String,
}

/// What stands in the folder of an intro that an earlier Foyer downloaded.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Downloaded {
    title: String,
    secs: f64,
    sound: bool,
}

/// A text to be shown: no control or direction characters, one line, at most `most` characters.
fn clean(t: &str, most: usize) -> String {
    let t: String = t
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect();
    let words: Vec<&str> = t.split(' ').filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(most).collect()
}

/// The video files in the folder, by their names.
fn files(root: &Path) -> Vec<(String, PathBuf)> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let (name, path) = (e.file_name().to_str()?.to_string(), e.path());
            let end = path.extension()?.to_str()?.to_ascii_lowercase();
            (!name.starts_with('.') && KINDS.contains(&end.as_str()) && path.is_file())
                .then_some((name, path))
        })
        .collect()
}

/// Its size, and when it was changed last.
fn state(file: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(file).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((m.len(), t.as_secs()))
}

/// What is known of this file as it is now.
fn known(root: &Path, name: &str, file: &Path) -> Option<Facts> {
    let t = std::fs::read_to_string(root.join(MADE).join(name).join(FACTS)).ok()?;
    let f: Facts = toml::from_str(&t).ok()?;
    (state(file)? == (f.bytes, f.changed)).then_some(f)
}

fn title_of(name: &str) -> String {
    let stem = Path::new(name).file_stem().and_then(|s| s.to_str());
    let t = clean(&stem.unwrap_or(name).replace('_', " "), 80);
    if t.is_empty() { name.into() } else { t }
}

fn downloaded(dir: PathBuf, id: String) -> Option<Intro> {
    let fine = (1..=24).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric());
    let video = dir.join("intro.webm");
    if !fine || !video.is_file() {
        return None;
    }
    let t = std::fs::read_to_string(dir.join("intro.toml")).unwrap_or_default();
    let d: Downloaded = toml::from_str(&t).unwrap_or_default();
    let title = clean(&d.title, 80);
    Some(Intro {
        title: if title.is_empty() { id.clone() } else { title },
        id,
        // (not written down: it may be as long as any)
        secs: if d.secs > 0.0 { d.secs } else { LONGEST },
        video,
        sound: Some(dir.join(SOUND)).filter(|p| d.sound && p.is_file()),
    })
}

/// The intros that can be played, by title. A file that [`look`] has not seen yet is not among them.
pub fn installed(root: &Path) -> Vec<Intro> {
    let own = files(root).into_iter().filter_map(|(name, video)| {
        let f = known(root, &name, &video).filter(|f| f.not.is_empty())?;
        let sound = root.join(MADE).join(&name).join(SOUND);
        Some(Intro {
            title: title_of(&name),
            id: name,
            secs: f.secs,
            video,
            sound: Some(sound).filter(|p| f.sound && p.is_file()),
        })
    });
    let dirs = std::fs::read_dir(root).into_iter().flatten().flatten();
    let old = dirs.filter_map(|e| {
        (e.file_type().ok()?.is_dir())
            .then(|| downloaded(e.path(), e.file_name().to_str()?.into()))?
    });
    let mut l: Vec<Intro> = own.chain(old).collect();
    l.sort_by_cached_key(|i| (i.title.to_lowercase(), i.id.clone()));
    l
}

/// The video files in the folder that cannot be an intro, each with the reason.
pub fn refused(root: &Path) -> Vec<(String, String)> {
    let mut l: Vec<(String, String)> = files(root)
        .into_iter()
        .filter_map(|(name, file)| {
            let f = known(root, &name, &file).filter(|f| !f.not.is_empty())?;
            Some((clean(&name, 80), f.not))
        })
        .collect();
    l.sort();
    l
}

/// Looks at the files that are new or have changed, and makes what the playing needs of them; what was made of files that are gone goes.
/// It may take a few seconds: not for the thread that draws. True: something is different from before.
pub fn look(root: &Path) -> bool {
    let l = files(root);
    let mut other = false;
    for (name, file) in &l {
        if known(root, name, file).is_some() {
            continue;
        }
        if let Err(e) = make(root, name, file) {
            tracing::warn!("the intro {name}: {e}");
            continue;
        }
        other = true;
    }
    let made = std::fs::read_dir(root.join(MADE)).into_iter().flatten();
    for e in made.flatten() {
        if !l.iter().any(|x| e.file_name() == *x.0) {
            other |= std::fs::remove_dir_all(e.path()).is_ok();
        }
    }
    other
}

fn make(root: &Path, name: &str, file: &Path) -> Result<(), String> {
    let (bytes, changed) = state(file).ok_or("it is gone")?;
    let dir = root.join(MADE).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut f = Facts {
        bytes,
        changed,
        ..Facts::default()
    };
    match probe(file) {
        None => f.not = "It cannot be read as a video.".into(),
        Some((secs, _)) if secs > LONGEST => f.not = "It is longer than five minutes.".into(),
        Some((secs, audio)) => {
            f.secs = (secs * 10.0).round() / 10.0;
            f.sound = audio && sound_of(file, &dir.join(SOUND));
        }
    }
    let t = toml::to_string(&f).map_err(|e| e.to_string())?;
    let part = dir.join("facts.part");
    std::fs::write(&part, t)
        .and_then(|()| std::fs::rename(&part, dir.join(FACTS)))
        .map_err(|e| e.to_string())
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
    let o = lco_base::parts::video("ffprobe")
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
    lco_base::parts::video("ffmpeg")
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

#[cfg(test)]
#[path = "intros_tests.rs"]
mod tests;
