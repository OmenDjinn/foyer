//! The overwritten-edit watch of D55 and 6.2 (spec 4.5, "Lutris to console, game YAML"). After a
//! Properties save the console remembers the game file it wrote; the existing 2 s tick stats it (no new
//! timer); a changed file whose saved keys no longer hold their values raises "Your change was
//! overwritten, saved again?". The case it catches is a Lutris Configure window (or Move, or Set
//! location) that loaded the config before the console's save and saves after it (reproduced; the live
//! check is L4).
//!
//! What is kept per save, for the last [`SAVES_WATCHED`] saves: the game key and Lutris id, the path, the
//! sha256 of the whole file (no hash of any value, D79), and per key the text written when masking
//! changed nothing in it, else the masked text and "had a secret" (D40: never the value). The compare is
//! on masked text ([`crate::mask::compare`]) against the `raw` values of a fresh `schema` reply.
//!
//! The calls (the ui wires them): [`SaveWatch::remember`] after an `apply` reply; [`SaveWatch::changed`]
//! on the 2 s tick (one `stat` per file, a hash only when the stat moved); [`SaveWatch::judge`] with a
//! `schema` reply for each game `changed` returned (the helper call blocks: a worker runs it);
//! [`SaveWatch::check_now`] when Properties or the game page opens and just before the console launches
//! the game; [`SaveWatch::forget`] after a `restore` of the game's file. [`SaveWatch::tick`] is
//! `changed` then `judge` for a caller that may block.

use crate::lutris_helper::{ApplyReply, HelperError, Schema};
use crate::mask::{self, Compared};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How many saves are remembered (D55); the oldest goes first.
pub const SAVES_WATCHED: usize = 50;

/// One key of a remembered save.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedKey {
    /// `game`, `runner` or `system`.
    pub section: String,
    /// The option key.
    pub key: String,
    /// What the save wrote, masked (D40): the real text when masking changed nothing in it; null for a
    /// key the save removed (reset to inherited).
    pub masked: Value,
    /// Masking changed the value: it held a secret, and only "set" or "not set" can be told.
    pub had_secret: bool,
}

/// The stat of a file the tick compares (a Lutris save renames a new file into place, so the inode
/// changes too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Seen {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

fn seen_of(path: &Path) -> std::io::Result<Seen> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path)?;
    Ok(Seen {
        dev: m.dev(),
        ino: m.ino(),
        len: m.size(),
        mtime: (m.mtime(), m.mtime_nsec()),
        ctime: (m.ctime(), m.ctime_nsec()),
    })
}

/// The sha256 of the whole file, lower-case hex (the helper's form).
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::Digest;
    let bytes = std::fs::read(path)?;
    let digest = sha2::Sha256::digest(&bytes);
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// One remembered save: the game, its file and the keys the console wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchedSave {
    /// The game key (`g1-<16 hex>`).
    pub game_key: String,
    /// The Lutris game id (for the `schema` call).
    pub lutris_id: i64,
    /// The game file.
    pub path: PathBuf,
    /// The sha256 of the file when the console last knew it to hold the saved values.
    pub sha256: String,
    /// The keys written, the newest save's value of each.
    pub keys: Vec<SavedKey>,
    /// The stat of the file when it was last hashed and found to be `sha256` (None: hash next tick).
    seen: Option<Seen>,
    /// The file was gone at a tick and that was reported once.
    gone: bool,
}

/// A key of a save the file no longer holds.
#[derive(Debug, Clone, PartialEq)]
pub struct OverwrittenRow {
    /// `game`, `runner` or `system`.
    pub section: String,
    /// The option key.
    pub key: String,
    /// What the save wrote, masked.
    pub saved: Value,
    /// What the file holds now, masked (null: not set).
    pub now: Value,
    /// [`Compared::Differs`], or [`Compared::Unknown`] for a secret whose value cannot be compared
    /// ("Cannot compare a secret value").
    pub result: Compared,
    /// The saved value held a secret: the console does not have it, the row is never re-sent ("set,
    /// enter it again", 6.2, review 2; safety-3).
    pub had_secret: bool,
}

impl OverwrittenRow {
    /// Save again may re-send this row: it changed and its remembered text is the real text.
    pub fn can_resend(&self) -> bool {
        !self.had_secret && self.result == Compared::Differs
    }
}

/// A remembered save whose values the file no longer holds: the prompt of 6.2.
#[derive(Debug, Clone, PartialEq)]
pub struct Overwritten {
    /// The game key.
    pub game_key: String,
    /// The Lutris game id.
    pub lutris_id: i64,
    /// The game file.
    pub path: PathBuf,
    /// Every key that differs, then the secret keys that cannot be compared.
    pub rows: Vec<OverwrittenRow>,
}

impl Overwritten {
    /// The `changes` of the `apply` that "Save again" sends: only the rows whose remembered text is the
    /// real text; a row that had a secret is never written (the masked text must never reach the file).
    pub fn resend(&self) -> BTreeMap<String, BTreeMap<String, Value>> {
        let mut out: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
        for r in self.rows.iter().filter(|r| r.can_resend()) {
            out.entry(r.section.clone())
                .or_default()
                .insert(r.key.clone(), r.saved.clone());
        }
        out
    }

    /// Every changed row had a secret: "Save again" is not offered ("Enter the secret values again").
    pub fn only_secrets(&self) -> bool {
        !self.rows.iter().any(OverwrittenRow::can_resend)
    }
}

/// The remembered saves of this run (in memory only).
#[derive(Debug, Clone, Default)]
pub struct SaveWatch {
    /// Oldest first.
    saves: Vec<WatchedSave>,
}

impl SaveWatch {
    /// An empty watch.
    pub fn new() -> SaveWatch {
        SaveWatch::default()
    }

    /// How many saves are remembered.
    pub fn len(&self) -> usize {
        self.saves.len()
    }

    /// No save is remembered.
    pub fn is_empty(&self) -> bool {
        self.saves.is_empty()
    }

    /// The remembered save of a game.
    pub fn get(&self, game_key: &str) -> Option<&WatchedSave> {
        self.saves.iter().find(|s| s.game_key == game_key)
    }

    /// After an `apply` reply (changed or unchanged): remember the file and the keys of `sent` (the
    /// request's `changes`). An earlier save of the same game is merged (a key's newer value replaces
    /// its older one) and becomes the newest; beyond [`SAVES_WATCHED`] the oldest save is dropped. The
    /// first tick after this hashes the file, so a stale save that came right after the helper's is
    /// seen too.
    pub fn remember(
        &mut self,
        game_key: &str,
        lutris_id: i64,
        sent: &BTreeMap<String, BTreeMap<String, Value>>,
        reply: &ApplyReply,
    ) {
        let mut keys = match self.saves.iter().position(|s| s.game_key == game_key) {
            Some(i) => self.saves.remove(i).keys,
            None => Vec::new(),
        };
        for (section, values) in sent {
            for (key, value) in values {
                let masked = mask::mask_value(key, value);
                let had_secret = &masked != value;
                let new = SavedKey {
                    section: section.clone(),
                    key: key.clone(),
                    masked,
                    had_secret,
                };
                match keys
                    .iter_mut()
                    .find(|k| k.section == *section && k.key == *key)
                {
                    Some(k) => *k = new,
                    None => keys.push(new),
                }
            }
        }
        self.saves.push(WatchedSave {
            game_key: game_key.to_string(),
            lutris_id,
            path: PathBuf::from(&reply.file.path),
            sha256: reply.file.sha256.clone(),
            keys,
            seen: None,
            gone: false,
        });
        if self.saves.len() > SAVES_WATCHED {
            self.saves.remove(0);
        }
    }

    /// Stop watching a game (after a `restore` put an older file back: the saved values are no longer
    /// what the file should hold).
    pub fn forget(&mut self, game_key: &str) {
        self.saves.retain(|s| s.game_key != game_key);
    }

    /// The cheap half of the 2 s tick: one `stat` per remembered file; a file whose stat moved is
    /// hashed. Returns the games whose file now has another sha256 than the remembered one, or is gone
    /// (once); [`SaveWatch::judge`] decides with a `schema` reply. A file that hashes the same only has
    /// its stat noted.
    pub fn changed(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &mut self.saves {
            let now = match seen_of(&s.path) {
                Ok(v) => v,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    if !s.gone {
                        s.gone = true;
                        s.seen = None;
                        out.push(s.game_key.clone());
                    }
                    continue;
                }
                Err(e) => {
                    tracing::debug!("yaml watch: stat {}: {e}", s.path.display());
                    continue;
                }
            };
            s.gone = false;
            if s.seen == Some(now) {
                continue;
            }
            match sha256_file(&s.path) {
                Ok(h) => {
                    s.seen = Some(now);
                    if h != s.sha256 {
                        out.push(s.game_key.clone());
                    }
                }
                Err(e) => tracing::debug!("yaml watch: read {}: {e}", s.path.display()),
            }
        }
        out
    }

    /// Compare a game's saved keys with a fresh `schema` reply. When every key still holds (a rewrite
    /// that kept the values) only the remembered sha256 and path are updated and None is returned.
    /// Otherwise the prompt's rows are returned once: the keys that differ stop being watched (Save
    /// again remembers them anew); a secret key that cannot be compared is listed but raises nothing
    /// on its own.
    pub fn judge(&mut self, game_key: &str, schema: &Schema) -> Option<Overwritten> {
        let i = self.saves.iter().position(|s| s.game_key == game_key)?;
        let s = &mut self.saves[i];
        let mut differs = Vec::new();
        let mut unknown = Vec::new();
        for k in &s.keys {
            let now = schema
                .option(&k.section, &k.key)
                .and_then(|o| o.raw.clone())
                .unwrap_or(Value::Null);
            let result = mask::compare(&k.key, &k.masked, &now);
            let row = OverwrittenRow {
                section: k.section.clone(),
                key: k.key.clone(),
                saved: k.masked.clone(),
                now: mask::mask_value(&k.key, &now),
                result,
                had_secret: k.had_secret,
            };
            match result {
                Compared::Equal => {}
                Compared::Differs => differs.push(row),
                Compared::Unknown => unknown.push(row),
            }
        }
        s.sha256 = schema.file.sha256.clone();
        s.path = PathBuf::from(&schema.file.path);
        s.seen = None; // hashed again at the next tick, in case the file moved after the reply
        s.gone = false;
        if differs.is_empty() {
            return None;
        }
        s.keys.retain(|k| {
            !differs
                .iter()
                .any(|r| r.section == k.section && r.key == k.key)
        });
        let out = Overwritten {
            game_key: s.game_key.clone(),
            lutris_id: s.lutris_id,
            path: s.path.clone(),
            rows: differs.into_iter().chain(unknown).collect(),
        };
        if s.keys.is_empty() {
            self.saves.remove(i);
        }
        Some(out)
    }

    /// The check when Properties or the game page of `game_key` opens, and just before the console
    /// launches it: the file is hashed now (no stat shortcut) and, when it is not the remembered one,
    /// judged with `schema_of`. A failed `schema` call is logged and gives None.
    pub fn check_now(
        &mut self,
        game_key: &str,
        schema_of: &mut dyn FnMut(&WatchedSave) -> Result<Schema, HelperError>,
    ) -> Option<Overwritten> {
        let s = self.saves.iter_mut().find(|s| s.game_key == game_key)?;
        if let (Ok(now), Ok(h)) = (seen_of(&s.path), sha256_file(&s.path))
            && h == s.sha256
        {
            s.seen = Some(now);
            return None;
        }
        let snapshot = s.clone();
        self.judge_with(&snapshot, schema_of)
    }

    /// [`SaveWatch::changed`], then [`SaveWatch::judge`] with `schema_of` for each game it returned.
    pub fn tick(
        &mut self,
        schema_of: &mut dyn FnMut(&WatchedSave) -> Result<Schema, HelperError>,
    ) -> Vec<Overwritten> {
        let mut out = Vec::new();
        for key in self.changed() {
            if let Some(s) = self.get(&key).cloned()
                && let Some(o) = self.judge_with(&s, schema_of)
            {
                out.push(o);
            }
        }
        out
    }

    fn judge_with(
        &mut self,
        s: &WatchedSave,
        schema_of: &mut dyn FnMut(&WatchedSave) -> Result<Schema, HelperError>,
    ) -> Option<Overwritten> {
        match schema_of(s) {
            Ok(schema) => self.judge(&s.game_key, &schema),
            Err(e) => {
                tracing::warn!(
                    "yaml watch: schema of {} failed, checked again when the page opens: {e}",
                    s.game_key
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
