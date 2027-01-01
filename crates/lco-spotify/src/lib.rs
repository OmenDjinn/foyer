//! The player on this computer that plays Spotify, as Foyer hears it and tells it things. Whatever knows such players is the official
//! extension `spotify`: the small program `foyer-spotify` (docs/components.md, "Spotify"). Nothing is signed in to, and no key or
//! token is seen. Here are the words both speak, and Foyer's side ([`Remote`]). SPDX-License-Identifier: GPL-3.0-only

mod remote;
pub use remote::{Health, Remote};

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The name of the part.
pub const ID: &str = "spotify";
/// What the two agree on: [`Ask`] and [`News`], as JSON (`lco_link`).
pub const INTERFACE: (u32, u32) = (1, 0);
/// The version of the program that is built from this.
pub const VERSION: &str = "1.0.0";
/// Where it lies in the part.
pub const PROGRAM: &str = "bin/foyer-spotify";
/// Where the one lies that came with Foyer, from `lib/lutris-console` on.
pub const BESIDE: &str = "spotify/foyer-spotify";
/// The address of the bus to listen to instead of the user's: a hidden test run names its own.
pub const ENV_BUS: &str = "LCO_MUSIC_BUS";

/// Times in thousandths of a second.
mod ms {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::Duration;

    pub fn serialize<S: Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(d.as_millis() as u64)
    }
    pub fn deserialize<'a, D: Deserializer<'a>>(d: D) -> Result<Duration, D::Error> {
        u64::deserialize(d).map(Duration::from_millis)
    }
}

/// What is repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Again {
    /// nothing
    #[default]
    None,
    /// the song
    Track,
    /// the list
    List,
}

/// What the player says of itself.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Now {
    /// it sounds now
    pub playing: bool,
    /// the track's own id; "" when no song is loaded
    pub track: String,
    /// its name
    pub title: String,
    /// who plays it
    pub artist: String,
    /// where it comes from
    pub album: String,
    /// the address of its picture
    pub art: String,
    /// how long it is
    #[serde(with = "ms")]
    pub length: Duration,
    /// how far it was at `seen`
    #[serde(with = "ms")]
    pub position: Duration,
    /// when this was read, or heard
    #[serde(skip)]
    pub seen: Option<Instant>,
    /// songs in any order
    pub shuffle: bool,
    /// what is repeated
    pub again: Again,
    /// the bridge answers: there are playlists
    pub lists: bool,
    /// the player's own loudness, 0 to 1; `None`: it does not say
    pub volume: Option<f64>,
}

impl Now {
    /// How far the song is.
    pub fn at(&self) -> Duration {
        let run = match self.seen {
            Some(t) if self.playing => t.elapsed(),
            _ => Duration::ZERO,
        };
        (self.position + run).min(self.length)
    }
}

/// One of the user's playlists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    /// `spotify:…`
    pub uri: String,
    /// as the user named it
    pub name: String,
    /// whose it is
    pub owner: String,
    /// how many songs; 0 = not known
    pub tracks: u32,
    /// the address of its picture
    pub image: String,
    /// the songs the user likes
    pub liked: bool,
}

/// One song of a playlist.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    /// `spotify:track:…`
    pub uri: String,
    /// its title
    pub name: String,
    /// who sings it
    pub artist: String,
    /// how long it lasts
    #[serde(with = "ms")]
    pub length: Duration,
    /// the address of its cover
    pub image: String,
}

/// What the player is told.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tell {
    /// play, or stop for a while
    Toggle,
    /// the song after this one
    Next,
    /// the one before
    Previous,
    /// a place in the song
    Seek(#[serde(with = "ms")] Duration),
    /// songs in any order, or not
    Shuffle(bool),
    /// what is repeated
    Repeat(Again),
    /// a playlist, an album or a song
    Play(String),
    /// a song of a playlist (first), the playlist going on after it
    PlayAt(String, String),
    /// the player's own loudness, 0 to 1; the computer's stays as it is
    Volume(f64),
}

/// What is heard of the player. Called on another thread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum News {
    /// how it stands now; `None`: no player is running
    Now(Option<Box<Now>>),
    /// the playlists
    Lists(Vec<List>),
    /// the songs of a playlist (first); `None`: Spotify keeps them back, as it does
    /// for other people's playlists
    Songs(String, Option<Vec<Song>>),
    /// something could not be done
    Failed(String),
}

/// What the program is asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ask {
    Tell(Tell),
    /// the user's playlists
    Lists,
    /// the songs of this one
    Songs(String),
}

pub type Said = Arc<dyn Fn(News) + Send + Sync>;

/// A music player that can be told something.
pub trait Player: Send + Sync {
    /// Does not wait; what comes of it is said.
    fn tell(&self, t: Tell);
    /// Asks for the playlists.
    fn lists(&self);
    /// Asks for the songs of a playlist.
    fn songs(&self, list: &str);
    /// The extension was installed, updated or removed: look again which program is in use.
    fn again(&self) {}
}

/// A player without a sound: what it is told is written down.
pub struct Fake {
    said: Said,
    /// all it was told
    pub told: Mutex<Vec<Tell>>,
}

impl Fake {
    /// It says that no player is running.
    pub fn new(said: Arc<dyn Fn(News) + Send + Sync>) -> Fake {
        Fake {
            said,
            told: Mutex::default(),
        }
    }
}

impl Player for Fake {
    fn tell(&self, t: Tell) {
        self.told.lock().unwrap_or_else(|e| e.into_inner()).push(t);
    }
    fn lists(&self) {
        (self.said)(News::Lists(vec![]));
    }
    fn songs(&self, list: &str) {
        (self.said)(News::Songs(list.to_string(), None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json, to_value};

    /// These are the words of interface 1.0: a later program or a later Foyer has to understand them.
    #[test]
    fn the_words_stay() {
        let asks = [
            (Ask::Tell(Tell::Toggle), json!({"tell": "toggle"})),
            (
                Ask::Tell(Tell::Seek(Duration::from_millis(61_500))),
                json!({"tell": {"seek": 61_500}}),
            ),
            (
                Ask::Tell(Tell::Shuffle(true)),
                json!({"tell": {"shuffle": true}}),
            ),
            (
                Ask::Tell(Tell::Repeat(Again::List)),
                json!({"tell": {"repeat": "list"}}),
            ),
            (
                Ask::Tell(Tell::Play("spotify:x".into())),
                json!({"tell": {"play": "spotify:x"}}),
            ),
            (
                Ask::Tell(Tell::PlayAt("spotify:l".into(), "spotify:s".into())),
                json!({"tell": {"playat": ["spotify:l", "spotify:s"]}}),
            ),
            (
                Ask::Tell(Tell::Volume(0.5)),
                json!({"tell": {"volume": 0.5}}),
            ),
            (Ask::Lists, json!("lists")),
            (
                Ask::Songs("spotify:l".into()),
                json!({"songs": "spotify:l"}),
            ),
        ];
        for (a, v) in asks {
            assert_eq!(to_value(&a).unwrap(), v);
            assert_eq!(from_value::<Ask>(v).unwrap(), a);
        }
        let now = Now {
            playing: true,
            track: "t".into(),
            title: "A song".into(),
            artist: "One, Two".into(),
            album: "An album".into(),
            art: "https://i/1".into(),
            length: Duration::from_secs(200),
            position: Duration::from_millis(1_500),
            seen: None,
            shuffle: true,
            again: Again::Track,
            lists: true,
            volume: Some(0.25),
        };
        let song = Song {
            uri: "spotify:s".into(),
            name: "One".into(),
            artist: "A".into(),
            length: Duration::from_secs(61),
            image: String::new(),
        };
        let news = [
            (News::Now(None), json!({"now": null})),
            (
                News::Now(Some(Box::new(now))),
                json!({"now": {"playing": true, "track": "t", "title": "A song", "artist": "One, Two", "album": "An album",
                    "art": "https://i/1", "length": 200_000, "position": 1_500, "shuffle": true, "again": "track", "lists": true,
                    "volume": 0.25}}),
            ),
            (News::Lists(vec![]), json!({"lists": []})),
            (
                News::Songs("spotify:l".into(), None),
                json!({"songs": ["spotify:l", null]}),
            ),
            (
                News::Songs("spotify:l".into(), Some(vec![song])),
                json!({"songs": ["spotify:l", [{"uri": "spotify:s", "name": "One", "artist": "A", "length": 61_000, "image": ""}]]}),
            ),
            (News::Failed("no".into()), json!({"failed": "no"})),
        ];
        for (a, v) in news {
            assert_eq!(to_value(&a).unwrap(), v);
            assert_eq!(from_value::<News>(v).unwrap(), a);
        }
        // one of a later program says more, and one says less
        let n = from_value::<News>(json!({"now": {"title": "A song", "lyrics": []}})).unwrap();
        assert!(matches!(n, News::Now(Some(n)) if n.title == "A song" && !n.playing));
    }

    #[test]
    fn a_fake_plays_nothing() {
        let f = Fake::new(Arc::new(|_| ()));
        f.tell(Tell::Next);
        assert_eq!(*f.told.lock().expect("it"), [Tell::Next]);
    }
}
