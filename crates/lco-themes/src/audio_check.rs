//! `lco-theme check` on `[sounds]` and `[audio]` (phase 6a, spec 3.4): a missing file is the error
//! `audio-missing`; a format other than wav, ogg, flac or mp3 (Opus included) is the error
//! `audio-format`; a sound longer than 3 s is the warning `sound-long`; a music key that is neither a
//! route id nor `default` is the error `audio-route` (1.49: `route/zone`, a place on a page, is a key too; a
//! zone that neither the app nor the theme's `[hints]` know is a warning). An unknown `ui_synth` already fails the schema
//! (`manifest-invalid`). The files are read with `lco_audio::probe`, the same reader the app plays
//! them with.
//!
//! A theme plays the sounds of the themes it extends too, so the `[sounds]` of the whole chain are
//! looked at, each theme's under its own id. Music is not inherited: only the theme's own is.

use crate::analyze::{KNOWN_ZONES, hint_zones};
use crate::chain::Chain;
use crate::diag::{Diagnostic, code};
use crate::loader;
use crate::manifest::{self, Manifest};
use crate::vocab;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A UI sound longer than this is reported (`sound-long`).
pub const SOUND_LONG: Duration = Duration::from_secs(3);

/// File names in a music folder that are taken for sound files and so must be a format we play.
const SOUNDISH: [&str; 10] = [
    "ogg", "oga", "mp3", "flac", "wav", "opus", "m4a", "aac", "wma", "webm",
];

fn soundish(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SOUNDISH.iter().any(|s| s.eq_ignore_ascii_case(e)))
}

/// Line and column of the first `needle` in theme.toml (1, 1 when it is not found).
fn at(text: &str, needle: &str) -> (u32, u32) {
    text.find(needle)
        .map(|o| manifest::line_col(text, o))
        .unwrap_or((1, 1))
}

/// The diagnostics of the theme of `chain`.
pub fn audio_diags(chain: &Chain) -> Vec<Diagnostic> {
    let mut out = vec![];
    for (i, t) in chain.themes.iter().enumerate() {
        let f = Files::new(&t.dir, &t.id);
        sounds(&f, &t.manifest, &mut out);
        if i == 0 {
            music(&f, &t.manifest, &mut out);
        }
    }
    out
}

/// The files of one theme.
struct Files<'a> {
    /// its folder, with every link and `..` of the way to it resolved (`check .` gives a relative one)
    root: PathBuf,
    /// theme.toml
    text: String,
    tid: &'a str,
}

impl Files<'_> {
    fn new<'a>(dir: &Path, tid: &'a str) -> Files<'a> {
        Files {
            root: std::fs::canonicalize(dir).unwrap_or_else(|_| loader::normalize(dir)),
            text: std::fs::read_to_string(dir.join("theme.toml")).unwrap_or_default(),
            tid,
        }
    }

    /// A path of the theme: the full path, or an escape error.
    fn resolve(&self, rel: &str, out: &mut Vec<Diagnostic>) -> Option<PathBuf> {
        let full = loader::normalize(&self.root.join(rel));
        let real = std::fs::canonicalize(&full);
        if Path::new(rel).is_absolute()
            || !full.starts_with(&self.root)
            || real.is_ok_and(|r| !r.starts_with(&self.root))
        {
            let (l, c) = at(&self.text, rel);
            out.push(
                Diagnostic::error(
                    code::ASSET_ESCAPE,
                    self.tid,
                    format!("'{rel}' points outside the theme folder"),
                )
                .at("theme.toml", l, c),
            );
            return None;
        }
        Some(full)
    }
}

/// `[sounds]`
fn sounds(f: &Files, m: &Manifest, out: &mut Vec<Diagnostic>) {
    let (text, tid) = (&f.text, f.tid);
    for (slot, rel) in &m.sounds {
        let Some(p) = f.resolve(rel, out) else {
            continue;
        };
        let (l, c) = at(text, rel);
        if !p.is_file() {
            out.push(
                Diagnostic::error(
                    code::AUDIO_MISSING,
                    tid,
                    format!("[sounds] {slot}: {rel} not found"),
                )
                .at("theme.toml", l, c),
            );
            continue;
        }
        match lco_audio::probe(&p) {
            Ok(pr) if pr.duration > SOUND_LONG => out.push(
                Diagnostic::warning(
                    code::SOUND_LONG,
                    tid,
                    format!(
                        "[sounds] {slot}: {rel} is {:.1} s long; a UI sound should be under {} s",
                        pr.duration.as_secs_f32(),
                        SOUND_LONG.as_secs()
                    ),
                )
                .at("theme.toml", l, c),
            ),
            Ok(_) => {}
            Err(e) => out.push(
                Diagnostic::error(
                    code::AUDIO_FORMAT,
                    tid,
                    format!("[sounds] {slot}: {rel}: {e}"),
                )
                .at("theme.toml", l, c),
            ),
        }
    }
}

/// `[audio.music]`
fn music(f: &Files, m: &Manifest, out: &mut Vec<Diagnostic>) {
    let (text, tid) = (&f.text, f.tid);
    let hinted = hint_zones(m);
    for (route, rel) in &m.audio.music {
        let place = [format!("{route} ="), format!("\"{route}\" =")];
        let (l, c) = match place.iter().find_map(|p| text.find(p)) {
            Some(o) => manifest::line_col(text, o),
            None => at(text, rel),
        };
        // 1.49: `route/zone`, a place on the page
        let (page, zone) = match route.split_once('/') {
            Some((p, z)) => (p, Some(z)),
            None => (route.as_str(), None),
        };
        // (a page under Home is one too, by its name: its prompts are `home/<page>/<zone>`)
        let prompts = format!("{route}/");
        let known = |z: &str| {
            KNOWN_ZONES.contains(&z)
                || hinted.contains(z)
                || hinted.iter().any(|h| h.starts_with(&prompts))
        };
        if let Some(z) = zone.filter(|z| !known(z)) {
            out.push(
                Diagnostic::warning(
                    code::AUDIO_ROUTE,
                    tid,
                    format!("[audio.music] '{route}': '{z}' is no zone the app knows, and there are no [hints] for it"),
                )
                .at("theme.toml", l, c),
            );
        }
        let known = vocab::ROUTES.contains(&page) || (zone.is_none() && page == "default");
        if !known {
            out.push(
                Diagnostic::error(
                    code::AUDIO_ROUTE,
                    tid,
                    format!("[audio.music] '{route}' is neither a route id, a place on its page (\"route/zone\") nor \"default\""),
                )
                .at("theme.toml", l, c),
            );
        }
        // silence on this route
        if rel.is_empty() {
            continue;
        }
        let Some(p) = f.resolve(rel, out) else {
            continue;
        };
        if p.is_dir() {
            let mut files: Vec<_> = std::fs::read_dir(&p)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.path())
                        .filter(|f| f.is_file() && soundish(f))
                        .collect()
                })
                .unwrap_or_default();
            files.sort();
            if files.is_empty() {
                out.push(
                    Diagnostic::error(
                        code::AUDIO_MISSING,
                        tid,
                        format!("[audio.music] {route}: the folder {rel} holds no ogg, mp3, flac or wav file"),
                    )
                    .at("theme.toml", l, c),
                );
            }
            for f in files {
                if let Err(e) = lco_audio::probe(&f) {
                    let name = f.file_name().unwrap_or_default().to_string_lossy();
                    out.push(
                        Diagnostic::error(
                            code::AUDIO_FORMAT,
                            tid,
                            format!("[audio.music] {route}: {rel}/{name}: {e}"),
                        )
                        .at("theme.toml", l, c),
                    );
                }
            }
        } else if p.is_file() {
            if let Err(e) = lco_audio::probe(&p) {
                out.push(
                    Diagnostic::error(
                        code::AUDIO_FORMAT,
                        tid,
                        format!("[audio.music] {route}: {rel}: {e}"),
                    )
                    .at("theme.toml", l, c),
                );
            }
        } else {
            out.push(
                Diagnostic::error(
                    code::AUDIO_MISSING,
                    tid,
                    format!("[audio.music] {route}: {rel} not found"),
                )
                .at("theme.toml", l, c),
            );
        }
    }
}
