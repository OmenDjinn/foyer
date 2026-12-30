//! Favourites, categories and hidden games: the rows of a game's menu, and the writes behind them.
//! Everything is written by `lco_core::categories::Writer`, as in the other themes. SPDX-License-Identifier: GPL-3.0-only
use lco_core::Error;
use lco_core::categories::{
    Added, CatRef, Deleted, NameError, Refusal, Removed, Renamed, WriteErrorKind, Writer,
    check_name, error_kind,
};

pub const CHANGED: &str = "Changed outside the console, reloaded";

/// What the menu must know of the game.
pub struct Facts {
    pub running: bool,
    pub favourite: bool,
    pub hidden: bool,
    /// how many categories it is in
    pub categories: usize,
    /// the menu was opened in a category, and the game is in it
    pub in_category: bool,
    /// there is a program that brings SteamGridDB's pictures
    pub pictures: bool,
    /// there is a program that backs saves up
    pub saves: bool,
    /// it is the menu of the game's page, and looking things up is off
    pub online: bool,
    /// its launch options in Lutris can be changed
    pub launch: bool,
    /// its controller layout can be changed (InputPlumber is there)
    pub controllers: bool,
    /// its graphics settings are known, so that they can be kept as modes
    pub modes: bool,
    /// 1.59: it has more than one way to start (regular or VR); the one it starts with
    pub start_with: Option<String>,
    /// 1.31: Nexus Mods is there ("Find mods on Nexus")
    pub nexus: bool,
    /// 1.33: a mod manager extension has something for the game (the Mods slot of its page is filled)
    pub mods: bool,
}

/// A row: its action, what it says, what stands at the right, its icon.
#[derive(Debug, PartialEq)]
pub struct MenuRow {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: String,
    pub icon: &'static str,
}

/// The menu of a game, in the order of the other themes.
pub fn menu(f: &Facts) -> Vec<MenuRow> {
    let mut l = vec![];
    let mut add = |id, label, icon, hint| {
        l.push(MenuRow {
            id,
            label,
            hint,
            icon,
        })
    };
    let none = String::new;
    if f.hidden {
        add("game.unhide", "Unhide game", "eye", none());
    }
    if f.running {
        add("game.play", "Back to the game", "play", none());
        add("game.stop", "Stop", "stop", none());
    } else {
        add("game.play", "Play", "play", none());
    }
    if f.favourite {
        add("game.favourite", "Remove from favourites", "star", none());
    } else {
        add("game.favourite", "Add to favourites", "star", none());
    }
    let hint = match f.categories {
        0 => none(),
        1 => "1 collection".into(),
        k => format!("{k} collections"),
    };
    add(
        "game.categories",
        "Add to collection...",
        "folder-plus",
        hint,
    );
    if f.in_category {
        add(
            "game.remove-from-category",
            "Remove from collection",
            "folder-minus",
            none(),
        );
    }
    if !f.hidden {
        add("game.hide", "Hide game", "eye-off", none());
    }
    if f.pictures {
        add("game.steamgrid", "SteamGrid...", "palette", none());
    }
    if f.saves {
        add("game.saves", "Save backups...", "folder", none());
    }
    if f.modes {
        add(
            "game.modes",
            "Graphics modes...",
            "swap",
            "Your presets".into(),
        );
    }
    if f.controllers {
        add(
            "game.controllers",
            "Controller layout...",
            "pad",
            "Remap, gyro".into(),
        );
    }
    if let Some(way) = &f.start_with {
        add("game.start-with", "Start with...", "play", way.clone());
    }
    if f.mods {
        add("ext.mods", "Mods", "extensions", none());
    }
    if f.nexus {
        add("game.mods", "Find mods on Nexus", "search", none());
    }
    if f.launch {
        add("game.properties", "Launch options...", "settings", none());
    }
    add("game.details", "Details", "info", none());
    if f.online {
        add("game.online", "Get details online", "web", none());
    }
    l
}

/// Take the rows named in `ids` out of a game's menu, for the row "More options": where that row goes (the place of the
/// first of them), and the rows in the order of `ids`. `None`: there are none.
pub fn under_more(m: &mut Vec<MenuRow>, ids: &[&str]) -> Option<(usize, Vec<MenuRow>)> {
    let place = |r: &MenuRow| ids.iter().position(|i| *i == r.id);
    let at = m.iter().position(|r| place(r).is_some())?;
    let mut under: Vec<MenuRow> = m.extract_if(.., |r| place(r).is_some()).collect();
    under.sort_by_key(|r| place(r));
    Some((at, under))
}

/// What "SteamGrid..." opens.
pub fn pictures_menu() -> Vec<MenuRow> {
    [
        ("art.auto", "Auto replace pictures", "refresh"),
        ("art.browse", "Browse pictures", "search"),
        ("art.logo", "Logo position and size", "pin"),
        ("art.reset", "Reset to default", "undo"),
    ]
    .into_iter()
    .map(|(id, label, icon)| MenuRow {
        id,
        label,
        hint: String::new(),
        icon,
    })
    .collect()
}

/// The names the list of categories shows: `more` with what is there already, every name once.
pub fn join(names: &mut Vec<String>, more: impl IntoIterator<Item = String>) {
    names.extend(more.into_iter().filter(|c| is_users(c)));
    names.sort_by_cached_key(|c| (c.to_lowercase(), c.clone()));
    names.dedup();
}

/// Lutris keeps its favourites and its hidden games as categories too.
fn is_users(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name != "favorite" && name != "all"
}

/// The name of a new category, or what is wrong with it.
pub fn new_name(typed: &str, taken: &[String]) -> Result<String, String> {
    check_name(typed, taken.iter().map(String::as_str)).map_err(|e: NameError| e.text("collection"))
}

/// Why nothing was changed, for the screen.
pub fn error_text(e: &Error) -> String {
    match e {
        Error::Refused(Refusal::Pruned) => {
            return "Lutris removed the collection. Try again.".into();
        }
        Error::Refused(Refusal::GameGone) => return "This game is no longer in Lutris".into(),
        Error::Refused(Refusal::Name(n)) => return n.text("collection"),
        _ => {}
    }
    match error_kind(e) {
        WriteErrorKind::Busy => "Lutris is busy; try again".into(),
        WriteErrorKind::NameExists => "A collection with that name exists".into(),
        WriteErrorKind::Changed => CHANGED.into(),
        WriteErrorKind::Backup => "Backup failed, nothing changed".into(),
        WriteErrorKind::ReadOnly => "Lutris data is read-only".into(),
        WriteErrorKind::NotWritten => "Not saved: this run does not write to Lutris".into(),
        WriteErrorKind::Other => format!("It could not be changed: {e}"),
    }
}

/// The category as Lutris has it now; one it does not have is a new one.
fn named(w: &Writer, name: &str) -> lco_core::Result<CatRef> {
    Ok(w.pga_categories()?
        .into_iter()
        .find(|(_, n)| n == name)
        .map_or_else(
            || CatRef::new(name),
            |(id, n)| CatRef {
                name: name.into(),
                lutris_id: Some(id),
                lutris_name: Some(n),
            },
        ))
}

/// Blocking: for a worker thread.
pub fn add(w: &Writer, game: i64, name: &str) -> lco_core::Result<Added> {
    w.add_game(game, &named(w, name)?)
}

/// Blocking: for a worker thread.
pub fn remove(w: &Writer, game: i64, name: &str) -> lco_core::Result<Removed> {
    w.remove_game(game, &named(w, name)?)
}

/// Blocking: for a worker thread. A name another collection has is not taken over: `Renamed::Merge`.
pub fn rename(w: &Writer, name: &str, new: &str) -> lco_core::Result<Renamed> {
    w.rename(&named(w, name)?, new)
}

/// Blocking: for a worker thread. The games stay; only the collection goes.
pub fn delete(w: &Writer, name: &str) -> lco_core::Result<Deleted> {
    w.delete(&named(w, name)?)
}

#[cfg(test)]
#[path = "organize_tests.rs"]
mod tests;
