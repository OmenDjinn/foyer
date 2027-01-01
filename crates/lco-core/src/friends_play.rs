//! Playing together (Theme API 1.63): the card about one friend with the ways into the user's own game, who was asked into it, and
//! the way into the game of a friend. Which ways there are is Steam's to say ([`crate::social::Play`]); each is only ever taken because
//! the user chose it. SPDX-License-Identifier: GPL-3.0-only

use super::{Effect, Friends, Row, clock_of};
use crate::ui_words::tr;

/// A way on the card, and in the menu of a friend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// "invite", "stream", "unstream".
    pub id: &'static str,
    /// What it is called.
    pub label: String,
    /// What comes of it.
    pub detail: String,
}

impl Way {
    /// Its sign, by the names of the theme's `Lco.icon`.
    pub fn icon(&self) -> &'static str {
        match self.id {
            "stream" => "stream",
            "unstream" => "close",
            _ => "user-plus",
        }
    }
}

/// The card that is open. Its rows are those it was opened with: none comes or moves under the finger of the user.
#[derive(Debug, Clone)]
pub(super) struct Open {
    who: String,
    /// the game they are asked into
    app: u32,
    ways: Vec<&'static str>,
    at: usize,
}

/// The card about playing with one friend.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    /// "Play with Ann".
    pub title: String,
    /// The user's game.
    pub text: String,
    /// At least one.
    pub ways: Vec<Way>,
    /// The one the cursor is on.
    pub cursor: i32,
}

/// Into the game of a friend.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Into {
    /// The friend.
    pub who: String,
    /// Their name.
    pub name: String,
    /// The game's number in Steam.
    pub app: u32,
    /// Its name.
    pub game: String,
    /// It runs on their PC, and the user plays along over the internet: nothing is started here but Steam's own player.
    pub stream: bool,
}

impl Friends {
    /// The ways into the user's game for this friend, none when there are none.
    pub fn ways(&self, id: &str) -> Vec<Way> {
        let way = |id, label: &str, detail: String| Way {
            id,
            label: tr(label),
            detail,
        };
        let Some(r) = self.row_of(id).filter(|_| self.state() == "ready") else {
            return vec![];
        };
        let Some(play) = &self.now.play else {
            return vec![];
        };
        let asked = self.now.asked.iter().flatten().filter(|a| a.id == id);
        let (streams, invited): (Vec<_>, Vec<_>) = asked.partition(|a| a.how == "stream");
        let here = r.state != "offline";
        let mut l = vec![];
        if play.invite && here {
            l.push(match invited.first() {
                Some(a) => way(
                    "invite",
                    "Invite again",
                    format!("{} {}.", tr("You invited them at"), clock_of(a.at)),
                ),
                None => way(
                    "invite",
                    "Invite to your game",
                    tr("They join from their own PC and need the game too."),
                ),
            });
        }
        match streams.first() {
            Some(a) if a.along => l.push(way(
                "unstream",
                "End playing together",
                tr("They play along on your PC now."),
            )),
            Some(_) => l.push(way(
                "unstream",
                "Take the invitation back",
                tr("You asked them to play along on your PC."),
            )),
            None if play.stream && here => l.push(way(
                "stream",
                "Play together on your PC",
                tr("Steam sends your game to them over the internet. They do not need it."),
            )),
            None => {}
        }
        l
    }

    /// "Invited", "Asked to play along", "Plays along"; "" when they were not asked into the game that runs.
    pub(super) fn asked_text(&self, id: &str) -> String {
        let l = self.now.asked.iter().flatten().filter(|a| a.id == id);
        // (the stream says more than the invitation)
        let best = l.max_by_key(|a| (a.how == "stream", a.along));
        best.map_or(String::new(), |a| {
            tr(match (a.how.as_str(), a.along) {
                ("stream", true) => "Plays along",
                ("stream", false) => "Asked to play along",
                _ => "Invited",
            })
        })
    }

    /// The rows of the card. `None`: one of them is not possible any more, or the user is in another game.
    fn card_ways(&self) -> Option<Vec<Way>> {
        let c = self.card.as_ref()?;
        let ways: Vec<_> = (self.ways(&c.who).into_iter())
            .filter(|w| c.ways.contains(&w.id))
            .collect();
        let same = self.now.play.as_ref().is_some_and(|p| p.app == c.app);
        (same && ways.len() == c.ways.len()).then_some(ways)
    }

    pub(super) fn card_view(&self) -> Option<Card> {
        let Open { who, at, .. } = self.card.as_ref()?;
        let ways = self.card_ways()?;
        let last = ways.len().checked_sub(1)?;
        Some(Card {
            title: format!("{} {}", tr("Play with"), self.name_of(who)),
            text: self
                .now
                .play
                .as_ref()
                .map_or(String::new(), |p| p.game.clone()),
            cursor: (*at).min(last) as i32,
            ways,
        })
    }

    /// The card stays only as long as everything on it is possible.
    pub(super) fn settle_card(&mut self) {
        if self.card_ways().is_none() {
            self.card = None;
        }
    }

    /// X on a friend: the card, or why there is none.
    pub(super) fn ask(&mut self, r: &Row) -> Effect {
        if !self.cards && !self.menus {
            return Effect::None;
        }
        let ways = self.ways(&r.id);
        if !ways.is_empty() {
            if !self.cards {
                return Effect::Refused(tr("You can invite them in their menu. Press Start."));
            }
            self.card = Some(Open {
                who: r.id.clone(),
                app: self.now.play.as_ref().map_or(0, |p| p.app),
                ways: ways.iter().map(|w| w.id).collect(),
                at: 0,
            });
            return Effect::Opened;
        }
        let s = &self.now;
        Effect::Refused(match &s.play {
            _ if s.asked.is_none() => {
                tr("The Steam add-on is too old for that. Foyer's settings have a newer one.")
            }
            None => tr("You can invite friends while a game from Steam runs."),
            Some(p) if r.state != "offline" => {
                let game = if p.game.is_empty() {
                    tr("This game")
                } else {
                    p.game.clone()
                };
                format!(
                    "{game} {}",
                    tr("does not let friends in now. Some games do only once you play online.")
                )
            }
            Some(_) => format!("{} {}", r.name, tr("is offline.")),
        })
    }

    pub(super) fn card_key(&mut self, key: &str) -> Effect {
        let Some(c) = self.card_view() else {
            self.card = None;
            return Effect::None;
        };
        let to = match key {
            "up" => c.cursor - 1,
            "down" => c.cursor + 1,
            "activate" => return self.choose_way(c.cursor),
            "back" | "secondary" => {
                self.card = None;
                return Effect::Back;
            }
            _ => return Effect::None,
        };
        match (&mut self.card, usize::try_from(to)) {
            (Some(card), Ok(i)) if i < c.ways.len() => {
                card.at = i;
                Effect::Moved
            }
            _ => Effect::None,
        }
    }

    /// This way of the card is taken (A, or a click on it).
    pub fn choose_way(&mut self, i: i32) -> Effect {
        let ways = self.card_ways().unwrap_or_default();
        let Some(w) = usize::try_from(i).ok().and_then(|i| ways.get(i)) else {
            return Effect::None;
        };
        let Some(card) = self.card.take() else {
            return Effect::None;
        };
        self.go(w.id, &card.who)
    }

    /// "invite", "stream" or "unstream" this friend: the user chose it. What they saw is what goes out: for another game than the one on
    /// the screen the add-on refuses it.
    pub fn go(&mut self, way: &str, id: &str) -> Effect {
        let Some(w) = self.ways(id).into_iter().find(|w| w.id == way) else {
            return self.row_of(id).map_or(Effect::None, |r| {
                let card = self.card.take();
                match self.ask(&r) {
                    Effect::Opened => {
                        // (there are ways, only not this one any more)
                        self.card = card;
                        Effect::Refused(tr("That is not possible any more."))
                    }
                    why => why,
                }
            });
        };
        let app = self.now.play.as_ref().map_or(0, |p| p.app);
        self.order(w.id, id, &app.to_string());
        Effect::Ordered
    }

    /// Into the game of this friend: whoever shows them decides how ([`Friends::join_now`], or through a start of the game).
    pub fn join(&self, id: &str) -> Effect {
        match self.row_of(id) {
            Some(r) if r.joins || r.invites => {
                let i = self.now.invites.iter().find(|i| i.id == id);
                Effect::Join(Into {
                    who: id.into(),
                    name: r.name,
                    app: i.map_or(r.app, |i| i.app),
                    game: i
                        .map(|i| &i.game)
                        .filter(|g| !g.is_empty())
                        .map_or(r.game, Clone::clone),
                    stream: i.is_some_and(|i| i.stream),
                })
            }
            Some(r) if r.state == "playing" => Effect::Refused(format!(
                "{} {}.",
                tr("Their game cannot be joined now:"),
                r.game
            )),
            Some(_) => Effect::Refused(tr("They are not in a game.")),
            None => Effect::None,
        }
    }

    /// Somebody plays along on this PC now: the game must not stand still.
    pub fn along(&self) -> bool {
        self.state() == "ready" && self.now.asked.iter().flatten().any(|a| a.along)
    }

    /// The user is in this game of Steam now.
    pub fn plays(&self, app: u32) -> bool {
        app > 0 && self.now.play.as_ref().is_some_and(|p| p.app == app)
    }

    /// Steam takes the user into the game of this friend. The answer tells the order apart ([`super::Tick::joined`]).
    pub fn join_now(&mut self, id: &str) -> Option<String> {
        self.order("join", id, "")
    }

    /// What is said when an order was done; "" = nothing, what comes of it is seen.
    pub(super) fn done_words(&self, what: &str, who: &str) -> String {
        let name = self.name_of(who);
        let game = self.now.play.as_ref().map_or("", |p| &p.game);
        match what {
            "invite" if game.is_empty() => format!("{name} {}", tr("was invited to your game.")),
            "invite" => format!("{name} {} {game}.", tr("was invited to")),
            "stream" => format!("{name} {}", tr("was asked to play along.")),
            "unstream" => format!("{name} {}", tr("does not play along any more.")),
            _ => String::new(),
        }
    }
}
