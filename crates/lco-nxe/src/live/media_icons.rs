//! 1.49: what a theme of its own gets for what is a program (an app, Spotify): the program's own icon from the desktop's icon theme, on
//! its item, in the question before it is closed and in the guide over it, and for Spotify what its player can be asked to do. NXE gets
//! all of it as it was.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    /// The empty `ActionItem`, while the theme shown is one of its own; `None` in NXE.
    static OWN: RefCell<Option<Value>> = const { RefCell::new(None) };
    /// The icons that were looked for, found or not: once per start.
    static ICONS: RefCell<BTreeMap<String, Option<(PathBuf, Image)>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Told by `channels()` before it builds the items.
pub(super) fn set(own: Option<Value>) {
    OWN.set(own);
}

/// The icon of the program that is the item `id`, looked up the first time (a few small files are read, some milliseconds). `None` in NXE.
fn icon(id: &str) -> Option<(PathBuf, Image)> {
    if OWN.with_borrow(Option::is_none) {
        return None;
    }
    ICONS.with_borrow_mut(|seen| {
        seen.entry(id.to_owned())
            .or_insert_with(|| {
                let home = PathBuf::from(std::env::var_os("HOME")?);
                let var = |k: &str| std::env::var(k).ok();
                let config = var("XDG_CONFIG_HOME")
                    .filter(|d| d.starts_with('/'))
                    .map_or_else(|| home.join(".config"), PathBuf::from);
                let dirs = lco_core::app_icons::dirs(
                    &home,
                    var("XDG_DATA_HOME").as_deref(),
                    var("XDG_DATA_DIRS").as_deref(),
                );
                let theme = lco_core::app_icons::chosen_theme(&config);
                let names = lco_core::app_icons::names(id);
                let file = lco_core::app_icons::find(&dirs, theme.as_deref(), names)?;
                let picture = load(&file)?;
                Some((file, picture))
            })
            .clone()
    })
}

/// The icon of the app `key` ("app:youtube") in a theme of its own.
pub(super) fn own(key: &str) -> Option<Image> {
    icon(key).map(|i| i.1)
}

/// And its file, for the guide over it.
pub(super) fn own_file(key: &str) -> Option<PathBuf> {
    icon(key).map(|i| i.0)
}

/// What can be done with the player: nothing while it has no song. `song`: it has one, and it plays.
pub(super) fn player_actions(
    song: Option<bool>,
) -> Vec<(&'static str, &'static str, &'static str)> {
    let toggle = match song {
        None => return vec![],
        Some(true) => ("music.toggle", "Pause", "pause"),
        Some(false) => ("music.toggle", "Play", "play"),
    };
    vec![toggle, ("music.next", "Next song", "next")]
}

/// The list `ChannelItem.actions` from (id, label, sign).
pub(super) fn actions(blank: &Value, list: &[(&str, &str, &str)]) -> Value {
    rows(
        list.iter()
            .map(|(id, label, sign)| {
                with(
                    blank,
                    &[
                        ("id", s(id)),
                        ("label", s(label)),
                        ("icon", s(sign)),
                        ("enabled", b(true)),
                    ],
                )
            })
            .collect(),
    )
}

/// The end of `finish_item`: the program's icon, in a theme of its own only.
pub(super) fn dress(item: Value) -> Value {
    let id = text(&field(&item, "id"));
    if text(&field(&item, "kind")) != "app" && id != "spotify" {
        return item;
    }
    let Some((_, picture)) = icon(&id) else {
        return item;
    };
    with(
        &item,
        &[
            ("art", Value::Image(picture)),
            ("has-art", b(true)),
            ("art-full", b(false)),
            ("face", s("icon")),
        ],
    )
}

#[cfg(test)]
#[path = "media_icons_tests.rs"]
mod tests;
