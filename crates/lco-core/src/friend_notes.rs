//! What Foyer says in place of a pop-up of Steam (`docs/steam-friends.md`, part 2): the words, the picture, what a press
//! on it opens, and whether the user wants that kind at all. The add-on stops them; [`crate::friends::Tick::notes`] has them.
//!
//! No toolkit in here. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

use crate::friends::{invited, plain};
use crate::notices::{self, Told};
use crate::social::Note;
use crate::ui_words::tr;

/// `ToastItem.kind` of a message, an invitation and a call (1.60).
pub const MESSAGE: &str = "message";
/// `ToastItem.kind` of what a friend does, and of somebody who wants to be one (1.60).
pub const FRIEND: &str = "friend";
/// `ToastItem.kind` of everything else Steam has to say (1.60).
pub const STEAM: &str = "steam";

/// `Actions.invoke(CHAT, id)`: the chat with this friend.
pub const CHAT: &str = "friends.chat";
/// `Actions.invoke(REQUESTS, "")`: who wants to be a friend.
pub const REQUESTS: &str = "friends.requests";

/// The kinds Foyer takes from Steam: all the add-on knows. One the user does not want is stopped too; it stays in Steam's
/// own list.
pub const TAKES: [&str; 17] = [
    "message",
    "invite",
    "request",
    "playing",
    "online",
    "voice",
    "achievement",
    "download",
    "gift",
    "trade",
    "cloud",
    "family",
    "system",
    "capture",
    "community",
    "quiet",
    // (what Foyer says itself: controllers)
    "ours",
];

/// The switches of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Messages, invitations, calls, and who wants to be a friend.
    Messages,
    /// A friend came or plays.
    People,
    /// Achievements.
    Awards,
    /// Downloads that ended.
    Downloads,
    /// The rest: gifts, trades, cloud saves, the family, Steam itself.
    Rest,
}

impl Group {
    /// All, in the order of the settings.
    pub const ALL: [Group; 5] = [
        Group::Messages,
        Group::People,
        Group::Awards,
        Group::Downloads,
        Group::Rest,
    ];

    /// Its name in the settings file.
    pub fn name(self) -> &'static str {
        match self {
            Group::Messages => "messages",
            Group::People => "people",
            Group::Awards => "achievements",
            Group::Downloads => "downloads",
            Group::Rest => "rest",
        }
    }

    /// The one a kind of the add-on belongs to; `None`: that is never said.
    pub fn of(kind: &str) -> Option<Group> {
        Some(match kind {
            "message" | "invite" | "request" | "voice" => Group::Messages,
            "playing" | "online" => Group::People,
            "achievement" => Group::Awards,
            "download" => Group::Downloads,
            "gift" | "trade" | "cloud" | "family" | "system" | "community" | "capture" => {
                Group::Rest
            }
            _ => return None,
        })
    }
}

/// How it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// It is kept in the list of notices.
    Kept,
    /// It is over in a moment: nobody looks for it later.
    Passing,
}

/// The picture beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// None.
    None,
    /// A friend's: Steam's hash of it.
    Face(String),
    /// One of Steam's server: these addresses, the first that answers.
    Web(Vec<String>),
    /// That of this game.
    Game(u32),
}

/// A notice of Foyer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// What it says and opens; its picture is [`Notice::picture`].
    pub told: Told,
    /// The same in one line, for a theme whose notices have only one.
    pub line: String,
    /// See [`How`].
    pub how: How,
    /// Its picture.
    pub picture: Picture,
}

/// The kinds that go by `own`: a pop-up about a screenshot is left out when Foyer made it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Own {
    /// Foyer saved a capture just now, and said so.
    pub capture: bool,
}

/// What Foyer says for this one; `None`: nothing. `wanted` are the switches, `game` knows the names of games.
pub fn notice(
    n: &Note,
    own: Own,
    wanted: &dyn Fn(Group) -> bool,
    game: &dyn Fn(u32) -> Option<String>,
) -> Option<Notice> {
    let group = Group::of(&n.kind).filter(|g| wanted(*g))?;
    if n.kind == "capture" && own.capture {
        return None;
    }
    let name = match n.name.trim() {
        "" => tr("A friend"),
        x => x.into(),
    };
    let of_game = match n.game.trim() {
        "" => game(n.app).unwrap_or_default(),
        x => x.into(),
    };
    let steam = || tr("Steam");
    let game_or_steam = || {
        if of_game.is_empty() {
            steam()
        } else {
            of_game.clone()
        }
    };
    // Steam's own words, where it has some
    let title = plain(&n.title, game);
    let body = plain(&n.text, game);
    let words = |d: &str| match (title.is_empty(), body.is_empty()) {
        (false, false) => format!("{title}: {body}"),
        (false, true) => title.clone(),
        (true, false) => body.clone(),
        _ => tr(d),
    };
    let face = || match n.face.as_str() {
        "" => Picture::None,
        f => Picture::Face(f.into()),
    };
    let art = || match n.app {
        0 => Picture::None,
        a => Picture::Game(a),
    };
    // the kind of the notice, its head, its text, its one line ("" = both), what a press opens, its picture
    let chat = |t: Told| match n.who.as_str() {
        "" => t,
        w => t.opens(CHAT, w),
    };
    let one = |t: &Told| format!("{}: {}", t.head, t.text);
    let (told, line, how, picture) = match n.kind.as_str() {
        "message" => {
            let said = body.split_whitespace().collect::<Vec<_>>().join(" ");
            let said = if said.is_empty() {
                tr("Sent you a message")
            } else {
                short(&said)
            };
            let t = Told::of(MESSAGE, &name, &said);
            let line = one(&t);
            // (a group has no page here: a press on its message opens nothing)
            (if n.group { t } else { chat(t) }, line, How::Kept, face())
        }
        "invite" => {
            let line = invited(&name, &of_game, n.stream);
            let text = match of_game.as_str() {
                _ if n.stream => tr("Asks you to play along on their PC"),
                "" => tr("Invites you to a game"),
                g => format!("{} {g}", tr("Invites you to")),
            };
            (
                chat(Told::of(MESSAGE, &name, &text)),
                line,
                How::Kept,
                face(),
            )
        }
        "request" => {
            let (head, text) = match n.count {
                2.. => (
                    tr("Friends"),
                    format!("{} {}", n.count, tr("people want to be your friend")),
                ),
                _ if n.who.is_empty() => (tr("Friends"), tr("Somebody wants to be your friend")),
                _ => (name.clone(), tr("Wants to be your friend")),
            };
            let t = Told::of(FRIEND, &head, &text).opens(REQUESTS, "");
            let line = if n.count > 1 || n.who.is_empty() {
                text
            } else {
                format!("{name} {}", tr("wants to be your friend"))
            };
            (t, line, How::Kept, face())
        }
        "voice" => {
            let line = format!("{name} {}", tr("calls you"));
            let t = Told::of(MESSAGE, &name, &tr("Calls you on Steam"));
            (chat(t), line, How::Kept, face())
        }
        "playing" => {
            let g = if of_game.is_empty() {
                tr("a game")
            } else {
                of_game.clone()
            };
            let line = format!("{name} {} {g}", tr("is playing"));
            let t = Told::of(FRIEND, &name, &format!("{} {g}", tr("Is playing")));
            (chat(t), line, How::Passing, face())
        }
        "online" => {
            let line = format!("{name} {}", tr("is online"));
            (
                chat(Told::of(FRIEND, &name, &tr("Is online"))),
                line,
                How::Passing,
                face(),
            )
        }
        "achievement" => {
            let t = match n.progress {
                Some((now, most)) => {
                    let far = format!("{} {} {}", number(now), tr("of"), number(most));
                    let text = if title.is_empty() {
                        far
                    } else {
                        format!("{title} ({far})")
                    };
                    Told::of(notices::AWARD, &game_or_steam(), &text)
                }
                None if title.is_empty() => Told::of(
                    notices::AWARD,
                    &game_or_steam(),
                    &tr("Achievement unlocked"),
                ),
                None => Told::of(notices::AWARD, &tr("Achievement unlocked"), &title),
            };
            let line = one(&t);
            let how = if n.progress.is_some() {
                How::Passing
            } else {
                How::Kept
            };
            (t, line, how, pictures(n))
        }
        "download" => {
            let t = match n.number {
                1 => Told::of(notices::DOWNLOAD, &game_or_steam(), &tr("Is ready to play")),
                _ => Told::of(
                    notices::DOWNLOAD,
                    &game_or_steam(),
                    &words("The download is done"),
                ),
            };
            let line = match (n.number, of_game.is_empty()) {
                (1, false) => format!("{of_game} {}", tr("is ready to play")),
                (1, true) => tr("A download is done"),
                _ => one(&t),
            };
            (t, line, How::Kept, art())
        }
        "cloud" => {
            let text = match n.number {
                15 => "Its saves did not get to the Steam Cloud",
                _ => "The saves on this PC and in the Steam Cloud differ",
            };
            let t = Told::of(STEAM, &game_or_steam(), &tr(text));
            let line = one(&t);
            (t, line, How::Kept, art())
        }
        "capture" => {
            let text = if n.number == 14 {
                "Steam saved a screenshot"
            } else {
                "Steam saved a clip"
            };
            let t = Told::of(STEAM, &game_or_steam(), &tr(text));
            let line = tr(text);
            (t, line, How::Passing, art())
        }
        _ => {
            let head = match (n.kind.as_str(), n.name.trim()) {
                ("gift" | "trade" | "community" | "family", x) if !x.is_empty() => x.into(),
                ("family", _) => tr("Steam Families"),
                _ => steam(),
            };
            let t = Told::of(STEAM, &head, &rest(n, &words));
            let line = one(&t);
            (t, line, How::Kept, face())
        }
    };
    debug_assert!(!told.text.is_empty(), "{group:?}: {n:?}");
    Some(Notice {
        told,
        line,
        how,
        picture,
    })
}

/// The words of what has no sentence of its own above.
fn rest(n: &Note, words: &dyn Fn(&str) -> String) -> String {
    match n.number {
        6 => match n.count {
            0 => tr("The battery is low"),
            p => format!("{} {p}%", tr("The battery is low:")),
        },
        7 => tr("An update of the system is ready"),
        12 => tr("The owner of this game wants to play it: save and stop soon"),
        18 => tr("There is a new reward for you"),
        19 => words("You got a gift"),
        22 => tr("A drive with Steam games is nearly full"),
        36 => tr("Steam wants you to sign in again soon"),
        38 => tr("Your timer is over"),
        45 => tr("Your playtime for today is nearly over"),
        61 => tr("There is an update for your hardware"),
        66 => tr("Steam wants to start again to finish an update"),
        29 | 60 => words("Sent you a trade offer"),
        27 => words("There is a new comment for you"),
        44 => words("You are invited to a Steam family"),
        46 => words("Asks you to buy a game"),
        47 => words("Your request to buy a game was answered"),
        48 | 49 => words("Asks you for something"),
        51 | 52 => words("Your request was answered"),
        53 => words("A game you asked for is there"),
        _ => words("There is news for you"),
    }
}

/// The addresses of an achievement's picture.
fn pictures(n: &Note) -> Picture {
    let p = n.pic.trim();
    if p.starts_with("https://") {
        return Picture::Web(vec![p.into()]);
    }
    let file = p.rsplit('/').next().unwrap_or_default();
    let safe = |f: &str| {
        f.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    if n.app == 0 || file.is_empty() || !safe(file) {
        return Picture::None;
    }
    let app = n.app;
    Picture::Web(vec![
        format!("https://shared.fastly.steamstatic.com/community_assets/images/apps/{app}/{file}"),
        format!(
            "https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/{app}/{file}"
        ),
    ])
}

/// The address of a friend's picture; `None`: that is no hash of Steam's.
pub fn face_url(hash: &str) -> Option<String> {
    let ok = hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    // (all zeros: they have none)
    (ok && hash.bytes().any(|b| b != b'0'))
        .then(|| format!("https://avatars.fastly.steamstatic.com/{hash}_full.jpg"))
}

/// Where the pictures of friends are kept; the console fetches them, the overlay over a game only reads them.
pub fn faces_dir() -> PathBuf {
    crate::lutris_helper::console_data_dir().join("friends")
}

/// The file of a friend's picture in there; `None`: that is no hash of Steam's, or they have none.
pub fn face_file(dir: &Path, hash: &str) -> Option<PathBuf> {
    face_url(hash).map(|_| dir.join(format!("{}.jpg", hash.to_ascii_lowercase())))
}

/// An avatar of Foyer for a friend (`Friend.figure-id`): always the same one for the same friend.
pub fn figure_of(id: &str) -> String {
    let mut h = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    h ^= h >> 32;
    // (sets of ten; set 0 is the one that was made by hand)
    format!("preset:r{}-{}", 1 + h % 997, (h >> 16) % 10)
}

/// A number without a tail of zeros.
fn number(x: f64) -> String {
    if x.fract().abs() < 0.005 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    }
}

/// A message in a notice: what fits into two lines.
fn short(s: &str) -> String {
    const MOST: usize = 120;
    if s.chars().count() <= MOST {
        return s.into();
    }
    let cut: String = s.chars().take(MOST - 3).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
    format!("{}...", cut.trim_end())
}

#[cfg(test)]
#[path = "friend_notes_tests.rs"]
mod tests;
