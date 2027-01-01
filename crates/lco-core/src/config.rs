//! The console's own config: `~/.config/lutris-console/config.toml` (our directory,
//! never Lutris's).

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// User settings. Every field has a default so a missing file is fine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Output (monitor) name such as `DP-2`. Empty = default fullscreen on the primary.
    pub output: String,
    /// Path of the lutris executable. Empty = PATH, then `~/.local/bin/lutris`, then `/usr/bin/lutris`.
    pub lutris_bin: String,
    /// Token preset: `dracula` or `classic`.
    pub preset: String,
    /// Renderer: `skia`, `femtovg` or `skia-software`. Empty = skia.
    pub renderer: String,
    /// Button glyph family: `auto` (default, from the pad), `xbox`, `playstation` or `nintendo`.
    pub glyphs: String,
    /// Show hidden games in Home and Library.
    pub show_hidden: bool,
    /// Library sort: `name` (default), `last_played` or `playtime`. See [`crate::sort::SortMode`].
    pub library_sort: String,
    /// Bring the console to the front when a game ends.
    pub take_focus: bool,
    /// Delete the Lutris category links (favourite, hidden, user categories) a game inherits when
    /// Lutris gives its id to another game (r6-SE-3). Off: the console keeps the new game's key
    /// but never touches Lutris's categories. Off by default: the console deletes rows in Lutris's
    /// database only after the user turned this on (r2 final).
    pub clean_stale_categories: bool,
    /// The Python that runs the Lutris options helper of Properties (phase 4 spec 4.4): the one
    /// Lutris runs under. Empty = `/usr/bin/python3`.
    pub lutris_python: String,
    /// UI sounds on: the app's own slots (open, close, accept, back, launch, favourite, toast, error)
    /// and the theme's move and scroll (phase 6a, spec 3.5).
    pub ui_sounds: bool,
    /// UI sound volume, 0 to 100; the gain is 10^((v - 100) / 40), 0 silent (85: 0.42).
    pub ui_sound_volume: u32,
    /// Theme music on.
    pub music: bool,
    /// Music volume, 0 to 100, on the same curve (80: 0.32).
    pub music_volume: u32,
    /// The music of the game in front plays in place of the theme's: `off`, `own` (only the user's
    /// files in `my-files/music/games`, the default) or `online` (also looked for on the internet).
    pub game_themes: String,
    /// When a new song of the music player (Spotify) is said: `always` (default), `free` (while no
    /// game runs) or `never`.
    pub song_notice: String,
    /// Details, pictures and news of games are fetched from the internet (off: what is already on
    /// this computer is shown).
    pub online_details: bool,
    /// Trailers play where a theme shows them.
    pub trailers: bool,
    /// Trailers of games Steam does not have may come from the Xbox store (only with `online_details`).
    pub xbox_trailers: bool,
    /// Seconds without input before `Motion.idle` turns on (15 to 600; no Settings row).
    pub idle_after_s: u32,
    /// The pad button or combo that opens the in-game overlay (tap) or brings the console to the
    /// front (hold), `+`-separated names of [`crate::pad_combo::PadButton`]: `guide` (default),
    /// `back+start`, ...
    pub overlay_buttons: String,
    /// What the overlay button does in a game: `menu` (default; a tap opens the overlay, holding it
    /// brings the console to the front) or `home` (the other way round). With the overlay off both
    /// bring the console to the front.
    pub home_button: String,
    /// The theme's Welcome channel (its text cards) is shown. The last of its cards turns it off;
    /// the NXE look turns it on again in Settings, Customization, Dashboard.
    pub welcome: bool,
    /// What happens to a running game while the guide (overlay) or the console is in front of it:
    /// `pause` (default), `mute` or `keep` (see [`crate::game_halt::Mode`]).
    pub game_while_away: String,
    /// The same for single games, by the game's name: `pause`, `mute` or `keep`. A game that is
    /// not named follows `game_while_away`. (Some games never wake up after a pause.)
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub game_while_away_for: std::collections::BTreeMap<String, String>,
    /// Share (Theme API 1.25): the recorder keeps the last minutes of a running game. Off until somebody asks for it.
    pub share_recording: bool,
    /// Minutes kept: 1, 3, 5, 15 or 30 (anything else is 5; see [`crate::share::keep_minutes`]).
    pub share_keep_minutes: u32,
    /// `high` (20 Mbit/s) or `standard` (12 Mbit/s).
    pub share_quality: String,
    /// The most pixels of a clip: `1080` (default), `1440` or `4k` (anything else is 1080; see
    /// [`crate::share::Size`]). Screenshots keep the screen's own size.
    pub share_size: String,
    /// `all`, `game` or `none`.
    pub share_sound: String,
    /// The microphone goes into the recording.
    pub share_mic: bool,
    /// Single games, by the same key as `game_while_away_for`: `on` or `off`.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub share_for: std::collections::BTreeMap<String, String>,
    /// Where the recorder keeps the last minutes: `memory` (up to 5 minutes; about 1 GB for 5 minutes at the
    /// high quality) or `disk` (whatever the length; writes about 9 GB an hour while a game runs).
    pub share_ring: String,
    /// Seconds a quick save (Guide + its chord button, see [`crate::guide_chord::ChordAction::SaveClip`]) keeps:
    /// one of [`crate::share::LENGTHS`] within the kept minutes (anything else is the nearest below).
    pub share_quick_seconds: u32,
    /// While a game runs, the idle Steam client's memory is moved to swap (zram) now and then
    /// (see [`crate::steam_reclaim`]). On by default.
    pub steam_reclaim: bool,
    /// A Steam the console starts keeps less memory for itself; its games start without that (see
    /// [`crate::steam_env::LEAN`] and [`crate::steam_start::lean_possible`]). On by default.
    pub steam_lean: bool,
    /// A game that is hidden in Steam's own library is hidden here too (see [`crate::steam_hidden`]). On by default.
    pub steam_hidden: bool,
    /// A game that is installed in Steam is in the library by itself (see [`crate::steam_library`]). On by default.
    pub steam_games: bool,
    /// Foyer's own Lutris and the one of the system hold the same games (see [`crate::library_sync`]). Off until somebody wants it; who
    /// used Foyer when both had one library goes on with it on.
    pub lutris_sync: bool,
    /// The user's friends on Steam are here too: the list and the chats (see [`crate::friends`]). On by default.
    pub steam_friends: bool,
    /// While Foyer is in front, or a game it started runs, it says itself what Steam would pop up (see
    /// [`crate::friend_notes`]). On by default.
    pub steam_notices: bool,
    /// What Foyer does not say of it: names of [`crate::friend_notes::Group`]. Steam keeps those in its own list.
    pub steam_notices_off: Vec<String>,
    /// The overlay drawn over games: the guide, radial menus, notices and the web browser's bar and pad keyboard.
    /// On by default; a desktop that cannot draw it is off whatever this says.
    pub in_game_overlay: bool,
    /// Foyer looks for a newer version of itself once a day. On by default; nothing is downloaded unasked.
    pub update_look: bool,
    /// Where its versions come from: "" is the project's releases, else an https address of a `latest.json` or a folder
    /// with one (docs/updates.md). No Settings row.
    pub update_from: String,
    /// The parts of Foyer that have versions of their own (docs/components.md) are updated as soon as nothing uses them. Off by
    /// default: Foyer says that there is something, and waits.
    pub component_auto: bool,
    /// Where their list comes from: "" is the project's own, else an https address of a folder, or a folder of this PC. No Settings
    /// row, nor for the next two.
    pub component_from: String,
    /// A public key that may sign that list too, for one made on this PC.
    pub component_key: String,
    /// Read the list with the versions that are still tried out.
    pub component_test_list: bool,
    /// Downloads (Theme API 1.30): how many files the console fetches at once, 1 to 8 (see
    /// [`crate::downloads::SIMULTANEOUS`]).
    pub downloads_simultaneous: u32,
    /// The speed limit of all downloads together, in KB/s; 0 = no limit (see [`crate::downloads::SPEEDS_KBPS`]).
    pub downloads_speed_kbps: u32,
    /// Nexus Mods (Theme API 1.31): adult mods are listed too (off: the site's own default).
    pub nexus_adult: bool,
    /// Nexus Mods: the page of a library game once it was confirmed: the game's key -> "domain<TAB>name".
    pub nexus_games: std::collections::BTreeMap<String, String>,
    /// Nexus Mods: the game whose mods were looked at last (its key); "" for none.
    pub nexus_last: String,
    /// Nexus Mods (Theme API 1.32): when a mod's download finished here: "domain/mod" -> unix seconds, as text (the
    /// site lets a mod be endorsed 15 minutes after a download, see [`crate::nexus::ENDORSE_WAIT_S`]).
    pub nexus_downloaded: std::collections::BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            output: String::new(),
            lutris_bin: String::new(),
            preset: "dracula".into(),
            renderer: String::new(),
            glyphs: "auto".into(),
            show_hidden: false,
            library_sort: "name".into(),
            take_focus: true,
            clean_stale_categories: false,
            lutris_python: String::new(),
            ui_sounds: true,
            ui_sound_volume: 85,
            music: true,
            music_volume: 80,
            game_themes: "own".into(),
            song_notice: "always".into(),
            online_details: false,
            trailers: true,
            xbox_trailers: true,
            idle_after_s: 60,
            overlay_buttons: crate::pad_combo::DEFAULT_COMBO.into(),
            home_button: "menu".into(),
            welcome: true,
            game_while_away: "pause".into(),
            game_while_away_for: Default::default(),
            share_recording: false,
            share_keep_minutes: 5,
            share_quality: "high".into(),
            share_size: "1080".into(),
            share_sound: "all".into(),
            share_mic: false,
            share_for: Default::default(),
            share_ring: "memory".into(),
            share_quick_seconds: crate::share::QUICK_DEFAULT_S,
            steam_reclaim: true,
            steam_lean: true,
            steam_hidden: true,
            steam_games: true,
            lutris_sync: false,
            steam_friends: true,
            steam_notices: true,
            steam_notices_off: vec![],
            in_game_overlay: true,
            update_look: true,
            update_from: String::new(),
            component_auto: false,
            component_from: String::new(),
            component_key: String::new(),
            component_test_list: false,
            downloads_simultaneous: crate::downloads::DEFAULT_SIMULTANEOUS,
            downloads_speed_kbps: 0,
            nexus_adult: false,
            nexus_games: Default::default(),
            nexus_last: String::new(),
            nexus_downloaded: Default::default(),
        }
    }
}

/// The keys of [`Config`] that are tables (written whole, see [`Config::render_over`]).
const TABLES: [&str; 4] = [
    "game_while_away_for",
    "share_for",
    "nexus_games",
    "nexus_downloaded",
];

/// The range of `idle_after_s` (seconds).
pub const IDLE_AFTER_RANGE: std::ops::RangeInclusive<u32> = 15..=600;

/// Result of [`Config::load_or_recover`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The settings to run with.
    pub config: Config,
    /// Something to tell the user (a toast), if the file had a problem.
    pub note: Option<String>,
    /// False when saving would destroy the user's file: do not write settings this run.
    pub save_ok: bool,
}

impl Config {
    /// `idle_after_s`, held to 15 to 600 seconds.
    pub fn idle_after(&self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(
            self.idle_after_s
                .clamp(*IDLE_AFTER_RANGE.start(), *IDLE_AFTER_RANGE.end()),
        ))
    }

    /// Default location: `$XDG_CONFIG_HOME/lutris-console/config.toml`
    /// (`~/.config/lutris-console/config.toml`). Only computes the path.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("/"));
        base.join("lutris-console").join("config.toml")
    }

    /// The first start on a PC: games are looked up online from then on, and the file says so. Who used Foyer before that was so
    /// keeps what they had, also where they never had a file: the default stays off. True: it was written.
    pub fn first_start(path: &Path, had_foyer: bool) -> std::io::Result<bool> {
        // (a dangling link of somebody's dotfiles is theirs to fill)
        if had_foyer || std::fs::symlink_metadata(path).is_ok() {
            return Ok(false);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, "online_details = true\n")?;
        Ok(true)
    }

    /// Load from `path`. A missing file gives the defaults; a broken file is an error.
    /// Never creates anything.
    pub fn load_from(path: &Path) -> Result<Config> {
        match std::fs::read_to_string(path) {
            Ok(t) => Self::parse(&t, &path.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(source) => Err(Error::Io {
                path: path.to_owned(),
                source,
            }),
        }
    }

    /// Load from [`Config::default_path`].
    pub fn load() -> Result<Config> {
        Self::load_from(&Self::default_path())
    }

    /// Where a link whose target is missing points, following further links. `Err` when the final
    /// target's folder does not exist (the console does not create folders in a dotfiles tree) or
    /// the chain is too long or loops.
    fn dangling_target(link: &Path) -> Result<PathBuf> {
        let mut cur = link.to_owned();
        for _ in 0..16 {
            let to = std::fs::read_link(&cur).map_err(|e| Error::Io {
                path: cur.clone(),
                source: e,
            })?;
            let next = match cur.parent() {
                Some(d) => d.join(&to),
                None => to,
            };
            if !std::fs::symlink_metadata(&next).is_ok_and(|m| m.is_symlink()) {
                return match next.parent() {
                    Some(d) if d.as_os_str().is_empty() || d.is_dir() => Ok(next),
                    _ => Err(Error::Other(format!(
                        "{} is a link to {}, whose folder does not exist; settings are not saved",
                        link.display(),
                        next.display()
                    ))),
                };
            }
            cur = next;
        }
        Err(Error::Other(format!(
            "{} is a link that does not resolve; settings are not saved",
            link.display()
        )))
    }

    /// Save atomically to `path`: write `<path>.tmp` in the same directory (created if missing, it is
    /// OUR directory), fsync, rename over `path`. A crash leaves the old file or the new one, never half.
    /// Refuses a `path` inside a `lutris` directory. Keys are written in struct order.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        self.save_noting(path).map(|_| ())
    }

    /// [`Config::save_to`], and the path a file that did not parse was moved to, if any: the
    /// caller tells the user (r21-HB-6, r21-LW-6).
    pub fn save_noting(&self, path: &Path) -> Result<Option<PathBuf>> {
        use std::path::Component;
        let io = |p: &Path, source| Error::Io {
            path: p.to_owned(),
            source,
        };
        if path
            .components()
            .any(|c| matches!(c, Component::Normal(n) if n == "lutris"))
        {
            return Err(Error::Other(format!(
                "refusing to write inside a lutris directory: {}",
                path.display()
            )));
        }
        // a symlinked config.toml (dotfiles repo) stays a symlink: write through to the target
        let is_link = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink());
        let real = match std::fs::canonicalize(path) {
            Ok(r) => r,
            // a dangling link: write through to where it points, never replace the link itself
            Err(_) if is_link => Self::dangling_target(path)?,
            Err(_) => path.to_owned(),
        };
        let path = real.as_path();
        // Only a file that is not there is replaced by a fresh one. A file that is there but
        // cannot be read, or does not parse (the user is mid-edit), is never overwritten: a plain
        // file is moved to config.toml.bad first; a link keeps pointing at its (broken) target and
        // the save is refused, so the user's dotfiles are never replaced.
        let mut quarantined = None;
        let existing = match std::fs::read(path) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(t) => Some(t),
                Err(_) => {
                    return Err(Error::Other(format!(
                        "{} is not valid UTF-8; settings are not saved over it",
                        path.display()
                    )));
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(io(path, e)),
        };
        if let Some(t) = &existing
            && t.parse::<toml_edit::DocumentMut>().is_err()
        {
            if is_link {
                return Err(Error::Other(format!(
                    "{} (a link target) does not parse; fix it, settings are not saved over it",
                    path.display()
                )));
            }
            match Self::quarantine(path) {
                Some(q) => quarantined = Some(q),
                None => {
                    return Err(Error::Other(format!(
                        "{} does not parse and could not be moved aside; settings are not saved",
                        path.display()
                    )));
                }
            }
        }
        let text = self.render_over(existing.as_deref())?;
        Self::write_atomic(path, &text)?;
        Ok(quarantined)
    }

    /// Write `text` to `path` atomically: `<path>.tmp` in the same directory (created if missing),
    /// fsync, rename. A crash leaves the old file or the new one, never half.
    fn write_atomic(path: &Path, text: &str) -> Result<()> {
        use std::io::Write;
        let io = |p: &Path, source| Error::Io {
            path: p.to_owned(),
            source,
        };
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty());
        if let Some(d) = dir {
            std::fs::create_dir_all(d).map_err(|e| io(d, e))?;
        }
        let mut tmp_name = path.file_name().unwrap_or_default().to_owned();
        tmp_name.push(".tmp");
        let tmp = path.with_file_name(tmp_name);
        let result = (|| {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, path)
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_file(&tmp);
            return Err(io(path, e));
        }
        // make the rename durable too (best effort)
        if let Some(d) = dir
            && let Ok(df) = std::fs::File::open(d)
        {
            let _ = df.sync_all();
        }
        Ok(())
    }

    /// The file text for this config. With `existing` text that parses, that document is edited in
    /// place: comments, key order and keys this version does not know are kept and only the known
    /// keys change (a newer build's settings survive an older build's save). Without it (no file,
    /// or one that does not parse) the keys are written in struct order.
    pub fn render_over(&self, existing: Option<&str>) -> Result<String> {
        let fresh = toml::to_string_pretty(self).map_err(|e| Error::Parse {
            what: "config".into(),
            message: e.to_string(),
        })?;
        let Some(old) = existing.and_then(|t| t.parse::<toml_edit::DocumentMut>().ok()) else {
            return Ok(fresh);
        };
        let new: toml_edit::DocumentMut =
            fresh
                .parse()
                .map_err(|e: toml_edit::TomlError| Error::Parse {
                    what: "config".into(),
                    message: e.to_string(),
                })?;
        let mut doc = old;
        for (key, item) in new.iter() {
            let Some(val) = item.as_value() else { continue };
            match doc.get_mut(key).and_then(|i| i.as_value_mut()) {
                Some(slot) if slot.to_string().trim() == val.to_string().trim() => {}
                Some(slot) => {
                    // keep the comment that trails the old value
                    let mut v = val.clone();
                    *v.decor_mut() = slot.decor().clone();
                    *slot = v;
                }
                None => {
                    doc[key] = toml_edit::Item::Value(val.clone());
                }
            }
        }
        // the tables this version knows are its own as a whole: a name taken out must leave the file
        for key in TABLES {
            match new.get(key) {
                Some(t) => doc[key] = t.clone(),
                None => {
                    doc.remove(key);
                }
            }
        }
        Ok(doc.to_string())
    }

    /// Move a config file that does not parse out of the way (`config.toml.bad`, or `.bad.1`,
    /// `.bad.2`, ... if that exists), so the next save cannot overwrite what the user wrote by
    /// hand. Returns the new path; `None` if there was nothing to move, the path is a symlink (it
    /// is never moved) or the rename failed.
    pub fn quarantine(path: &Path) -> Option<std::path::PathBuf> {
        // a symlink (dotfiles repo) stays where it is: moving it would drop the link
        if !path.is_file() || std::fs::symlink_metadata(path).ok()?.is_symlink() {
            return None;
        }
        let name = path.file_name()?.to_string_lossy().into_owned();
        let mut dest = path.with_file_name(format!("{name}.bad"));
        let mut n = 0;
        while dest.exists() {
            n += 1;
            dest = path.with_file_name(format!("{name}.bad.{n}"));
        }
        std::fs::rename(path, &dest).ok()?;
        Some(dest)
    }

    /// Load for startup without ever losing what the user wrote. A file that does not parse is moved
    /// to `config.toml.bad` (see [`Config::quarantine`]), and the settings that read fine are
    /// written to a new `config.toml` at once (over the text of the `.bad` file, so comments and
    /// keys this version does not know survive; r22-AW-3), so the next start sees them too. A file
    /// that cannot be read at all (permissions, not UTF-8) is left where it is and saving is switched
    /// off for this run. The defaults are used then, and `note` says what happened.
    pub fn load_or_recover(path: &Path) -> Loaded {
        Self::load_impl(path, true)
    }

    /// [`Config::load_or_recover`] for runs that may not write the user's config (`--fake`,
    /// `--script`, `--snapshot`, test mode): the same settings and note, but the file is neither
    /// moved nor written, and `save_ok` is false when it has a problem.
    pub fn load_read_only(path: &Path) -> Loaded {
        Self::load_impl(path, false)
    }

    fn load_impl(path: &Path, write: bool) -> Loaded {
        match Self::load_from(path) {
            Ok(config) => Loaded {
                config,
                note: None,
                save_ok: true,
            },
            Err(e @ Error::Parse { .. }) => {
                tracing::warn!("config: {e}; using defaults");
                // one wrong value must not reset every setting (r3-CD-4): keep the keys that
                // read fine, and say which did not and why
                let text = std::fs::read_to_string(path).unwrap_or_default();
                let (config, bad) = Self::salvage(&text);
                let what = if bad.is_empty() {
                    // not valid TOML at all: nothing to salvage
                    format!(
                        "config.toml could not be read ({}); every setting is at its default.",
                        Self::first_line(&e.to_string())
                    )
                } else {
                    format!(
                        "config.toml: {}; reset to the default, the other settings were kept.",
                        bad.iter()
                            .map(|(k, why)| format!("'{k}' {}", Self::first_line(why)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                if !write {
                    return Loaded {
                        config,
                        note: Some(format!("{what} The file is left as it is this run.")),
                        save_ok: false,
                    };
                }
                match Self::quarantine(path) {
                    Some(q) => {
                        let kept = q.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        // write the kept settings now: the next start must not be at the defaults
                        let saved = config
                            .render_over(Some(&text))
                            .and_then(|t| Self::write_atomic(path, &t));
                        match saved {
                            Ok(()) => Loaded {
                                config,
                                note: Some(format!(
                                    "{what} Your file is kept as {kept}; the kept settings are saved."
                                )),
                                save_ok: true,
                            },
                            Err(w) => {
                                tracing::warn!("config: could not write the salvaged settings: {w}");
                                Loaded {
                                    config,
                                    note: Some(format!(
                                        "{what} Your file is kept as {kept}; the settings could not be saved."
                                    )),
                                    save_ok: true,
                                }
                            }
                        }
                    }
                    None => Loaded {
                        config: Config::default(),
                        note: Some("config.toml is invalid and could not be moved aside; settings will not be saved".into()),
                        save_ok: false,
                    },
                }
            }
            Err(e) => {
                tracing::warn!("config: {e}; using defaults and not saving");
                Loaded {
                    config: Config::default(),
                    note: Some("config.toml cannot be read; settings will not be saved".into()),
                    save_ok: false,
                }
            }
        }
    }

    fn first_line(s: &str) -> String {
        s.lines()
            .map(str::trim)
            .find(|l| {
                !l.is_empty()
                    && !l.starts_with('|')
                    && !l.chars().all(|c| c.is_ascii_digit() || c == ' ')
            })
            .unwrap_or("is invalid")
            .to_string()
    }

    /// Read `text` key by key: the settings that parse, and `(key, reason)` for each one that does
    /// not. A text that is not TOML at all gives the defaults and no keys.
    pub fn salvage(text: &str) -> (Config, Vec<(String, String)>) {
        let Ok(table) = text.parse::<toml::Table>() else {
            return (Config::default(), vec![]);
        };
        let mut ok = toml::Table::new();
        let mut bad = vec![];
        for (k, v) in table {
            let mut trial = ok.clone();
            trial.insert(k.clone(), v);
            match toml::Value::Table(trial.clone()).try_into::<Config>() {
                Ok(_) => ok = trial,
                Err(e) => bad.push((k, e.to_string())),
            }
        }
        let config = toml::Value::Table(ok).try_into().unwrap_or_default();
        (config, bad)
    }

    /// Save to [`Config::default_path`].
    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::default_path())
    }

    /// Parse TOML text; `what` names the source in error messages.
    pub fn parse(text: &str, what: &str) -> Result<Config> {
        toml::from_str(text).map_err(|e| Error::Parse {
            what: what.to_owned(),
            message: e.to_string(),
        })
    }
}

#[cfg(test)]
mod tests;
