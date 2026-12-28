//! What InputPlumber is told about the games people play.
//!
//! A running game keeps the gamepad of a controller that lost its connection, and a game that only knows Xbox
//! controllers has nothing else ([`Playing`]). InputPlumber goes by what it was told last as long as this program is
//! there, and by the processes of the game after that.

use std::pin::pin;
use std::sync::{LazyLock, Once};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::future::{Either, select};
use tokio::sync::watch;
use tokio::time::timeout;
use zbus::fdo::{self, DBusProxy};
use zbus::{Connection, Proxy};

use crate::activate::es;
use crate::bus;
use crate::inputplumber::{DEST, manager};

/// A name in `LcoFeatures`: this InputPlumber removes the pads without a device by itself. While a game runs it
/// keeps them, so that the controller that comes back is the same one to the game.
pub(crate) const KEEPS_PLAYERS: &str = "waiting-players";
/// A name in `LcoFeatures`: this InputPlumber can give everybody another type of gamepad for a game.
pub(crate) const CHANGES_TYPES: &str = "game-type";

const XBOX_CONTROLLER: &str = "xb360";
/// InputPlumber gives up after five seconds itself.
const PATIENCE: Duration = Duration::from_secs(7);
const FIRST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);

/// What people play, as far as InputPlumber has to know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Playing {
    /// A game runs, or is on its way and may look for controllers any moment.
    pub is_on: bool,
    /// It only knows Xbox controllers.
    pub is_xbox_only: bool,
    /// Once this program is gone, the game counts as running until the last one of these has ended.
    pub processes: Vec<u32>,
}

struct Talk {
    newest: Playing,
    /// What InputPlumber has dealt with, or cannot be told. None while it is at it.
    settled: Option<Playing>,
}

impl Talk {
    fn is_settled(&self) -> bool {
        self.settled.as_ref() == Some(&self.newest)
    }
}

static TALK: LazyLock<watch::Sender<Talk>> = LazyLock::new(|| {
    watch::Sender::new(Talk {
        newest: Playing::default(),
        settled: Some(Playing::default()),
    })
});

/// Tells InputPlumber, unless it is what was told last. Does not wait; nothing in test mode.
pub fn tell(playing: Playing) {
    if crate::fakes_required() {
        return;
    }
    let is_news = TALK.send_if_modified(|talk| {
        let is_news = talk.newest != playing;
        talk.newest = playing;
        is_news
    });
    if is_news {
        static START: Once = Once::new();
        START.call_once(|| bus::spawn(keep_talking()));
    }
}

/// Calls `f` as soon as everybody has the controller that the game of the last [`tell`] knows, or cannot get it. That
/// takes a few seconds at most.
pub fn when_settled(f: impl FnOnce() + Send + 'static) {
    if crate::fakes_required() {
        return f();
    }
    let mut talk = TALK.subscribe();
    bus::spawn(async move {
        if timeout(PATIENCE, talk.wait_for(Talk::is_settled))
            .await
            .is_err()
        {
            tracing::warn!("inputplumber: no answer about the controllers of the game");
        }
        f();
    });
}

async fn keep_talking() {
    loop {
        if let Err(e) = talk_over_bus().await {
            tracing::warn!("inputplumber: cannot be told about games: {e}");
        }
        let _ = timeout(LONGEST_PAUSE, settle_everything()).await;
    }
}

/// Without a bus, there is no answer to wait for.
async fn settle_everything() {
    let mut talk = TALK.subscribe();
    while talk.wait_for(|talk| !talk.is_settled()).await.is_ok() {
        TALK.send_modify(|talk| talk.settled = Some(talk.newest.clone()));
    }
}

/// Goes on for as long as there is a bus.
async fn talk_over_bus() -> Result<(), String> {
    let c = Connection::system().await.map_err(es)?;
    let dbus = DBusProxy::new(&c).await.map_err(es)?;
    let owners = dbus.receive_name_owner_changed_with_args(&[(0, DEST)]);
    let mut starts = Box::pin(owners.await.map_err(es)?.filter_map(|change| async move {
        let is_start = change.args().ok()?.new_owner().is_some();
        is_start.then_some(())
    }));
    let mut talk = TALK.subscribe();
    // For InputPlumber, there is no game until this connection speaks of one.
    TALK.send_modify(|talk| talk.settled = Some(Playing::default()));
    let mut pause = FIRST_PAUSE;
    loop {
        let (playing, is_news) = {
            let talk = talk.borrow_and_update();
            (talk.newest.clone(), !talk.is_settled())
        };
        let mut next_try = Duration::MAX;
        if is_news {
            // Nobody waits for this one.
            TALK.send_if_modified(|talk| {
                talk.settled = None;
                false
            });
            let answer = timeout(bus::CALL_TIMEOUT, tell_once(&c, &playing)).await;
            let answer = answer.unwrap_or_else(|_| Err("no answer".to_owned()));
            let is_there = match &answer {
                Ok(_) => true,
                Err(_) => dbus.name_has_owner(DEST.try_into().map_err(es)?).await == Ok(true),
            };
            match answer {
                Ok(true) => tracing::info!("inputplumber: knows about {playing:?}"),
                Ok(false) => {
                    tracing::warn!("inputplumber: not the right controllers for {playing:?}")
                }
                // It has its name on the bus for a moment before it can be spoken to.
                Err(e) if is_there => {
                    tracing::info!("inputplumber: not told about {playing:?} yet: {e}");
                    next_try = pause;
                    pause = (pause * 2).min(LONGEST_PAUSE);
                }
                Err(_) => {}
            }
            if next_try == Duration::MAX {
                pause = FIRST_PAUSE;
                TALK.send_modify(|talk| talk.settled = Some(playing));
                continue;
            }
        }
        let news = pin!(talk.changed());
        match timeout(next_try, select(news, starts.next())).await {
            Err(_) | Ok(Either::Left(_)) => {}
            // One that has just started does not know of any game.
            Ok(Either::Right((Some(()), _))) => {
                pause = FIRST_PAUSE;
                TALK.send_modify(|talk| talk.settled = Some(Playing::default()));
            }
            Ok(Either::Right((None, _))) => return Err("the bus is gone".to_owned()),
        }
    }
}

/// Returns false if somebody does not have the controller that the game knows.
async fn tell_once(c: &Connection, playing: &Playing) -> Result<bool, String> {
    let manager = manager(c).await?;
    let features = features(&manager).await.map_err(es)?;
    let can = |name| features.iter().any(|feature| feature == name);
    if can(CHANGES_TYPES) {
        let gamepad_type = if playing.is_xbox_only {
            XBOX_CONTROLLER
        } else {
            ""
        };
        let game = (playing.is_on, gamepad_type, &playing.processes);
        return manager.call("SetGame", &game).await.map_err(es);
    }
    if can(KEEPS_PLAYERS) {
        let answer = manager.set_property("GameRunning", playing.is_on).await;
        answer.map_err(es)?;
    }
    Ok(!playing.is_xbox_only)
}

/// `LcoFeatures`: what our InputPlumber can do and the stock one cannot
async fn features(manager: &Proxy<'_>) -> zbus::Result<Vec<String>> {
    match manager.get_property("LcoFeatures").await {
        Err(zbus::Error::FDO(e)) if matches!(*e, fdo::Error::UnknownProperty(_)) => Ok(vec![]),
        features => features,
    }
}
