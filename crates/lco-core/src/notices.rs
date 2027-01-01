//! What came by itself (Theme API 1.49, `Toasts.history`): a download that ended, a controller that came or went, a capture, a thing the
//! user earned. The console keeps the list while it runs ([`Book`]) and writes it to [`path`] whenever it changes. The guide over a game
//! reads the same list there, and what the user does with it goes back to the console's socket as a datagram ([`Ask`]).
//!
//! No toolkit in here: a picture is the file it is made of. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::captures;
use crate::guide;
use crate::guide_cards;
use crate::ui_words::tr;

/// So many are kept, the newest.
pub const MOST: usize = 30;

/// `ToastItem.kind` of a download that ended well.
pub const DOWNLOAD: &str = "download";
/// `ToastItem.kind` of a screenshot or a clip that was saved.
pub const CAPTURE: &str = "capture";
/// `ToastItem.kind` of a thing the user earned.
pub const AWARD: &str = "award";
/// `ToastItem.kind` of a controller that came or went (1.43).
pub const PAD: &str = "pad";

/// The battery of the controller a notice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charge {
    /// The bars of its sign, 0 to 3; -1 = how full it is is not known.
    pub bars: i32,
    /// It is being charged.
    pub charging: bool,
}

/// One of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// What a theme tells them apart by; [`Book::tell`] gives it.
    pub id: String,
    /// `ToastItem.kind`.
    pub kind: String,
    /// A short line over the text.
    pub head: String,
    /// What there is to say.
    pub text: String,
    /// The file its picture is made of.
    pub picture: Option<PathBuf>,
    /// What a press on it opens, for `Actions.invoke(action, key)`; "" = nothing.
    pub action: String,
    /// See [`Told::action`].
    pub key: String,
    /// When it came, in seconds since 1970.
    pub at: i64,
    /// The battery it tells of.
    pub charge: Option<Charge>,
}

impl Told {
    /// Of this kind: `head` is what it is about, `text` what happened.
    pub fn of(kind: &str, head: &str, text: &str) -> Told {
        Told {
            kind: kind.into(),
            head: head.into(),
            text: text.into(),
            ..Told::default()
        }
    }

    /// A press on it opens this (`Actions.invoke`).
    pub fn opens(self, action: &str, key: &str) -> Told {
        Told {
            action: action.into(),
            key: key.into(),
            ..self
        }
    }

    /// A capture of `game` was saved as `file`; `words` say so.
    pub fn capture(game: &str, words: &str, file: &Path) -> Told {
        Told {
            picture: Some(file.into()),
            at: lco_base::clock::now(),
            ..Told::of(CAPTURE, game, words)
        }
        .opens(guide_cards::OPEN_SHARE, "")
    }

    /// The short notice of it, for the overlay over a game: it stands `ms`.
    pub fn notice(&self, ms: u32) -> guide::Notice {
        guide::Notice {
            head: self.head.clone(),
            picture: self.picture.clone(),
            charge: self.charge,
            action: self.action.clone(),
            key: self.key.clone(),
            ..guide::Notice::new(&self.text, "", &self.kind, ms)
        }
    }

    /// It says the same: only the time is another.
    fn same(&self, o: &Told) -> bool {
        let words = |t: &Told| {
            (
                t.kind.clone(),
                t.head.clone(),
                t.text.clone(),
                t.key.clone(),
            )
        };
        words(self) == words(o)
    }
}

/// The list, with what the user has not seen of it and whether they want to be left alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// [`guide::FORMAT_VERSION`] of the writer.
    version: u32,
    /// The newest first.
    pub list: Vec<Told>,
    /// So many of them came since the user looked.
    pub unseen: usize,
    /// Do not disturb: nothing pops up by itself.
    pub quiet: bool,
    /// So many came so far: their ids go by it.
    count: u64,
}

impl Book {
    /// One came. The same once more is not another one: it only came later.
    pub fn tell(&mut self, mut t: Told) {
        if let Some(first) = self.list.first_mut().filter(|f| f.same(&t)) {
            t.id = std::mem::take(&mut first.id);
            *first = t;
            self.unseen = self.unseen.max(1);
            return;
        }
        self.count += 1;
        t.id = format!("told:{}", self.count);
        self.list.insert(0, t);
        self.list.truncate(MOST);
        self.unseen = (self.unseen + 1).min(self.list.len());
    }

    /// The user did this in a guide.
    pub fn answer(&mut self, a: &Ask) {
        match a {
            Ask::Seen => self.unseen = 0,
            Ask::Forget => {
                self.list.clear();
                self.unseen = 0;
            }
            Ask::Quiet(on) => self.quiet = *on,
            Ask::Tell(t) => self.tell((**t).clone()),
        }
    }

    /// Write atomically.
    pub fn write(&self, path: &Path) -> crate::Result<()> {
        let version = guide::FORMAT_VERSION;
        guide::write_json(
            path,
            &Book {
                version,
                ..self.clone()
            },
        )
    }

    /// The list of the console; an empty one when there is none, or one of another version.
    pub fn read(path: &Path) -> Book {
        guide::read_json(path).unwrap_or_default()
    }
}

/// The file it is in (in [`guide::runtime_dir`]).
pub fn path() -> PathBuf {
    guide::runtime_dir().join("notices.json")
}

/// `ToastItem.when-text`: "Just now", "5 min ago", "Today 21:04", "Yesterday 21:04", "21 Dec 23:57".
pub fn when_text(at: i64, now: i64) -> String {
    let time = |s: i64| UNIX_EPOCH + Duration::from_secs(s.max(0) as u64);
    match now.saturating_sub(at) {
        ..60 => tr("Just now"),
        ago @ 60..3600 => format!("{} {}", ago / 60, tr("min ago")),
        _ => captures::when_text(time(at), time(now)),
    }
}

/// What the user did with the list in the guide over a game, and what that guide has for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// They looked at it.
    Seen,
    /// They emptied it.
    Forget,
    /// They want to be left alone, or no longer.
    Quiet(bool),
    /// A capture was saved from there.
    Tell(Box<Told>),
}

/// What a datagram about the list begins with. (The tab keeps it apart from a slot name: a console from before this drops it.)
const MARK: &str = "notices\t";

impl Ask {
    /// As a datagram for the console's socket.
    pub fn datagram(&self) -> Vec<u8> {
        let word = match self {
            Ask::Seen => "seen".to_string(),
            Ask::Forget => "forget".into(),
            Ask::Quiet(on) => format!("quiet\t{}", u8::from(*on)),
            Ask::Tell(t) => format!("tell\t{}", serde_json::to_string(t).unwrap_or_default()),
        };
        format!("{MARK}{word}").into_bytes()
    }

    /// The one a datagram means; `None`: it is about something else. Only a capture is told this way.
    pub fn parse(data: &[u8]) -> Option<Ask> {
        let s = std::str::from_utf8(data).ok()?.strip_prefix(MARK)?;
        match s {
            "seen" => Some(Ask::Seen),
            "forget" => Some(Ask::Forget),
            "quiet\t0" => Some(Ask::Quiet(false)),
            "quiet\t1" => Some(Ask::Quiet(true)),
            _ => {
                let t: Told = serde_json::from_str(s.strip_prefix("tell\t")?).ok()?;
                (t.kind == CAPTURE).then(|| Ask::Tell(Box::new(t)))
            }
        }
    }
}

#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;
