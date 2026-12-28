//! The guide's menu lists (Theme API 1.21, `GuideMenu`): which row of `Actions.main` and `Actions.power` stands on which
//! tab of the guide, in which order, and what the tabs are called. The NXE theme's `GuideView` used to sort the rows
//! itself; every host now does it with these functions and the theme only draws the lists.
//!
//! The rules are those of the old sort. `guide_menu_tests.rs` holds them to the recording the old theme made
//! (`crates/lco-overlay/tests/data/guide_menu_oracle.json`).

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

/// The row "More options" of a game's menu (`Actions.menu`), which opens a small menu too (1.39).
pub const MORE_ROW: &str = "game.more";

/// `GuideMenu.menu-id` (1.39): the row whose small menu is open, "" = none. Never two at once: the menus of the guide each
/// belong to a tab, and leaving the tab closes it; the one of a game's menu is open only while that menu lies in front.
pub fn menu_id(more_open: bool, share_open: bool, levels_open: bool) -> &'static str {
    match (more_open, share_open, levels_open) {
        (true, ..) => MORE_ROW,
        (false, true, _) => crate::share::SAVE_ROW,
        (false, false, true) => crate::hot::LEVELS,
        _ => "",
    }
}

/// Sort the rows into the tabs. `overlay` is `Lco.overlay`: no Quick launch row, and the row flagged `quit` is not in System.
pub fn sort(main: &[Fact], power: &[Fact], overlay: bool) -> Lists {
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

/// Put the hot rows (Theme API 1.35) into lists that [`sort`] made: `system` of them (`hot::system_top`: since 1.39 one
/// row that opens a menu with them) first on the System tab, above Settings; `player` of them on the player's tab after the rows of the game that runs, which is before Home (at the end
/// of a tab that has no Home row). They are never the first row of the player's tab while it has another: the guide
/// opens on that tab with the bar on its first row, and left and right there must still change the tab. The caps of
/// [`sort`] count the rows of `Actions.main` only.
pub fn place_hot(l: &mut Lists, main: &[Fact], player: usize, system: usize) {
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
    l.player.splice(at..at, (0..player).map(Slot::HotPlayer));
    l.system.splice(0..0, (0..system).map(Slot::HotSystem));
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
