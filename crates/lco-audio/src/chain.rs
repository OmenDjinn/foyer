//! Where sound comes from (spec 3.5), your files first at each level.
//!
//! Music for a route: `user-assets/<theme-id>/music/<route>/`, the theme's `[audio.music]` entry for the
//! route, `user-assets/<theme-id>/music/`, the theme's `default` entry, else silence. A level that is
//! missing, empty or not audio is skipped (the order is batocera's folder fallback, `AudioManager.cpp`
//! `playRandomMusic` 264-282, MIT, with the user's folder first at each level).
//!
//! A UI slot: `user-assets/<theme-id>/sounds/<slot>.ogg` or `.wav`, the theme's `[sounds]`, each parent's
//! `[sounds]`, the theme's `ui_synth` preset, else silence.
//!
//! All of this reads the disk, which can sleep or be on a network, so it runs on the engine thread: the UI
//! thread hands over a [`ThemeAudio`] and then names only slots and routes. A thread that called
//! [`ban_lookups_here`] (the app's UI thread) fails a debug assertion when it looks for a sound file.

use crate::synth::Preset;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

thread_local! {
    static BANNED: Cell<bool> = const { Cell::new(false) };
}

/// This thread must not look for sound files from now on (checked in debug builds).
pub fn ban_lookups_here() {
    BANNED.set(true);
}

fn looks_at_the_disk() {
    debug_assert!(!BANNED.get(), "a sound file is looked up on the UI thread");
}

/// A music source: one file that loops, or a folder whose songs play shuffled.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// One song, looped.
    File(PathBuf),
    /// A folder of songs, shuffled (only the files directly inside).
    Folder(PathBuf),
}

impl Source {
    /// The path, for the log.
    pub fn path(&self) -> &Path {
        match self {
            Source::File(p) | Source::Folder(p) => p,
        }
    }
}

/// The file extensions music and sounds may have (the formats `probe` accepts).
pub const AUDIO_EXT: [&str; 4] = ["ogg", "mp3", "flac", "wav"];

/// Is this a file name with one of [`AUDIO_EXT`] (any case)?
pub fn is_audio_name(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXT.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// The songs of a folder: audio files directly inside, sorted by name. batocera's `getMusicIn` also
/// walks sub-folders; here it must not, because `user-assets/<id>/music/` holds the route folders.
pub fn songs_in(dir: &Path) -> Vec<PathBuf> {
    looks_at_the_disk();
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && is_audio_name(p))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// A level as a source, or `None` when it is missing, empty or not audio.
pub fn as_source(p: &Path) -> Option<Source> {
    looks_at_the_disk();
    let md = std::fs::metadata(p).ok()?;
    if md.is_dir() {
        (!songs_in(p).is_empty()).then(|| Source::Folder(p.to_path_buf()))
    } else if md.is_file() && is_audio_name(p) {
        Some(Source::File(p.to_path_buf()))
    } else {
        None
    }
}

/// The music settings of one theme.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MusicChain {
    /// `user-assets/<theme-id>` (it need not exist).
    pub user_dir: Option<PathBuf>,
    /// The theme's folder (entries are relative to it).
    pub theme_dir: PathBuf,
    /// `[audio.music]`: a route id, a place on its page (`home/primary`, 1.49) or `default` -> a file or folder of the theme, or
    /// "" for silence there.
    pub entries: BTreeMap<String, String>,
}

impl MusicChain {
    /// The four candidate paths for `route`, in the order they are tried. An entry "" ends them: only the user's own music for
    /// this very route goes before the silence.
    pub fn levels(&self, route: &str) -> Vec<PathBuf> {
        let mut v = vec![];
        let user_music = self.user_dir.as_ref().map(|u| u.join("music"));
        if let Some(u) = &user_music {
            v.push(u.join(route));
        }
        match self.entries.get(route).map(String::as_str) {
            Some("") => return v,
            Some(e) => v.push(self.theme_dir.join(e)),
            None => {}
        }
        if let Some(u) = &user_music {
            v.push(u.clone());
        }
        if route != "default"
            && let Some(e) = self.entries.get("default")
            && !e.is_empty()
        {
            v.push(self.theme_dir.join(e));
        }
        v
    }

    /// What is named for `at` itself, a route or a place on its page: the user's own folder for it, else the theme's entry. `None`:
    /// neither has music.
    pub fn own(&self, at: &str) -> Option<Source> {
        let user = self.user_dir.as_ref().map(|u| u.join("music").join(at));
        let entry = self.entries.get(at).filter(|e| !e.is_empty());
        let entry = entry.map(|e| self.theme_dir.join(e));
        user.into_iter()
            .chain(entry)
            .find_map(|p| as_source(p.as_path()))
    }

    /// The first level that has music, or silence.
    pub fn resolve(&self, route: &str) -> Option<Source> {
        self.levels(route).iter().find_map(|p| as_source(p))
    }
}

/// Where a slot's sound is: a file, or a synthesised preset.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SoundSrc {
    /// A sound file.
    File(PathBuf),
    /// A built-in preset for this slot.
    Synth(Preset, String),
}

/// The sound settings of a theme and its parents.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SoundChain {
    /// `user-assets/<theme-id>` (it need not exist).
    pub user_dir: Option<PathBuf>,
    /// The theme, then each parent: its folder and its `[sounds]` (slot -> file relative to it).
    pub themes: Vec<(PathBuf, BTreeMap<String, String>)>,
    /// The theme's `[audio] ui_synth` (`None` for "none").
    pub synth: Option<Preset>,
}

impl SoundChain {
    /// The sound of `slot`, or silence.
    pub fn resolve(&self, slot: &str) -> Option<SoundSrc> {
        looks_at_the_disk();
        if let Some(u) = &self.user_dir {
            for ext in ["ogg", "wav"] {
                let p = u.join("sounds").join(format!("{slot}.{ext}"));
                if p.is_file() {
                    return Some(SoundSrc::File(p));
                }
            }
        }
        for (dir, map) in &self.themes {
            if let Some(f) = map.get(slot) {
                let p = dir.join(f);
                if p.is_file() {
                    return Some(SoundSrc::File(p));
                }
            }
        }
        self.synth.map(|p| SoundSrc::Synth(p, slot.to_string()))
    }
}

/// The sounds and the music of a theme, as the UI thread hands them to the engine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeAudio {
    /// Its UI sounds.
    pub sounds: SoundChain,
    /// Its music.
    pub music: MusicChain,
    /// `[audio] fade_in_ms`.
    pub fade_in: Option<Duration>,
    /// `[audio] fade_out_ms`.
    pub fade_out: Option<Duration>,
    /// `[audio] duck_to`.
    pub duck_to: Option<f32>,
    /// `[audio] crossfade`.
    pub crossfade: bool,
}
