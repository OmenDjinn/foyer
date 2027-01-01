//! Steam's friends, chats and pop-ups, as the add-on in Steam hands them over (`docs/steam-friends.md`): the files,
//! and nothing of what is shown ([`crate::friends`] has that).
//!
//! The add-on writes [`FILE`] ([`Reader`]). Foyer says what it wants in a file of its own, one for the console and
//! one for the overlay over a game ([`Outbox`]): it is written again every [`BEAT`], and counts for the add-on as long
//! as it is fresh. When Foyer goes, however it goes, Steam's own pop-ups are back within seconds.
//!
//! An order ([`Outbox::order`]) is only ever something the user just did. It stands in the file until the add-on says
//! that it was done, and is given up after [`ORDER_MS`]: a message never goes out twice, and never late.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Deserializer};

use crate::steam_bridge::{lenient_string, lenient_u32, lenient_u64, now_ms, replace};

/// What the add-on writes, in [`crate::steam_bridge::dir`].
pub const FILE: &str = "social.json";
/// How often a standing wish is written again.
pub const BEAT: Duration = Duration::from_secs(2);
/// An order that was not done within this is given up. The add-on does none that is older than 15 s: what it did in its last moment has
/// time to be heard of, so that nothing is called "not sent" that was.
pub const ORDER_MS: u64 = 20_000;

/// The folder of the files; `None` without `$XDG_RUNTIME_DIR`: chats are private, and `/tmp` is not.
pub fn dir() -> Option<PathBuf> {
    dir_from(std::env::var_os("XDG_RUNTIME_DIR"))
}

/// [`dir`] from its input.
pub fn dir_from(xdg_runtime: Option<OsString>) -> Option<PathBuf> {
    let rt = xdg_runtime.filter(|v| !v.is_empty())?;
    Some(crate::steam_bridge::dir_from(Some(rt), 0))
}

/// A time in seconds that may be null or a text.
fn lenient_i64<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    lenient_u64(d).map(|n| i64::try_from(n).unwrap_or(0))
}

/// A list that may be null, without the entries that are none.
fn list<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    let v = Option::<Vec<serde_json::Value>>::deserialize(d)?.unwrap_or_default();
    Ok(v.into_iter()
        .filter_map(|x| serde_json::from_value(x).ok())
        .collect())
}

/// A list that an older add-on does not have.
fn some_list<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
    d: D,
) -> Result<Option<Vec<T>>, D::Error> {
    list(d).map(Some)
}

/// Somebody that may be null.
fn or_none<'de, D: Deserializer<'de>>(d: D) -> Result<Person, D::Error> {
    Ok(Option::<Person>::deserialize(d)?.unwrap_or_default())
}

/// A friend, somebody who asks to be one, or the user.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Person {
    /// The Steam id (17 digits).
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// The name they chose.
    #[serde(deserialize_with = "lenient_string")]
    pub name: String,
    /// The name the user gave them.
    #[serde(deserialize_with = "lenient_string")]
    pub nick: String,
    /// Steam's hash of their picture.
    #[serde(deserialize_with = "lenient_string")]
    pub pic: String,
    /// `online`, `busy`, `away`, `snooze`, `offline` (`invisible` for the user).
    #[serde(deserialize_with = "lenient_string")]
    pub is: String,
    /// The game they play, 0 for none.
    #[serde(deserialize_with = "lenient_u32")]
    pub app: u32,
    /// Its name.
    #[serde(deserialize_with = "lenient_string")]
    pub game: String,
    /// What the game says of what they do in it.
    #[serde(deserialize_with = "lenient_string")]
    pub line: String,
    /// Their game can be joined.
    pub join: bool,
    /// When they were online last, in seconds since 1970; 0 = not known.
    #[serde(deserialize_with = "lenient_i64")]
    pub seen: i64,
    /// One of the user's favourites in Steam.
    pub fav: bool,
}

impl Person {
    /// What the user calls them.
    pub fn called(&self) -> &str {
        [&self.nick, &self.name, &self.id]
            .into_iter()
            .find(|n| !n.trim().is_empty())
            .map_or("", |n| n.as_str())
    }
}

/// A conversation, without its lines.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Chat {
    /// The friend.
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// So many messages the user has not seen.
    #[serde(deserialize_with = "lenient_u32")]
    pub unread: u32,
    /// When the last one came, in seconds since 1970.
    #[serde(deserialize_with = "lenient_i64")]
    pub at: i64,
    /// What it said (raw, see [`crate::friends::plain`]).
    #[serde(deserialize_with = "lenient_string")]
    pub said: String,
    /// The user wrote it.
    pub mine: bool,
    /// The friend is typing now.
    pub typing: bool,
}

/// One message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Line {
    /// Tells it apart from the others of the conversation.
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// The user wrote it.
    pub mine: bool,
    /// When, in seconds since 1970.
    #[serde(deserialize_with = "lenient_i64")]
    pub at: i64,
    /// Raw, see [`crate::friends::plain`].
    #[serde(deserialize_with = "lenient_string")]
    pub text: String,
    /// `sent`, `sending`, `failed`.
    #[serde(deserialize_with = "lenient_string")]
    pub is: String,
}

/// A conversation that is on the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Open {
    /// The friend.
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// Its lines were read.
    pub ready: bool,
    /// They are being read.
    pub loading: bool,
    /// There are older ones.
    pub more: bool,
    /// The oldest first.
    #[serde(deserialize_with = "list")]
    pub lines: Vec<Line>,
}

/// A friend asks the user into their game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Invite {
    /// The friend.
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// The game.
    #[serde(deserialize_with = "lenient_u32")]
    pub app: u32,
    /// Its name.
    #[serde(deserialize_with = "lenient_string")]
    pub game: String,
    /// When, in seconds since 1970.
    #[serde(deserialize_with = "lenient_i64")]
    pub at: i64,
    /// It runs on their PC, and the user plays along over the internet.
    pub stream: bool,
}

/// The game the user is in, as Steam knows it (add-on 0.4.0).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Play {
    /// Its number, 0 when it is none of Steam's.
    #[serde(deserialize_with = "lenient_u32")]
    pub app: u32,
    /// Its name.
    #[serde(deserialize_with = "lenient_string")]
    pub game: String,
    /// Friends can be asked into it from their own PC.
    pub invite: bool,
    /// They can play along in the user's own copy, over the internet.
    pub stream: bool,
}

/// Somebody was asked into that game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The friend.
    #[serde(deserialize_with = "lenient_string")]
    pub id: String,
    /// `invite`, `stream`.
    #[serde(deserialize_with = "lenient_string")]
    pub how: String,
    /// When, in seconds since 1970; 0 = not known.
    #[serde(deserialize_with = "lenient_i64")]
    pub at: i64,
    /// They play along now (only of a stream).
    #[serde(rename = "in")]
    pub along: bool,
}

/// A pop-up of Steam that was stopped.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Note {
    /// Rises by one with each.
    #[serde(deserialize_with = "lenient_u64")]
    pub n: u64,
    /// Steam's number for what it is.
    #[serde(rename = "type", deserialize_with = "lenient_u32")]
    pub number: u32,
    /// The kind (the table in `docs/steam-friends.md`).
    #[serde(deserialize_with = "lenient_string")]
    pub kind: String,
    /// When, in ms since 1970.
    #[serde(deserialize_with = "lenient_u64")]
    pub at: u64,
    /// Who it is about, a Steam id.
    #[serde(deserialize_with = "lenient_string")]
    pub who: String,
    /// Their name.
    #[serde(deserialize_with = "lenient_string")]
    pub name: String,
    /// Steam's hash of their picture.
    #[serde(deserialize_with = "lenient_string")]
    pub face: String,
    /// The game it is about.
    #[serde(deserialize_with = "lenient_u32")]
    pub app: u32,
    /// Its name.
    #[serde(deserialize_with = "lenient_string")]
    pub game: String,
    /// Steam's own words, where it sends some.
    #[serde(deserialize_with = "lenient_string")]
    pub title: String,
    /// See [`Note::title`]; of a message what it says (raw).
    #[serde(deserialize_with = "lenient_string")]
    pub text: String,
    /// A picture: an address, or a path on Steam's own server.
    #[serde(deserialize_with = "lenient_string")]
    pub pic: String,
    /// It was said in a group chat.
    pub group: bool,
    /// An invitation into a game that runs on their PC.
    pub stream: bool,
    /// How far an achievement is: now, and the whole way.
    pub progress: Option<(f64, f64)>,
    /// How many, or how much is left.
    #[serde(deserialize_with = "lenient_u32")]
    pub count: u32,
}

/// The add-on did an order, or could not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Ack {
    /// [`Outbox::order`]'s answer.
    #[serde(deserialize_with = "lenient_string")]
    pub n: String,
    /// It was done.
    pub ok: bool,
    /// Why not, in one word.
    #[serde(deserialize_with = "lenient_string")]
    pub why: String,
}

/// All the add-on says.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Social {
    /// The version of the file (1); 0: there is none.
    #[serde(deserialize_with = "lenient_u32")]
    pub v: u32,
    /// Another one each time Steam starts.
    #[serde(deserialize_with = "lenient_string")]
    pub boot: String,
    /// `ready`, `loading`, `offline`, `signed-out`, `blocked`, `idle`.
    #[serde(deserialize_with = "lenient_string")]
    pub state: String,
    /// The user.
    #[serde(deserialize_with = "or_none")]
    pub me: Person,
    /// Their friends, in no order.
    #[serde(deserialize_with = "list")]
    pub friends: Vec<Person>,
    /// Who asks to be one.
    #[serde(deserialize_with = "list")]
    pub requests: Vec<Person>,
    /// The conversations.
    #[serde(deserialize_with = "list")]
    pub chats: Vec<Chat>,
    /// Those on the screen.
    #[serde(deserialize_with = "list")]
    pub open: Vec<Open>,
    /// The invitations that stand.
    #[serde(deserialize_with = "list")]
    pub invites: Vec<Invite>,
    /// The game the user is in.
    pub play: Option<Play>,
    /// Who was asked into it; `None`: the add-on is from before it could ask anybody.
    #[serde(deserialize_with = "some_list")]
    pub asked: Option<Vec<Asked>>,
    /// The last pop-ups that were stopped, the oldest first.
    #[serde(deserialize_with = "list")]
    pub notes: Vec<Note>,
    /// The last orders that were done.
    #[serde(deserialize_with = "list")]
    pub acks: Vec<Ack>,
}

/// Reads [`FILE`] whenever it is another one.
#[derive(Debug, Default)]
pub struct Reader {
    dir: PathBuf,
    /// the file as it was read last: its time and its length
    seen: Option<(SystemTime, u64)>,
}

impl Reader {
    /// Of this folder ([`dir`]).
    pub fn new(dir: &Path) -> Reader {
        Reader {
            dir: dir.into(),
            seen: None,
        }
    }

    /// What it says, when that changed since the last look; once empty when the file is gone. A file that cannot be read
    /// changes nothing.
    pub fn look(&mut self) -> Option<Social> {
        let file = self.dir.join(FILE);
        let Ok(m) = std::fs::metadata(&file) else {
            return self.seen.take().map(|_| Social::default());
        };
        let is = (m.modified().ok()?, m.len());
        if self.seen == Some(is) {
            return None;
        }
        let text = std::fs::read_to_string(&file).ok()?;
        self.seen = Some(is);
        serde_json::from_str(&text)
            .inspect_err(|e| tracing::warn!("steam friends: {FILE}: {e}"))
            .ok()
    }
}

/// Who asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// The console: the only one that takes pop-ups.
    Console,
    /// The overlay over a game.
    Overlay,
}

impl From {
    fn file(self) -> &'static str {
        match self {
            From::Console => "ask-console.json",
            From::Overlay => "ask-overlay.json",
        }
    }
}

/// What Foyer wants of the add-on as long as it says so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wants {
    /// The kinds of pop-ups Foyer draws itself.
    pub takes: Vec<&'static str>,
    /// Steam says nothing when a controller comes or goes: as long as Foyer runs, in front or not.
    pub pads: bool,
    /// Who plays along is wanted, now and then: the file says nothing of it, that it is there is enough.
    pub minds: bool,
    /// A page with friends is on the screen: changes are wanted at once.
    pub watch: bool,
    /// The conversations are shown: their last words are wanted.
    pub chats: bool,
    /// The friend whose conversation is on the screen: its lines are wanted, and it counts as read.
    pub open: String,
    /// So often older lines were asked for.
    pub older: u32,
    /// When the user typed last, in ms since 1970; 0 = not now.
    pub typing: u64,
}

impl Wants {
    /// Nothing at all.
    fn nothing(&self) -> bool {
        self.rests() && !self.pads
    }

    /// Nothing the add-on has to work for.
    fn rests(&self) -> bool {
        self.takes.is_empty() && !self.minds && !self.watch && self.open.is_empty()
    }
}

/// Something the user did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    n: String,
    at: u64,
    /// `send`, `join`, `invite`, `stream`, `unstream`, `accept`, `ignore`, `status`, `steam-chat`, `try`.
    pub what: &'static str,
    /// Whom it is about.
    pub who: String,
    /// The words of `send`, the word of `status` or `try`, the game's number of `invite` and `stream`.
    pub text: String,
}

impl Order {
    /// What [`Outbox::order`] answered.
    pub fn id(&self) -> &str {
        &self.n
    }
}

/// How an order ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// The order.
    pub order: Order,
    /// "" = it was done, else why not, in one word ("late": the add-on did not answer).
    pub why: String,
}

/// Foyer's file for the add-on.
#[derive(Debug)]
pub struct Outbox {
    file: PathBuf,
    from: From,
    wants: Wants,
    orders: Vec<Order>,
    /// when the file was written last; `None`: it is not there
    written: Option<Instant>,
    changed: bool,
    count: u64,
}

impl Outbox {
    /// In this folder ([`dir`]).
    pub fn new(dir: &Path, from: From) -> Outbox {
        Outbox {
            file: dir.join(from.file()),
            from,
            wants: Wants::default(),
            orders: vec![],
            written: None,
            changed: false,
            count: 0,
        }
    }

    /// This is wanted from now on.
    pub fn want(&mut self, w: Wants) {
        if self.wants != w {
            self.wants = w;
            self.changed = true;
        }
    }

    /// What is wanted now.
    pub fn wants(&self) -> &Wants {
        &self.wants
    }

    /// The user did this. The answer tells it apart ([`Outbox::orders`]).
    pub fn order(&mut self, what: &'static str, who: &str, text: &str) -> String {
        self.count += 1;
        let at = now_ms();
        let from = match self.from {
            From::Console => "c",
            From::Overlay => "o",
        };
        let n = format!("{from}-{}-{at}-{}", std::process::id(), self.count);
        self.orders.push(Order {
            n: n.clone(),
            at,
            what,
            who: who.into(),
            text: text.into(),
        });
        self.changed = true;
        n
    }

    /// The orders that are on their way, the oldest first.
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// The add-on says what it did: those orders leave the file. One without an answer for [`ORDER_MS`] is given up.
    pub fn settle(&mut self, acks: &[Ack], now_ms: u64) -> Vec<Done> {
        let mut done = vec![];
        self.orders.retain(|o| {
            let why = match acks.iter().find(|a| a.n == o.n) {
                Some(a) if a.ok => String::new(),
                Some(a) if a.why.is_empty() => "failed".into(),
                Some(a) => a.why.clone(),
                None if now_ms.saturating_sub(o.at) > ORDER_MS => "late".into(),
                None => return true,
            };
            done.push(Done {
                order: o.clone(),
                why,
            });
            false
        });
        self.changed |= !done.is_empty();
        done
    }

    /// Writes the file when something changed or [`BEAT`] is over; takes it away when nothing is wanted any more.
    pub fn beat(&mut self, now: Instant) {
        if self.wants.nothing() && self.orders.is_empty() {
            self.stop();
            return;
        }
        let due = self
            .written
            .is_none_or(|t| now.saturating_duration_since(t) >= BEAT);
        if !due && !self.changed {
            return;
        }
        let w = &self.wants;
        let orders = self.orders.iter().map(|o| {
            serde_json::json!({ "n": o.n, "at": o.at, "do": o.what, "who": o.who, "text": o.text })
        });
        let mut v = serde_json::json!({
            "v": 1, "at": now_ms(), "watch": w.watch, "chats": w.chats, "open": w.open, "older": w.older,
            "typing": w.typing, "cmds": orders.collect::<Vec<_>>(),
        });
        if self.from == From::Console {
            v["takes"] = w.takes.as_slice().into();
            v["pads"] = w.pads.into();
            v["rest"] = (w.rests() && self.orders.is_empty()).into();
        }
        let write = || {
            // (the folder is the add-on's: only when Steam was here since the computer started is there one)
            let dir = self.file.parent().unwrap_or(Path::new("."));
            std::fs::create_dir_all(dir)?;
            private(&self.file)?;
            replace(&self.file, &v.to_string())
        };
        if let Err(e) = write() {
            tracing::warn!("steam friends: {}: {e}", self.file.display());
        }
        // (tried again with the next beat, not at every look)
        self.written = Some(now);
        self.changed = false;
    }

    /// When [`Outbox::beat`] has something to do next; `None`: never, nothing is wanted.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        if self.wants.nothing() && self.orders.is_empty() {
            return self.written.map(|_| now);
        }
        match self.written {
            Some(t) if !self.changed => Some(t + BEAT),
            _ => Some(now),
        }
    }

    /// Nothing is wanted any more: the file goes, and with it what the add-on does for it.
    pub fn stop(&mut self) {
        if self.written.take().is_some()
            && let Err(e) = std::fs::remove_file(&self.file)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("steam friends: {}: {e}", self.file.display());
        }
    }
}

impl Drop for Outbox {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Words of a chat go into this file: nobody else may read it (the folder is the user's alone; this holds without that, too).
fn private(file: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let Some(dir) = file.parent() else {
        return Ok(());
    };
    let is = std::fs::metadata(dir)?.permissions();
    if is.mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "social_tests.rs"]
mod tests;
