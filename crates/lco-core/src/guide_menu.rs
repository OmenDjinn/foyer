//! The guide's menu lists (Theme API 1.21, `GuideMenu`): which row of `Actions.main` and `Actions.power` stands on which
//! tab of the guide, in which order, and what the tabs are called. The NXE theme's `GuideView` used to sort the rows
//! itself; every host now does it with these functions and the theme only draws the lists.
//!
//! The rules are those of the old sort. `guide_menu_tests.rs` holds them to the recording the old theme made
//! (`crates/lco-overlay/tests/data/guide_menu_oracle.json`).

use crate::guide_cards::{self, Card};
use crate::guide_pictures::Sizes;
use crate::hot;
use crate::ui_words::tr;

/// How many rows of `Actions.main` the sort looks at.
pub const LOOKED_AT: usize = 24;
/// The most rows the player's tab takes (the Quick launch row counts as one).
pub const PLAYER_CAP: usize = 23;
/// The most rows of `Actions.main` the System tab takes (since 1.27 there is no Controllers tab).
pub const PLACE_CAP: usize = 8;
/// How many rows of `Actions.power` are searched for the row that ends the console.
pub const QUIT_SCAN: usize = 8;
/// The rows after which the theme's old `find` gave up looking for the row a cursor stood on.
pub const FIND_CAP: usize = 128;

/// What the sort needs to know of one row.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fact<'a> {
    /// `ActionItem.id`
    pub id: &'a str,
    /// `ActionItem.group`
    pub group: &'a str,
    /// `ActionItem.hint`
    pub hint: &'a str,
    /// `ActionItem.quit`
    pub quit: bool,
}

/// One place of a list: a row of `Actions.main`, a row of `Actions.power`, or the Quick launch row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// row `i` of `Actions.main`
    Main(usize),
    /// row `i` of `Actions.power`
    Power(usize),
    /// the Quick launch row
    Quick,
    /// hot row `i` of the player's tab (Theme API 1.35, `crate::hot::player_rows`): the running game's volume
    HotPlayer(usize),
    /// hot row `i` of the System tab (`crate::hot::system_top`): the volume and the brightness (1.35), or the one row that
    /// opens the menu of both (1.39)
    HotSystem(usize),
    /// the row "Power" ([`POWER_MENU`], 1.53): only as the last one of the System tab
    PowerMenu,
}

/// The three lists, as places.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    /// the player's tab
    pub player: Vec<Slot>,
    /// the Controllers tab
    pub controllers: Vec<Slot>,
    /// the System tab: settings and extensions, then the power rows
    pub system: Vec<Slot>,
}

/// The row of `Actions.power` that the guide leaves out.
const LOG_OUT: &str = "power.logout";

/// The id of the Quick launch row, which the guide makes itself.
pub const QUICK: &str = "quick";

/// The row "More options" of a game's menu (`Actions.menu`), which opens a small menu too (1.39).
pub const MORE_ROW: &str = "game.more";

/// The one row "Power" (1.53) of a theme that asks for it ([`Wishes::power_menu`]).
pub const POWER_MENU: &str = "power.menu";
/// `Actions.invoke(SLEEP, "")`: the computer sleeps. Over a game the guide stays up meanwhile, so the game stands still when the
/// computer wakes.
pub const SLEEP: &str = "power.sleep";

/// `GuideMenu.menu-id` (1.39): the row whose small menu is open, "" = none. Never two at once: the menus of the guide each
/// belong to a tab, and leaving the tab closes it; the one of a game's menu is open only while that menu lies in front.
/// `own`: the open one of [`opens`], "" for none.
pub fn menu_id(more_open: bool, share_open: bool, own: &'static str) -> &'static str {
    match (more_open, share_open) {
        (true, _) => MORE_ROW,
        (false, true) => crate::share::SAVE_ROW,
        (false, false) => own,
    }
}

/// The small menu that A on `id` opens, for those a host fills from what it knows: the volume and the brightness, what turns the
/// computer and the console off, and what is for the game of the card at the foot. ("Save gameplay" is the recorder's.)
pub fn opens(id: &str) -> Option<&'static str> {
    [hot::LEVELS, POWER_MENU, hot::CARD]
        .into_iter()
        .find(|m| *m == id)
}

/// What a theme wants of the guide's rows: the table `[guide]` of its theme.toml (Theme API 1.53). Without one the lists are
/// as they always were.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wishes {
    /// `power = "menu"`: what is done to the computer, and Quit, stand in the small menu of one row "Power", always the last
    /// one of the System tab
    pub power_menu: bool,
    /// `card = "menu"`: A on the card at the foot (`GuideMenu.foot`) opens a small menu for its game ([`card_menu`]), and
    /// the player's tab has no hot rows of that game then. A theme that names no size for the card's picture has no card
    /// ([`Sizes::foot`]), so it has no such menu either
    pub card_menu: bool,
    /// `levels = "rows"` (1.57): the volume and the brightness are two hot rows of the System tab, not the one row that opens
    /// the menu of both
    pub levels_rows: bool,
    /// `leave_out`: the ids of the rows this guide does not have ([`Wishes::has`])
    pub leave_out: Vec<String>,
    /// `[guide.names]`: what this guide calls a row, by its id
    pub names: std::collections::BTreeMap<String, String>,
}

impl Wishes {
    /// From a theme.toml. What is written wrong there counts as not said.
    pub fn of_theme(theme: &toml::Table) -> Wishes {
        let Some(t) = theme.get("guide").and_then(|v| v.as_table()) else {
            return Wishes::default();
        };
        let menu = |k: &str| t.get(k).and_then(|v| v.as_str()) == Some("menu");
        let words = |v: &toml::Value| v.as_str().map(str::to_owned);
        Wishes {
            power_menu: menu("power"),
            card_menu: menu("card") && Sizes::of_theme(theme).foot.is_some(),
            levels_rows: t.get("levels").and_then(|v| v.as_str()) == Some("rows"),
            leave_out: t
                .get("leave_out")
                .and_then(|v| v.as_array())
                .map(|l| l.iter().filter_map(words).collect())
                .unwrap_or_default(),
            names: t
                .get("names")
                .and_then(|v| v.as_table())
                .map(|l| {
                    l.iter()
                        .filter_map(|(id, v)| Some((id.clone(), words(v)?)))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// What stands on the System tab above Settings, as this guide has it (`hot::system_top`). `menus`: the theme draws small
    /// menus. The place of a [`Slot::HotSystem`] is one in this list.
    pub fn system_top(&self, state: &hot::State, menus: bool) -> Vec<hot::Row> {
        hot::system_top(state, menus && !self.levels_rows)
    }

    /// The guide has the row `id`, where that row has a place: in a tab or in a small menu.
    pub fn has(&self, id: &str) -> bool {
        !self.leave_out.iter().any(|out| out == id)
    }

    /// What the row `id` is called here, if not as everywhere.
    pub fn name(&self, id: &str) -> Option<String> {
        self.names.get(id).map(|t| tr(t))
    }

    /// The card at the foot as this guide has it: A opens its menu, where there is something in it.
    pub fn foot(&self, card: Card, state: &hot::State) -> Card {
        let opens = self.card_menu && card_menu(&card, state).iter().any(|r| self.has(r.id()));
        Card {
            action: if opens { hot::CARD.into() } else { card.action },
            ..card
        }
    }
}

/// The hot rows of the tabs (Theme API 1.35), by their ids. A [`Slot::HotPlayer`] and a [`Slot::HotSystem`] are places in these.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HotRows {
    /// `crate::hot::player_rows`: what belongs to the game that runs
    pub player: Vec<&'static str>,
    /// `crate::hot::system_top`
    pub system: Vec<&'static str>,
}

impl HotRows {
    /// `menus`: the theme draws small menus (`hot::system_top`). `on_card`: the card at the foot is the one of the game that runs,
    /// so with [`Wishes::card_menu`] its rows stand in the menu of that card and not in the tab.
    pub fn of(state: &hot::State, menus: bool, on_card: bool, w: &Wishes) -> HotRows {
        let ids = |l: Vec<hot::Row>| l.iter().map(|r| r.id).collect();
        HotRows {
            player: match w.card_menu && on_card {
                true => Vec::new(),
                false => ids(hot::player_rows(state)),
            },
            system: ids(w.system_top(state, menus)),
        }
    }
}

/// The three lists as the guide shows them. Both hosts take them from here as they are and add nothing: the row "Power" is put
/// in when everything else has its place, so whatever row the guide gets one day stands above it.
pub fn arrange(main: &[Fact], power: &[Fact], overlay: bool, hot: &HotRows, w: &Wishes) -> Lists {
    let mut l = sort(main, power, overlay);
    for tab in [&mut l.player, &mut l.controllers, &mut l.system] {
        tab.retain(|s| match s {
            Slot::Main(i) => w.has(main[*i].id),
            Slot::Power(i) => w.has(power[*i].id),
            Slot::Quick => w.has(QUICK),
            _ => true,
        });
    }
    let wanted = |ids: &[&str], slot: fn(usize) -> Slot| -> Vec<Slot> {
        (0..ids.len())
            .filter(|i| w.has(ids[*i]))
            .map(slot)
            .collect()
    };
    let player = wanted(&hot.player, Slot::HotPlayer);
    let system = wanted(&hot.system, Slot::HotSystem);
    place_hot(&mut l, main, player, system);
    if w.power_menu {
        let there = l.system.len();
        l.system.retain(|s| !matches!(s, Slot::Power(_)));
        if l.system.len() < there && w.has(POWER_MENU) {
            l.system.push(Slot::PowerMenu);
        }
    }
    l
}

/// The rows of `Actions.power` that stand in the menu of [`POWER_MENU`], as places in that list: what is done to the computer,
/// and at the very end the one that ends the console, wherever the host has it. Over a game (`overlay`) that one is out, as it
/// is of the tab ([`sort`]).
pub fn power_menu(power: &[Fact], overlay: bool) -> Vec<usize> {
    let ours = (0..power.len()).filter(|i| power[*i].id != LOG_OUT);
    let (quit, mut l): (Vec<usize>, Vec<usize>) = ours.partition(|i| power[*i].quit);
    if !overlay {
        l.extend(quit);
    }
    l
}

/// What the row [`POWER_MENU`] says.
pub fn power_label() -> String {
    tr("Power")
}

/// A row of the menu of the card at the foot ([`hot::CARD`]).
#[derive(Clone, Debug, PartialEq)]
pub enum CardRow {
    /// changed where it stands: the game's volume, an overlay in it
    Hot(hot::Row),
    /// done, and the menu closes: the id for `Actions.invoke(id, "")` and what the row says
    Do(&'static str, String),
}

impl CardRow {
    /// `ActionItem.id`.
    pub fn id(&self) -> &'static str {
        match self {
            CardRow::Hot(r) => r.id,
            CardRow::Do(id, _) => id,
        }
    }
}

/// `Actions.invoke(PLAY, key)`: that game is started, or is in front again.
pub const PLAY: &str = "game.play";
/// `Actions.invoke(GAME_MENU, key)`: the menu of that game, with all that can be done with it.
pub const GAME_MENU: &str = "game.menu";

/// The menu of the card at the foot (1.53). Of the game that runs: what can be changed in it while it runs, and nothing else.
/// Of the one played last: Play, and what leads to the rest of it.
pub fn card_menu(card: &Card, state: &hot::State) -> Vec<CardRow> {
    if card.kind == guide_cards::PLAYING {
        let rows = hot::player_rows(state).into_iter();
        return rows.map(CardRow::Hot).collect();
    }
    // a game of the library has a page and a menu (its key is a number), a game nobody knows has none
    if card.key.parse::<i64>().is_err() {
        return Vec::new();
    }
    vec![
        CardRow::Do(PLAY, tr("Play")),
        CardRow::Do(guide_cards::OPEN_GAME, tr("Game page")),
        CardRow::Do(GAME_MENU, tr("Game options")),
    ]
}

/// Sort the rows into the tabs (the rule of 1.21; [`arrange`] has the rest). `overlay` is `Lco.overlay`: no Quick launch row, and the row flagged `quit` is not in System.
fn sort(main: &[Fact], power: &[Fact], overlay: bool) -> Lists {
    let mut l = Lists::default();
    for (i, f) in main.iter().enumerate().take(LOOKED_AT) {
        match f.id {
            // 1.27: no host offers these three any more (one `nav.controllers` row stands on the player's tab); a list
            // that still has one is sorted as before
            "nav.controller-order" | "nav.controller-settings" | "nav.layout" => {
                if l.controllers.len() < PLACE_CAP {
                    l.controllers.push(Slot::Main(i));
                }
            }
            "nav.settings" | "nav.extensions" => {
                if l.system.len() < PLACE_CAP {
                    l.system.push(Slot::Main(i));
                }
            }
            "nav.power" | "nav.library" | "nav.figures" | "nav.themes" => {}
            _ => {
                if l.player.len() < PLAYER_CAP {
                    l.player.push(Slot::Main(i));
                }
            }
        }
        // Quick launch starts another game: not over one. It comes after Home, and takes a place of the cap even
        // when Home itself was left out by it
        if f.id == "nav.home" && !overlay {
            l.player.push(Slot::Quick);
        }
    }
    // the settings and extensions stay at the top of the System tab: the power rows follow them, without Log out (a
    // host may still list it in `Actions.power`; the NXE host does not since 2026-12-24)
    let quit_at = if overlay {
        power.iter().take(QUIT_SCAN).position(|f| f.quit)
    } else {
        None
    };
    let rows = l.system.len();
    l.system.extend(
        (0..power.len())
            .filter(|i| Some(*i) != quit_at && power[*i].id != LOG_OUT)
            .map(Slot::Power),
    );
    debug_assert!(l.system.len() >= rows);
    l
}

/// Put the hot rows (Theme API 1.35) into lists that [`sort`] made: `system` (`hot::system_top`: since 1.39 one
/// row that opens a menu with them) first on the System tab, above Settings; `player` of them on the player's tab after the rows of the game that runs, which is before Home (at the end
/// of a tab that has no Home row). They are never the first row of the player's tab while it has another: the guide
/// opens on that tab with the bar on its first row, and left and right there must still change the tab. The caps of
/// [`sort`] count the rows of `Actions.main` only.
fn place_hot(l: &mut Lists, main: &[Fact], player: Vec<Slot>, system: Vec<Slot>) {
    let home = l
        .player
        .iter()
        .position(
            |s| matches!(s, Slot::Main(i) if main.get(*i).is_some_and(|f| f.id == "nav.home")),
        )
        .unwrap_or(l.player.len());
    let at = if home == 0 {
        l.player.len().min(1)
    } else {
        home
    };
    l.player.splice(at..at, player);
    l.system.splice(0..0, system);
}

/// A place of the app has no sign; what runs, what has a number and what is done to the machine have theirs: the
/// icon of a row is left blank when this is true (`ActionItem.icon` of a row of the guide).
pub fn blank_icon(group: &str, id: &str, hint: &str) -> bool {
    group == "main" && id != "nav.playing" && hint.is_empty()
}

/// The heading of the Quick launch shelf and the label of its row.
pub fn quick_label() -> String {
    tr("Quick launch")
}

/// `ActionItem.sign` (1.53) of a row of the guide, by what the row is: a word of the vocabulary in `api.slint`; "" for a
/// row that has none. Both programs ask here, so a row has one sign wherever it stands. `ActionItem.icon` is not this.
pub fn sign(id: &str) -> &'static str {
    match id {
        "nav.resume" | "nav.playing" | PLAY => "play",
        "nav.quit-game" => "stop",
        "nav.home" => "home",
        "nav.library" | "nav.categories" | "nav.hidden" => "library",
        "nav.search" => "search",
        "nav.profile" | "nav.figures" => "profile",
        "nav.themes" => "themes",
        "nav.settings" | "nav.captures" | GAME_MENU => "settings",
        guide_cards::OPEN_GAME => "info",
        "nav.extensions" => "extensions",
        "nav.controllers" | "nav.controller-order" | "nav.controller-settings" | "nav.layout" => {
            "pad"
        }
        "nav.downloads" => "download",
        crate::guide::FRIENDS => "friends",
        crate::guide::MESSAGES => "message",
        // the Power place opens the rows that turn the computer off
        "nav.power" | POWER_MENU | "power.shutdown" => "off",
        SLEEP => "sleep",
        "power.restart" => "restart",
        "power.logout" => "logout",
        "power.quit" | "app.exit" => "exit",
        QUICK => "quick",
        "share.shot" => "screenshot",
        hot::VOLUME | hot::GAME_VOLUME | hot::LEVELS => "sound",
        hot::BRIGHTNESS => "brightness",
        hot::MANGOHUD | hot::PRESENTMON => "overlay",
        // the row that opens the lengths, and each length
        _ if id == crate::share::SAVE_ROW || id.starts_with("share.save.") => "clip",
        _ => "",
    }
}

/// `GuideMenu.tabs`: the names of the five tabs (the 1.21 order, kept as is; `tab_list` is the order since 1.27). The player's tab has the profile's name, "Home" without one.
pub fn tabs(profile_name: &str) -> Vec<String> {
    vec![
        tr("Favourites"),
        tr("Games"),
        if profile_name.is_empty() {
            "Home".to_string()
        } else {
            profile_name.to_string()
        },
        tr("Controllers"),
        tr("System"),
    ]
}

/// `GuideMenu.tab-kinds` (Theme API 1.27): what each tab is, in the order they are drawn: Favourites, Games, the player's,
/// Share (only over a running game: `share`), System. A theme reads the kind and never counts indices.
pub fn tab_kinds(share: bool) -> Vec<&'static str> {
    let mut v = vec!["favourites", "games", "player"];
    if share {
        v.push("share");
    }
    v.push("system");
    v
}

/// `GuideMenu.tab-list` (Theme API 1.27): the names of the tabs of [`tab_kinds`], same order. The player's tab has the
/// profile's name, "Home" without one.
pub fn tab_list(profile_name: &str, share: bool) -> Vec<String> {
    tab_kinds(share)
        .into_iter()
        .map(|k| match k {
            "favourites" => tr("Favourites"),
            "games" => tr("Games"),
            "player" if profile_name.is_empty() => "Home".to_string(),
            "player" => profile_name.to_string(),
            "share" => crate::share::TAB_NAME.to_string(),
            _ => tr("System"),
        })
        .collect()
}

/// `GuideMenu.tab-empty` (Theme API 1.27): the text of each tab of [`tab_kinds`] when it has no rows ("" for a tab that is
/// never shown empty).
pub fn tab_empty(share: bool) -> Vec<String> {
    tab_kinds(share)
        .into_iter()
        .map(|k| match k {
            "favourites" => tr("No favourites yet"),
            "games" => tr("Nothing played yet"),
            _ => String::new(),
        })
        .collect()
}

/// The place of the tab of `kind` in [`tab_kinds`], `None` when there is no such tab (Share without a running game).
pub fn tab_index(kind: &str, share: bool) -> Option<usize> {
    tab_kinds(share).iter().position(|k| *k == kind)
}

/// `GuideMenu.empty`: the text of each tab when it has no rows ("" for the tabs that are never shown empty). Superseded by `tab-empty` since 1.27 (kept unchanged: additive only).
pub fn empty_texts() -> Vec<String> {
    vec![
        tr("No favourites yet"),
        tr("Nothing played yet"),
        String::new(),
        tr("No controller pages"),
        String::new(),
    ]
}

/// `GuideMenu.shelves`: the (label, icon) of the three pages of the Quick launch shelf. The last one is named for what
/// the library shows now (`Library.view-title`), "All" while it names nothing.
pub fn shelves(view_title: &str) -> [(String, &'static str); 3] {
    [
        (tr("Games"), "play-circle"),
        (tr("Favourites"), "star"),
        (
            if view_title.is_empty() {
                tr("All")
            } else {
                view_title.to_string()
            },
            "library",
        ),
    ]
}

/// `GuideMenu.shelf-empty`: the text of each shelf of Quick launch when it has no games.
pub fn shelf_empty_texts() -> Vec<String> {
    vec![
        tr("Nothing played yet"),
        tr("No favourites yet"),
        tr("No games yet"),
    ]
}

/// The row id of place `i` of a list, as the theme's old `find` could see it: the first `FIND_CAP` rows only.
pub fn find_capped(ids: &[&str], id: &str) -> Option<usize> {
    ids.iter().take(FIND_CAP).position(|i| *i == id)
}

/// A reference of the theme's cursor rule for one tab (the cursor itself stays in the theme): the stored anchor when
/// its row is still in the new list, else the old number kept in range; a tab with no rows keeps `cur`.
pub fn keep_one(anchor: &str, new_ids: &[&str], cur: usize) -> usize {
    if new_ids.is_empty() {
        return cur;
    }
    let found = if anchor.is_empty() {
        None
    } else {
        find_capped(new_ids, anchor)
    };
    found.unwrap_or_else(|| cur.min(new_ids.len() - 1))
}

#[cfg(test)]
#[path = "guide_menu_tests.rs"]
mod tests;
