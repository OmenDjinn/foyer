//! The cards of the guide (Theme API 1.49, `GuideMenu.cards`): what there is to tell right now, one card each, with the words
//! made here. The game that runs, the song another player has loaded, what is downloading, the game's newest capture, its news, and the
//! games played last.
//!
//! The overlay over a game knows two of them itself (the game, its captures). The rest is the console's: it writes them to
//! [`path`] ([`CardsFile`]) whenever it writes the snapshot, and again while a download moves under an open overlay. A file of its
//! own, so that a moving download does not write the whole guide again. The console's own guide shows the same cards.
//!
//! No toolkit and no system in here: a picture is a path, and a host may have a better one for a card (it asks by `kind`).
//! SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::captures::{self, Capture, Kind};
use crate::downloads::{self as dl, Record, State};
use crate::guide::{self, GuideContext, GuideFacts, RunningFacts};
use crate::guide_pictures::{Shape, Size, Sizes};
use crate::ui_words::{self, tr};

/// `GuideCard.kind` of the game that runs.
pub const PLAYING: &str = "playing";
/// `GuideCard.kind` of the song that a music player on this computer has loaded.
pub const MUSIC: &str = "music";
/// `GuideCard.kind` of a download that moves.
pub const DOWNLOAD: &str = "download";
/// `GuideCard.kind` of the newest capture of the game.
pub const CAPTURES: &str = "captures";
/// `GuideCard.kind` of a news item of the game.
pub const NEWS: &str = "news";
/// `GuideCard.kind` of a game that was played before.
pub const GAME: &str = "game";

/// `Actions.invoke(OPEN_GAME, key)`: the page of that game (it is never started).
pub const OPEN_GAME: &str = "nav.game";
/// `Actions.invoke(OPEN_SHARE, "")`: the Share part of this guide.
pub const OPEN_SHARE: &str = "nav.share";
/// `Actions.invoke(OPEN_DOWNLOADS, "")`: the page of the downloads.
pub const OPEN_DOWNLOADS: &str = "nav.downloads";

/// `Actions.invoke(MUSIC_TOGGLE, "")`: the music player goes on, or stops for a while. The guide stays up, as with the two after it.
pub const MUSIC_TOGGLE: &str = "music.toggle";
/// The song after this one.
pub const MUSIC_NEXT: &str = "music.next";
/// The song before this one.
pub const MUSIC_PREVIOUS: &str = "music.previous";

/// What the music player is told by this id; `None`: the id is none of the music.
pub fn music_id(id: &str) -> Option<&'static str> {
    [MUSIC_TOGGLE, MUSIC_NEXT, MUSIC_PREVIOUS]
        .into_iter()
        .find(|m| *m == id)
}

/// The most cards of each kind the guide gets.
pub const DOWNLOADS_MOST: usize = 2;
/// See [`DOWNLOADS_MOST`].
pub const NEWS_MOST: usize = 2;
/// See [`DOWNLOADS_MOST`].
pub const GAMES_MOST: usize = 6;

/// What can be done with an opened card: a row of `GuideCard.rows`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CardRow {
    /// For `Actions.invoke(id, card.key)`.
    pub id: String,
    /// What the row says.
    pub label: String,
    /// The name of its sign.
    pub icon: String,
}

impl Card {
    /// There is something to read or to choose: A opens it.
    pub fn opens(&self) -> bool {
        !self.rows.is_empty() || !self.text.is_empty()
    }

    /// Its wide picture is needed: it opens, or it is the newest capture, which a theme may show large before the others. The cover of a
    /// song is square and nothing of it is cut off: it has none.
    pub fn has_wide(&self) -> bool {
        self.kind != MUSIC && (self.opens() || self.kind == CAPTURES)
    }

    /// What is made of its picture where a theme draws cards this large: a song's cover is a square, as wide as a card is.
    pub fn shape(&self, card: Option<Size>) -> Shape {
        match card {
            Some((w, _)) if self.kind == MUSIC => Shape::Fill(w, w),
            size => Shape::of(size),
        }
    }
}

impl CardRow {
    fn new(id: &str, label: &str, icon: &str) -> CardRow {
        CardRow {
            id: id.into(),
            label: tr(label),
            icon: icon.into(),
        }
    }
}

/// One card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    /// What a theme tells cards apart by.
    pub id: String,
    /// [`PLAYING`], [`MUSIC`], [`DOWNLOAD`], [`CAPTURES`], [`NEWS`] or [`GAME`].
    pub kind: String,
    /// The small line over the title.
    pub head: String,
    /// The title.
    pub title: String,
    /// The line under it.
    pub line: String,
    /// What there is to read once the card is opened.
    pub text: String,
    /// The name of its sign.
    pub icon: String,
    /// The file its picture is made of (`guide_pictures`); a clip is one, too.
    pub picture: Option<PathBuf>,
    /// The file its wide picture is made of; none: of `picture`.
    pub wide: Option<PathBuf>,
    /// How far it is, 0..1; negative: it has no progress.
    pub progress: f32,
    /// What A does on a card that has nothing to open: `Actions.invoke(action, key)`.
    pub action: String,
    /// The game it is about.
    pub key: String,
    /// What can be done with it, once it is opened.
    pub rows: Vec<CardRow>,
    /// The capture it shows ([`captures::id`]), on the card of the newest one only.
    pub capture: String,
}

impl Default for Card {
    fn default() -> Self {
        Card {
            id: String::new(),
            kind: String::new(),
            head: String::new(),
            title: String::new(),
            line: String::new(),
            text: String::new(),
            icon: String::new(),
            picture: None,
            wide: None,
            progress: -1.0,
            action: String::new(),
            key: String::new(),
            rows: Vec::new(),
            capture: String::new(),
        }
    }
}

/// The card of the game that runs. `for_s`: how long already; `played_s`: how long it was played before this time.
pub fn playing(g: &RunningFacts, for_s: Option<i64>, played_s: Option<i64>) -> Card {
    let app = g.kind() == guide::SUBJECT_APP;
    let line = match for_s.map(ui_words::uptime_text) {
        None => String::new(),
        Some(t) if t.is_empty() => tr("Just started"),
        Some(t) if app => format!("{} {t}", tr("Open for")),
        Some(t) => format!("{} {t}", tr("Playing for")),
    };
    let text = match played_s.filter(|s| !app && *s > 0) {
        Some(s) => format!(
            "{} {}",
            ui_words::hours_text(s + for_s.unwrap_or(0)),
            tr("played in all")
        ),
        None => String::new(),
    };
    // the same rows, in the same words, as the guide's own
    let mut rows: Vec<CardRow> = guide::guide_rows(
        GuideContext::InGame,
        &GuideFacts {
            running: Some(g.clone()),
            running_count: 1,
            cards: true,
            ..GuideFacts::default()
        },
    )
    .session
    .iter()
    .filter(|r| r.enabled && (g.can_stop || r.id != guide::QUIT_GAME))
    .map(|r| CardRow::new(&r.id, &r.label, &r.icon))
    .collect();
    // a game of the library has a page (its key is a number), an app and a game nobody knows have none
    if g.id.parse::<i64>().is_ok() {
        let at = rows.len().min(1);
        rows.insert(at, CardRow::new(OPEN_GAME, "Game page", "info"));
    }
    Card {
        id: PLAYING.into(),
        kind: PLAYING.into(),
        head: tr(if app { "Open now" } else { "Playing now" }),
        title: g.name.clone(),
        line,
        text,
        icon: "play-last".into(),
        key: g.id.clone(),
        rows,
        ..Card::default()
    }
}

/// `GuideMenu.foot` (1.53) for the game that runs: the words of its card, with nothing to read and nothing to press.
pub fn foot_playing(g: &RunningFacts, for_s: Option<i64>) -> Card {
    Card {
        text: String::new(),
        rows: Vec::new(),
        ..playing(g, for_s, None)
    }
}

/// `GuideMenu.foot` when nothing runs: the game played last. `played` is when, in the words of the game lists ("Played
/// yesterday"); `seconds` is how long it has been played in all.
pub fn foot_last(key: &str, name: &str, played: &str, seconds: i64) -> Card {
    // the small line already says "Last played"
    let mut when = played.strip_prefix("Played ").unwrap_or(played).chars();
    let mut line: String = when
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(when).collect());
    if seconds >= 60 {
        if !line.is_empty() {
            line.push_str(", ");
        }
        line += &format!("{} {}", ui_words::hours_text(seconds), tr("played"));
    }
    Card {
        id: GAME.into(),
        kind: GAME.into(),
        head: tr("Last played"),
        title: name.into(),
        line,
        key: key.into(),
        ..Card::default()
    }
}

/// How far a song was when the host heard of it: from this a guide works out where it is now, without hearing more.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SongTime {
    /// How far it was, in milliseconds.
    pub at_ms: u64,
    /// When that was ([`clock_ms`]).
    pub seen_ms: u64,
    /// How long the song is; 0 = nobody says.
    pub length_ms: u64,
    /// It goes on.
    pub playing: bool,
}

/// The time of day in milliseconds, the same for the console and the overlay.
pub fn clock_ms() -> u64 {
    let d = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    d.as_millis() as u64
}

impl SongTime {
    /// The part of the song that is over at this time ([`clock_ms`]), 0 to 1; -1 when nobody says how long it is.
    pub fn part(&self, now_ms: u64) -> f32 {
        if self.length_ms == 0 {
            return -1.0;
        }
        let run = match self.playing {
            true => now_ms.saturating_sub(self.seen_ms),
            false => 0,
        };
        ((self.at_ms + run) as f32 / self.length_ms as f32).min(1.0)
    }
}

/// The song a music player on this computer has loaded, as the host heard of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SongFact {
    /// The player ("Spotify").
    pub player: String,
    /// The name of the song.
    pub title: String,
    /// Who plays it.
    pub artist: String,
    /// Where it comes from.
    pub album: String,
    /// Where it is, and whether it sounds now.
    pub time: SongTime,
    /// Its cover on disk.
    pub picture: Option<PathBuf>,
}

/// The card of the song; none while no song is loaded. It is the same card from one song to the next.
pub fn song(s: SongFact) -> Option<Card> {
    if s.title.is_empty() {
        return None;
    }
    let toggle = match s.time.playing {
        true => CardRow::new(MUSIC_TOGGLE, "Pause", "pause"),
        false => CardRow::new(MUSIC_TOGGLE, "Play", "play"),
    };
    Some(Card {
        id: MUSIC.into(),
        kind: MUSIC.into(),
        head: match s.time.playing {
            true => s.player,
            false => format!("{} \u{b7} {}", s.player, tr("Paused")),
        },
        // the album says nothing new where it has the name of the song (a single)
        text: if s.album == s.title {
            String::new()
        } else {
            s.album
        },
        title: s.title,
        line: s.artist,
        icon: "music".into(),
        picture: s.picture,
        progress: s.time.part(clock_ms()),
        rows: vec![
            toggle,
            CardRow::new(MUSIC_NEXT, "Next song", "next"),
            CardRow::new(MUSIC_PREVIOUS, "Previous song", "previous"),
        ],
        ..Card::default()
    })
}

/// The files the two pictures of a card are made of ([`Card::picture`], [`Card::wide`]).
pub type Files = (Option<PathBuf>, Option<PathBuf>);

/// The cards of the downloads that move now. `files` finds the pictures for a `Record.art`.
pub fn downloads(l: &[Record], files: impl Fn(&str) -> Files) -> Vec<Card> {
    l.iter()
        .filter(|r| r.state == State::Active)
        .take(DOWNLOADS_MOST)
        .map(|r| {
            // the file's name, never the address (a signed link carries a key in its query)
            let name = if r.name.is_empty() {
                dl::file_of_url(&r.url)
            } else {
                r.name.clone()
            };
            let more = [r.detail.clone(), dl::size_of_text(r.done, r.total)];
            let (picture, wide) = match r.art.as_str() {
                "" => (None, None),
                art => files(art),
            };
            Card {
                id: format!("{DOWNLOAD}:{}", r.id),
                kind: DOWNLOAD.into(),
                head: tr("Downloading"),
                title: name,
                line: dl::side_text(r),
                text: more
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" \u{b7} "),
                icon: "download".into(),
                picture,
                wide,
                progress: r.progress(),
                rows: vec![CardRow::new(OPEN_DOWNLOADS, "Open Downloads", "download")],
                ..Card::default()
            }
        })
        .collect()
}

/// A news item, in the words of the host that read it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewsFact {
    /// What tells it apart.
    pub key: String,
    /// Its title.
    pub title: String,
    /// What it says.
    pub text: String,
    /// "2 December \u{b7} Steam".
    pub byline: String,
    /// "New", "Popular", or nothing.
    pub flag: String,
    /// Its picture on disk.
    pub picture: Option<PathBuf>,
}

/// The cards of the news of the game `key`, the newest first. One that came without a picture has one of the game (`of_game`): its wide
/// picture, and its cover for the next one, so that no two that stand side by side are the same.
pub fn news(key: &str, l: Vec<NewsFact>, of_game: &Files) -> Vec<Card> {
    let (cover, wide) = of_game;
    let mut spare = [(wide, wide), (cover, wide)]
        .into_iter()
        .filter(|f| f.0.is_some());
    l.into_iter()
        .filter(|n| !n.title.is_empty())
        .take(NEWS_MOST)
        .map(|n| {
            let (picture, wide) = match n.picture {
                Some(p) => (Some(p), None),
                None => spare
                    .next()
                    .map_or((None, None), |(p, w)| (p.clone(), w.clone())),
            };
            Card {
                id: format!("{NEWS}:{}", n.key),
                kind: NEWS.into(),
                head: if n.flag.is_empty() {
                    tr("News")
                } else {
                    n.flag
                },
                title: n.title,
                line: n.byline,
                text: n.text,
                icon: "news".into(),
                picture,
                wide,
                key: key.into(),
                ..Card::default()
            }
        })
        .collect()
}

/// The card of a game that was played before. `last`: when, in words ("Last played yesterday").
pub fn game(key: &str, name: &str, last: &str, picture: Option<PathBuf>) -> Card {
    Card {
        id: format!("{GAME}:{key}"),
        kind: GAME.into(),
        head: tr("Recently played"),
        title: name.into(),
        line: last.into(),
        icon: "game".into(),
        picture,
        action: OPEN_GAME.into(),
        key: key.into(),
        ..Card::default()
    }
}

/// The card of the newest capture of the game that runs.
pub fn capture(c: &Capture, now: SystemTime) -> Card {
    Card {
        id: CAPTURES.into(),
        kind: CAPTURES.into(),
        head: tr("Captures"),
        title: tr(match c.kind {
            Kind::Clip => "Latest clip",
            Kind::Shot => "Latest screenshot",
        }),
        line: captures::line(c, now),
        icon: match c.kind {
            Kind::Clip => "clip",
            Kind::Shot => "screenshot",
        }
        .into(),
        picture: Some(c.path.clone()),
        action: OPEN_SHARE.into(),
        capture: captures::id(c),
        ..Card::default()
    }
}

/// The place of a kind in the row.
fn place(kind: &str) -> usize {
    [PLAYING, MUSIC, DOWNLOAD, CAPTURES, NEWS, GAME]
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(usize::MAX)
}

/// The cards in the order they stand: the game that runs, the song, what moves, its captures, its news, the games before it. The game
/// that runs is not among those again, and no two have the same id.
pub fn arrange(own: impl IntoIterator<Item = Card>, told: &[Card]) -> Vec<Card> {
    let mut l: Vec<Card> = own.into_iter().collect();
    let running = l
        .iter()
        .find(|c| c.kind == PLAYING)
        .map(|c| c.key.clone())
        .unwrap_or_default();
    l.extend(
        told.iter()
            .filter(|c| c.kind != GAME || running.is_empty() || c.key != running)
            .cloned(),
    );
    l.sort_by_key(|c| place(&c.kind));
    // a theme and both hosts tell them apart by the id
    let mut seen = std::collections::HashSet::new();
    l.retain(|c| seen.insert(c.id.clone()));
    l
}

/// What the console tells the overlay for its cards.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CardsFile {
    /// [`guide::FORMAT_VERSION`].
    pub version: u32,
    /// The game that ran when it was written, as [`RunningFacts::id`].
    pub key: String,
    /// How long that game was played before this time, in seconds.
    pub played_s: Option<i64>,
    /// `Card.picture` of that game.
    pub picture: Option<PathBuf>,
    /// `Card.wide` of that game.
    pub wide: Option<PathBuf>,
    /// The song, the downloads, the news and the games before it.
    pub cards: Vec<Card>,
    /// Where the song is: the progress of its card goes on by itself.
    pub song: SongTime,
}

/// The file of [`CardsFile`].
pub fn path() -> PathBuf {
    guide::runtime_dir().join("cards.json")
}

impl CardsFile {
    /// The cards as they are at this time ([`clock_ms`]): the song goes on, the rest is as it was written.
    pub fn at(&self, now_ms: u64) -> Vec<Card> {
        let mut l = self.cards.clone();
        for c in l.iter_mut().filter(|c| c.kind == MUSIC) {
            c.progress = self.song.part(now_ms);
        }
        l
    }

    /// The pictures a guide with these sizes is going to need: the file, and the shape it is drawn in.
    pub fn pictures(&self, sizes: Sizes) -> Vec<(PathBuf, Shape)> {
        let own = Card {
            picture: self.picture.clone(),
            wide: self.wide.clone(),
            text: PLAYING.into(),
            ..Card::default()
        };
        let mut l = vec![];
        for c in std::iter::once(&own).chain(&self.cards) {
            let Some(p) = &c.picture else { continue };
            l.push((p.clone(), c.shape(sizes.card)));
            if let (true, Some(w)) = (c.has_wide(), sizes.wide) {
                l.push((c.wide.as_ref().unwrap_or(p).clone(), Shape::of(Some(w))));
            }
        }
        l
    }

    /// Write atomically.
    pub fn write(&self, path: &Path) -> crate::Result<()> {
        guide::write_json(
            path,
            &CardsFile {
                version: guide::FORMAT_VERSION,
                ..self.clone()
            },
        )
    }

    /// Read; a file of another version is an error.
    pub fn read(path: &Path) -> crate::Result<CardsFile> {
        guide::read_json(path)
    }

    /// The cards for the game `key`: the news of another game are not told over this one.
    pub fn of(mut self, key: &str) -> CardsFile {
        if self.key != key {
            self.cards.retain(|c| c.kind != NEWS);
            self.played_s = None;
            (self.picture, self.wide) = (None, None);
        }
        self
    }
}

#[cfg(test)]
#[path = "guide_cards_tests.rs"]
mod tests;
