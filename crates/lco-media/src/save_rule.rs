//! Whole platforms that are left out of the save backups (Steam, GOG, Wine ...), and the games of them that are backed up all the
//! same. SPDX-License-Identifier: GPL-3.0-only

use crate::data::label_of;
use crate::facts::disk::{Place, Roots};
use crate::ludusavi::{CLOUDS, Config as Ludu};
use crate::save_finds::Entry;
use crate::saves::{Cfg, Game, Settings, by_hand};
use std::collections::BTreeSet;

/// The games the user added to Steam by hand: Steam only starts them, they are from no store.
pub const BY_HAND: &str = "steam-by-hand";

/// The stores our build of Ludusavi can leave out by itself: what they are called here, and there.
pub const STORES: [(&str, &str); 9] = [
    ("steam", "steam"),
    ("gog", "gog"),
    ("egs", "epic"),
    ("ea_app", "ea"),
    ("ubisoft", "ubisoft"),
    ("amazon", "amazon"),
    ("battlenet", "battleNet"),
    ("humblebundle", "humble"),
    ("itchio", "itch"),
];
pub(crate) fn word_there(platform: &str) -> Option<&'static str> {
    STORES.iter().find(|s| s.0 == platform).map(|s| s.1)
}

/// Is this a place where games are bought or given out, and not what they run with?
pub fn is_store(platform: &str) -> bool {
    word_there(platform).is_some() || lco_core::sign::source_class(platform) == "store"
}

/// Where a game of the library is from: its store, or else what it runs with.
pub fn platform(p: &Place, r: &Roots) -> String {
    let id = if p.service.is_empty() {
        &p.runner
    } else {
        &p.service
    };
    match id.as_str() {
        "steam" if by_hand(p, r).is_some() => BY_HAND,
        // (Lutris has more than one word for some of them)
        "steamfamily" | "steamwindows" => "steam",
        "origin" => "ea_app",
        id => id,
    }
    .into()
}

/// What a platform is called in a list of them.
pub fn platform_name(id: &str) -> String {
    match id {
        BY_HAND => "Added to Steam by hand".into(),
        id => label_of(id),
    }
}
/// Its games, at the beginning of a sentence.
pub fn games_of(id: &str) -> String {
    match id {
        BY_HAND => "Games added to Steam by hand".into(),
        "egs" => "Epic games".into(),
        id => format!("{} games", label_of(id)),
    }
}

/// What is left out as a whole.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    /// the platforms (`platform`)
    pub out: BTreeSet<String>,
    /// The games that are backed up all the same: what Ludusavi calls them, or, until that is known, their names here.
    pub but: BTreeSet<String>,
}

impl Rule {
    /// Is this copy of a game left out with all others of its platform? `title`: what Ludusavi calls it. (A game that is there from two
    /// platforms is backed up when one of its copies stays, whichever of them was played.)
    pub fn takes(&self, from: &str, g: &Game, title: &str, s: &Settings) -> bool {
        self.out.contains(from) && !named(|n| self.but.contains(n), g, title, s)
    }
}

/// Does a list have this game? (It goes by the name the game has in the library while its title was not asked for.)
pub(crate) fn named(has: impl Fn(&str) -> bool, g: &Game, title: &str, s: &Settings) -> bool {
    has(title) || !s.titles.contains_key(&g.slug) && has(&g.name)
}

/// The stores whose cloud Ludusavi's settings can trust with the saves (`CLOUDS`), as they are called here.
fn cloud_of(platform: &str) -> Option<&'static str> {
    let there = match platform {
        "steam" => "steam",
        "gog" => "gog",
        "egs" => "epic",
        "ea_app" => "origin",
        "ubisoft" => "uplay",
        _ => return None,
    };
    CLOUDS.iter().find(|c| c.0 == there).map(|c| c.0)
}
/// The user leaves the saves of this game to the cloud of its store: that store keeps them, and the game is from there. (Ludusavi
/// itself asks only for the first. A copy from another store has no such cloud, so here it is backed up.)
pub fn left_to_cloud(c: &Ludu, from: &str, about: &Entry) -> bool {
    let there = |c: &str| about.clouds.iter().any(|s| s == c);
    trusts_cloud(c, from) && cloud_of(from).is_some_and(there)
}
/// Does the user leave the saves of games from there to that store, where it has a cloud for them?
pub fn trusts_cloud(c: &Ludu, from: &str) -> bool {
    let (on, stores) = c.cloud_left();
    on && cloud_of(from).is_some_and(|c| stores.iter().any(|s| s == c))
}

impl Cfg {
    /// Our build of Ludusavi has the stores in its own settings, so that its window and the console say the same; what it has no word
    /// for is in the console's. Any other Ludusavi knows nothing of it.
    pub fn rule(&self, s: &Settings, own: Option<&Ludu>) -> Rule {
        let mut r = Rule {
            out: s.out.clone(),
            but: s.but.clone(),
        };
        if let Some(c) = own.filter(|_| self.program.is_ours()) {
            let (out, but) = c.stores_out();
            let here = STORES.iter().filter(|s| out.iter().any(|w| w == s.1));
            r.out.extend(here.map(|s| s.0.to_string()));
            r.but.extend(but);
        }
        r
    }
    /// Does it stand in the settings of Ludusavi whether this platform is left out?
    pub fn ruled_there(&self, platform: &str) -> bool {
        self.program.is_ours() && word_there(platform).is_some()
    }
}

/// A platform is left out from now on, or not any more. It goes from both places, and stands in one: `c` are the settings of our
/// Ludusavi, which are only needed where they have it (`Cfg::ruled_there`).
pub fn leave_out(platform: &str, on: bool, s: &mut Settings, c: Option<&mut Ludu>) {
    s.out.remove(platform);
    match c.zip(word_there(platform)) {
        Some((c, w)) => {
            let (mut l, but) = c.stores_out();
            l.retain(|x| x != w);
            if on {
                l.push(w.into());
            }
            c.set_stores_out(l, but);
        }
        None if on => {
            s.out.insert(platform.into());
        }
        None => {}
    }
}
/// The same for a game of a platform that is left out: it is backed up all the same. `there`: whether its platform stands in the settings of
/// Ludusavi (`Cfg::ruled_there`). They may be at hand for another reason, and then nobody would read it in them.
pub fn except(there: bool, title: &str, on: bool, s: &mut Settings, c: Option<&mut Ludu>) {
    s.but.remove(title);
    let mut c = c;
    if let Some(c) = &mut c {
        let (l, mut but) = c.stores_out();
        but.retain(|x| x != title);
        if on && there {
            but.push(title.into());
        }
        c.set_stores_out(l, but);
    }
    if on && !(there && c.is_some()) {
        s.but.insert(title.into());
    }
}
/// What was left out while another Ludusavi was asked goes over to the settings of ours, as far as it has words for it.
pub(crate) fn hand_over(s: &mut Settings, c: &mut Ludu) -> bool {
    let (mut l, mut but) = c.stores_out();
    let had = s.out.len();
    for (here, there) in STORES {
        // (`set_stores_out` drops what is there twice)
        if s.out.remove(here) {
            l.push(there.into());
        }
    }
    if s.out.len() == had {
        return false;
    }
    // (they stay here too: one may be of a platform that ours has no word for)
    but.extend(s.but.iter().cloned());
    c.set_stores_out(l, but);
    true
}
/// And back: another Ludusavi is asked now, which reads nothing of that in the settings of ours (`c`).
pub(crate) fn hand_back(s: &mut Settings, c: &mut Ludu) -> bool {
    let (mut l, but) = c.stores_out();
    let had = l.len();
    for (here, there) in STORES {
        if l.iter().any(|x| x == there) {
            s.out.insert(here.into());
        }
    }
    l.retain(|x| !STORES.iter().any(|s| s.1 == x));
    if l.len() == had {
        return false;
    }
    s.but.extend(but);
    c.set_stores_out(l, vec![]);
    true
}

#[cfg(test)]
#[path = "save_rule_tests.rs"]
mod tests;
