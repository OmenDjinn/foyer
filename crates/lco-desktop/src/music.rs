//! The music player on this computer that plays Spotify: its own program, or the Soloist bridge, which also knows the
//! user's playlists. Over MPRIS; nothing is signed in to here and no key or token is seen.

use crate::bus;
use futures_util::{Stream, StreamExt};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, Proxy};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
/// The bridge first: it has the lists.
const NAMES: [&str; 2] = [SOLOIST, "org.mpris.MediaPlayer2.spotify"];
const SOLOIST: &str = "org.mpris.MediaPlayer2.soloist";
const BRIDGE: &str = "org.chorus.Soloist";
/// Set by a hidden test run: the address of its own bus. There the user's is never asked.
const ENV_BUS: &str = "LCO_MUSIC_BUS";

/// What is repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[derive(Debug, Clone, PartialEq, Default)]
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
    pub length: Duration,
    /// how far it was at `seen`
    pub position: Duration,
    /// when this was read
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// `spotify:track:…`
    pub uri: String,
    /// its title
    pub name: String,
    /// who sings it
    pub artist: String,
    /// how long it lasts
    pub length: Duration,
    /// the address of its cover
    pub image: String,
}

/// What the player is told.
#[derive(Debug, Clone, PartialEq)]
pub enum Tell {
    /// play, or stop for a while
    Toggle,
    /// the song after this one
    Next,
    /// the one before
    Previous,
    /// a place in the song
    Seek(Duration),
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
#[derive(Debug, Clone, PartialEq)]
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

type Said = Arc<dyn Fn(News) + Send + Sync>;

/// A music player that can be told something.
pub trait Player: Send + Sync {
    /// Does not wait; what comes of it is said.
    fn tell(&self, t: Tell);
    /// Asks for the playlists.
    fn lists(&self);
    /// Asks for the songs of a playlist.
    fn songs(&self, list: &str);
}

/// Which bus is listened to: nobody's, the user's own, or the one with this address.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Hear {
    Nobody,
    Session,
    Own(String),
}

/// In a test run or a trial only the bus that is named for it.
fn hear(get: &dyn Fn(&str) -> Option<String>) -> Hear {
    let own = get(ENV_BUS).filter(|a| !a.is_empty());
    if crate::fakes_required_with(get) && !(own.is_some() && crate::sandboxed_with(get)) {
        return Hear::Nobody;
    }
    own.map_or(Hear::Session, Hear::Own)
}

/// Begins to listen, in the environment given ([`crate::env_for`]). In a test run or a trial only to the bus that is
/// named for it: otherwise there is no player, and no connection is opened.
pub fn start(
    get: &dyn Fn(&str) -> Option<String>,
    said: impl Fn(News) + Send + Sync + 'static,
) -> Box<dyn Player> {
    let said: Said = Arc::new(said);
    let own = match hear(get) {
        Hear::Nobody => return Box::new(Fake::new(said)),
        Hear::Session => None,
        Hear::Own(address) => Some(address),
    };
    let c = Arc::new(tokio::sync::OnceCell::new());
    let me = Real {
        said: said.clone(),
        conn: c.clone(),
        own: own.clone(),
        name: Arc::default(),
    };
    let name = me.name.clone();
    bus::spawn(async move {
        if let Err(e) = watch(&c, own, &name, &said).await {
            tracing::info!("no music player is heard: {e}");
        }
    });
    Box::new(me)
}

type Cell = Arc<tokio::sync::OnceCell<Connection>>;

async fn connection(c: &Cell, own: Option<String>) -> zbus::Result<Connection> {
    c.get_or_try_init(|| async {
        match own {
            Some(a) => {
                zbus::connection::Builder::address(a.as_str())?
                    .build()
                    .await
            }
            None => Connection::session().await,
        }
    })
    .await
    .cloned()
}

struct Real {
    said: Said,
    conn: Cell,
    own: Option<String>,
    /// the player that was last read
    name: Arc<Mutex<&'static str>>,
}

impl Real {
    fn run<F>(&self, f: impl FnOnce(Connection, &'static str, Said) -> F + Send + 'static)
    where
        F: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.run_within(bus::CALL_TIMEOUT, f);
    }
    fn run_within<F>(
        &self,
        limit: Duration,
        f: impl FnOnce(Connection, &'static str, Said) -> F + Send + 'static,
    ) where
        F: Future<Output = Result<(), String>> + Send + 'static,
    {
        let (c, own, said) = (self.conn.clone(), self.own.clone(), self.said.clone());
        let name = *self.name.lock().unwrap_or_else(|e| e.into_inner());
        bus::spawn(async move {
            let r = match connection(&c, own).await {
                Ok(c) if !name.is_empty() => tokio::time::timeout(limit, f(c, name, said.clone()))
                    .await
                    .unwrap_or_else(|_| Err("it does not answer".into())),
                Ok(_) => Err("no player is running".into()),
                Err(e) => Err(e.to_string()),
            };
            if let Err(e) = r {
                said(News::Failed(e));
            }
        });
    }
}

impl Player for Real {
    fn tell(&self, t: Tell) {
        self.run(move |c, name, said| async move {
            tell(&c, name, t).await.map_err(|e| e.to_string())?;
            // what it changes it does not always say
            tokio::time::sleep(Duration::from_millis(250)).await;
            let now = read(&c, name).await.map_err(|e| e.to_string())?;
            said(News::Now(Some(Box::new(now))));
            Ok(())
        });
    }
    fn lists(&self) {
        self.run(|c, name, said| async move {
            let l = match name {
                SOLOIST => {
                    let p = proxy(&c, name, BRIDGE).await.map_err(|e| e.to_string())?;
                    let t: String = p
                        .call("GetPlaylists", &())
                        .await
                        .map_err(|e| e.to_string())?;
                    lists_of(&t)
                }
                _ => vec![],
            };
            said(News::Lists(l));
            Ok(())
        });
    }
    fn songs(&self, list: &str) {
        let list = list.to_string();
        // a long playlist comes in pages of a hundred
        self.run_within(SONGS_TIMEOUT, |c, name, said| async move {
            let songs = match name {
                SOLOIST if uri_ok(&list) => {
                    let p = proxy(&c, name, BRIDGE).await.map_err(|e| e.to_string())?;
                    let t: String = p
                        .call("GetTracks", &(list.as_str(),))
                        .await
                        .map_err(|e| e.to_string())?;
                    songs_of(&t)
                }
                _ => None,
            };
            said(News::Songs(list, songs));
            Ok(())
        });
    }
}

const SONGS_TIMEOUT: Duration = Duration::from_secs(45);

async fn proxy<'a>(c: &'a Connection, name: &'a str, face: &'a str) -> zbus::Result<Proxy<'a>> {
    zbus::proxy::Builder::new(c)
        .destination(name)?
        .path(PATH)?
        .interface(face)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
}

async fn tell(c: &Connection, name: &str, t: Tell) -> zbus::Result<()> {
    let p = proxy(c, name, PLAYER).await?;
    match t {
        Tell::Toggle => p.call::<_, _, ()>("PlayPause", &()).await,
        Tell::Next => p.call::<_, _, ()>("Next", &()).await,
        Tell::Previous => p.call::<_, _, ()>("Previous", &()).await,
        Tell::Seek(to) => {
            let now = read(c, name).await?;
            let by = to.as_micros() as i64 - now.position.as_micros() as i64;
            p.call::<_, _, ()>("Seek", &(by,)).await
        }
        Tell::Shuffle(on) => Ok(p.set_property("Shuffle", on).await?),
        Tell::Repeat(a) => {
            let w = match a {
                Again::None => "None",
                Again::Track => "Track",
                Again::List => "Playlist",
            };
            Ok(p.set_property("LoopStatus", w).await?)
        }
        Tell::Volume(v) => Ok(p.set_property("Volume", v.clamp(0.0, 1.0)).await?),
        Tell::Play(uri) if !uri_ok(&uri) => {
            Err(zbus::Error::Failure("not a Spotify address".into()))
        }
        Tell::Play(uri) if name == SOLOIST => {
            let p = proxy(c, name, BRIDGE).await?;
            p.call::<_, _, ()>("PlayUri", &(uri,)).await
        }
        Tell::Play(uri) => p.call::<_, _, ()>("OpenUri", &(uri,)).await,
        Tell::PlayAt(list, song) if !uri_ok(&list) || !uri_ok(&song) => {
            Err(zbus::Error::Failure("not a Spotify address".into()))
        }
        Tell::PlayAt(list, song) if name == SOLOIST => {
            let p = proxy(c, name, BRIDGE).await?;
            p.call::<_, _, ()>("PlayAt", &(list, song)).await
        }
        // others can only be given the song
        Tell::PlayAt(_, song) => p.call::<_, _, ()>("OpenUri", &(song,)).await,
    }
}

fn uri_ok(u: &str) -> bool {
    u.strip_prefix("spotify:").is_some_and(|r| {
        !r.is_empty()
            && r.chars()
                .all(|c| c.is_ascii_alphanumeric() || ":._-".contains(c))
    })
}

async fn read(c: &Connection, name: &str) -> zbus::Result<Now> {
    let p = proxy(c, name, "org.freedesktop.DBus.Properties").await?;
    let all: HashMap<String, OwnedValue> = p.call("GetAll", &(PLAYER,)).await?;
    Ok(now_of(&all, name == SOLOIST))
}

fn plain<'a>(v: &'a Value<'a>) -> &'a Value<'a> {
    match v {
        Value::Value(v) => plain(v),
        v => v,
    }
}
fn text(v: &Value) -> String {
    match plain(v) {
        Value::Str(s) => s.to_string(),
        Value::ObjectPath(p) => p.to_string(),
        // several people play it
        Value::Array(a) => a
            .iter()
            .map(text)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}
/// Programs do not agree on the kind of these numbers.
fn micros(v: &Value) -> Duration {
    Duration::from_micros(match plain(v) {
        Value::I64(n) => (*n).max(0) as u64,
        Value::U64(n) => *n,
        Value::I32(n) => (*n).max(0) as u64,
        Value::U32(n) => u64::from(*n),
        Value::F64(n) => n.max(0.0) as u64,
        _ => 0,
    })
}

fn now_of(all: &HashMap<String, OwnedValue>, lists: bool) -> Now {
    let get = |k: &str| all.get(k).map(|v| &**v);
    let mut n = Now {
        playing: get("PlaybackStatus").is_some_and(|v| text(v) == "Playing"),
        position: get("Position").map(micros).unwrap_or_default(),
        seen: Some(Instant::now()),
        shuffle: matches!(get("Shuffle").map(plain), Some(Value::Bool(true))),
        again: match get("LoopStatus").map(text).as_deref() {
            Some("Track") => Again::Track,
            Some("Playlist") => Again::List,
            _ => Again::None,
        },
        lists,
        volume: match get("Volume").map(plain) {
            Some(Value::F64(v)) if v.is_finite() => Some(v.clamp(0.0, 1.0)),
            _ => None,
        },
        ..Now::default()
    };
    if let Some(Value::Dict(d)) = get("Metadata").map(plain) {
        for (k, v) in d.iter() {
            match text(k).as_str() {
                "mpris:trackid" => n.track = text(v),
                "xesam:title" => n.title = text(v),
                "xesam:artist" => n.artist = text(v),
                "xesam:album" => n.album = text(v),
                "mpris:artUrl" => n.art = text(v),
                "mpris:length" => n.length = micros(v),
                _ => {}
            }
        }
    }
    if n.title.is_empty() || n.track.ends_with("/NoTrack") {
        n.track = String::new();
    } else if n.track.is_empty() {
        n.track = format!("{} {}", n.title, n.artist);
    }
    n
}

/// The lists in the bridge's words. A line that is not understood is left out.
fn lists_of(t: &str) -> Vec<List> {
    let Ok(serde_json::Value::Array(l)) = serde_json::from_str(t) else {
        return vec![];
    };
    l.iter()
        .filter_map(|v| {
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let uri = s("uri");
            (uri_ok(&uri) && !s("name").is_empty()).then(|| List {
                uri,
                name: s("name"),
                owner: s("owner"),
                tracks: v["tracks"].as_u64().unwrap_or(0) as u32,
                image: s("image"),
                liked: v["liked"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// The songs in the bridge's words; `None` when it says Spotify keeps them back.
fn songs_of(t: &str) -> Option<Vec<Song>> {
    let serde_json::Value::Array(l) = serde_json::from_str(t).ok()? else {
        return None;
    };
    Some(
        l.iter()
            .filter_map(|v| {
                let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
                let uri = s("uri");
                (uri_ok(&uri) && !s("name").is_empty()).then(|| Song {
                    uri,
                    name: s("name"),
                    artist: s("artists"),
                    length: Duration::from_millis(v["duration_ms"].as_u64().unwrap_or(0)),
                    image: s("image"),
                })
            })
            .collect(),
    )
}

/// Sleeps until a player says something, comes or goes.
async fn watch(
    c: &Cell,
    own: Option<String>,
    current: &Mutex<&'static str>,
    said: &Said,
) -> zbus::Result<()> {
    let c = connection(c, own).await?;
    let dbus = zbus::fdo::DBusProxy::new(&c).await?;
    let woke = Arc::new(tokio::sync::Notify::new());
    let hear = |s: Pin<Box<dyn Stream<Item = ()> + Send>>| {
        let woke = woke.clone();
        bus::spawn(s.for_each(move |()| {
            woke.notify_one();
            std::future::ready(())
        }));
    };
    for name in NAMES {
        let p = proxy(&c, name, "org.freedesktop.DBus.Properties").await?;
        hear(Box::pin(
            p.receive_signal("PropertiesChanged").await?.map(|_| ()),
        ));
        let p = proxy(&c, name, PLAYER).await?;
        hear(Box::pin(p.receive_signal("Seeked").await?.map(|_| ())));
        let owner = dbus
            .receive_name_owner_changed_with_args(&[(0, name)])
            .await?;
        hear(Box::pin(owner.map(|_| ())));
    }
    let mut last = None;
    loop {
        let mut found: Option<(&'static str, Now)> = None;
        for name in NAMES {
            let there = dbus.name_has_owner(name.try_into()?).await.unwrap_or(false);
            // one that does not answer is as good as none
            let read = tokio::time::timeout(Duration::from_secs(3), read(&c, name));
            if there
                && let Ok(Ok(n)) = read.await
                && found.as_ref().is_none_or(|f| n.playing && !f.1.playing)
            {
                found = Some((name, n));
            }
        }
        *current.lock().unwrap_or_else(|e| e.into_inner()) = found.as_ref().map_or("", |f| f.0);
        let now = found.map(|f| Box::new(f.1));
        if last.as_ref() != Some(&now) {
            said(News::Now(now.clone()));
            last = Some(now);
        }
        woke.notified().await;
        // several things are said at once
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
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

    #[test]
    fn a_trial_or_a_test_run_never_hears_the_bus_of_the_user() {
        let env = |set: &'static [(&str, &str)]| {
            move |k: &str| {
                let v = set.iter().find(|(n, _)| *n == k)?;
                Some(v.1.to_string())
            }
        };
        assert_eq!(hear(&env(&[])), Hear::Session);
        assert_eq!(hear(&env(&[(crate::ENV_TEST_MODE, "1")])), Hear::Nobody);
        // a bus is named, but nothing says that this is a sandbox
        let named = env(&[(crate::ENV_TEST_MODE, "1"), (ENV_BUS, "unix:path=/x")]);
        assert_eq!(hear(&named), Hear::Nobody);
        // the hidden runs: a home of their own and a bus of their own
        let hidden = env(&[
            (crate::ENV_TEST_MODE, "1"),
            (crate::ENV_SANDBOX_MARKER, "/a/fx"),
            ("HOME", "/a/fx/home"),
            (ENV_BUS, "unix:path=/x"),
        ]);
        assert_eq!(hear(&hidden), Hear::Own("unix:path=/x".into()));
        // what a unit test gives: a trial, and nothing set
        assert_eq!(hear(&crate::env_for(true)), Hear::Nobody);
    }

    #[test]
    fn what_a_player_says() {
        let mut meta: HashMap<&str, Value> = HashMap::new();
        meta.insert("mpris:trackid", Value::from("/com/spotify/track/1"));
        meta.insert("xesam:title", Value::from("A song"));
        meta.insert("xesam:artist", Value::from(vec!["One", "Two"]));
        // the Spotify program says it unsigned
        meta.insert("mpris:length", Value::from(200_000_000_u64));
        let mut all: HashMap<String, OwnedValue> = HashMap::new();
        let mut put = |k: &str, v: Value| {
            all.insert(k.into(), v.try_to_owned().expect("a value"));
        };
        put("PlaybackStatus", Value::from("Paused"));
        put("Position", Value::from(30_000_000_i64));
        put("LoopStatus", Value::from("Playlist"));
        put("Shuffle", Value::from(true));
        put("Volume", Value::from(1.4));
        put("Metadata", Value::from(meta));
        let n = now_of(&all, true);
        assert_eq!(
            (n.title.as_str(), n.artist.as_str()),
            ("A song", "One, Two")
        );
        assert_eq!(n.length, Duration::from_secs(200));
        assert_eq!(n.at(), Duration::from_secs(30));
        assert_eq!((n.playing, n.shuffle, n.again), (false, true, Again::List));
        assert_eq!(n.volume, Some(1.0));
        assert_eq!(now_of(&HashMap::new(), false).track, "");
    }
    #[test]
    fn only_spotify_addresses_are_played() {
        assert!(uri_ok("spotify:playlist:37i9dQZF1DX0"));
        for bad in [
            "",
            "spotify:",
            "file:///etc/passwd",
            "spotify:a b",
            "https://x.y",
        ] {
            assert!(!uri_ok(bad), "{bad}");
        }
    }
    #[test]
    fn the_playlists_of_the_bridge() {
        let l = lists_of(
            r#"[{"uri":"spotify:collection","name":"Liked Songs","tracks":7,"liked":true},
                {"uri":"http://x","name":"no"},{"uri":"spotify:playlist:1"}, 5]"#,
        );
        assert_eq!(l.len(), 1);
        assert!(l[0].liked && l[0].tracks == 7);
        assert!(lists_of("not a list").is_empty());
    }
    #[test]
    fn the_songs_of_a_playlist() {
        let l = songs_of(
            r#"[{"uri":"spotify:track:1","name":"One","artists":"A, B","duration_ms":61000,"image":"https://i/1"},
                {"uri":"spotify:local:x y","name":"no"},{"uri":"spotify:track:2"}, 5]"#,
        )
        .expect("songs");
        assert_eq!(l.len(), 1);
        assert_eq!(
            (l[0].artist.as_str(), l[0].length),
            ("A, B", Duration::from_secs(61))
        );
        // Spotify keeps them back
        assert_eq!(songs_of("null"), None);
        assert_eq!(songs_of("[]"), Some(vec![]));
    }
    #[test]
    fn a_fake_plays_nothing() {
        let f = Fake::new(Arc::new(|_| ()));
        f.tell(Tell::Next);
        assert_eq!(*f.told.lock().expect("it"), [Tell::Next]);
    }
}
