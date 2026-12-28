//! Where a game's logo lies on its picture, and the words the logo editor says (End 3, E3-2b.1): the place of one game and
//! of all games as the settings keep them, the decision whether the page opens over its own picture, the headline and note
//! of the draft, the size as it is drawn and the toast after a save. Host-neutral: the NXE host and the Hub both call these.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::logo_draft::{Draft, Frame, Place, math_round};

/// the place of all games in the settings
pub const ALL: &str = "logo-all";

/// One place of a logo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogoBox {
    /// 1: the usual place, at the bottom left; 0: where x and y say, as parts of the screen
    pub pin: usize,
    /// across, as a part of the screen
    pub x: f64,
    /// down, as a part of the screen
    pub y: f64,
    /// which point of the logo is there: 0 its left or upper edge, 0.5 its middle, 1 its right or lower edge
    pub ax: f64,
    /// the same, down
    pub ay: f64,
    /// 0.3 to 2
    pub size: f64,
}

impl From<LogoBox> for Place {
    fn from(p: LogoBox) -> Place {
        Place {
            pin: p.pin as i32,
            x: p.x,
            y: p.y,
            ax: p.ax,
            ay: p.ay,
            size: p.size,
        }
    }
}

/// A number of a settings table: a float or an integer, and finite.
pub fn part(t: &toml::Value, k: &str) -> Option<f64> {
    let v = t.get(k)?;
    let f = v.as_float().or(v.as_integer().map(|i| i as f64))?;
    f.is_finite().then_some(f)
}

/// A number as the settings keep it: four digits.
pub fn rounded(f: f64) -> toml::Value {
    toml::Value::Float((f * 10000.0).round() / 10000.0)
}

/// What the settings say of a game's own place. A game of another name has taken over the number: not its place.
pub fn own(set: &toml::Table, id: i64, slug: &str) -> Option<LogoBox> {
    let t = set.get("logos")?.get(id.to_string())?;
    if t.get("slug")?.as_str()? != slug {
        return None;
    }
    let num = |k: &str| part(t, k);
    Some(LogoBox {
        pin: 0,
        x: num("x")?.clamp(0.0, 1.0),
        y: num("y")?.clamp(0.0, 1.0),
        ax: 0.5,
        ay: 0.5,
        size: num("size")?.clamp(0.3, 2.0),
    })
}

/// Keep (or, with `None`, forget) a game's own place.
pub fn put_own(set: &mut toml::Table, id: i64, slug: &str, place: Option<LogoBox>) {
    let Some(p) = place else {
        let mut empty = false;
        if let Some(t) = set.get_mut("logos").and_then(|t| t.as_table_mut()) {
            t.remove(&id.to_string());
            empty = t.is_empty();
        }
        if empty {
            set.remove("logos");
        }
        return;
    };
    let mut g = toml::Table::new();
    g.insert("slug".into(), toml::Value::String(slug.into()));
    g.insert("x".into(), rounded(p.x));
    g.insert("y".into(), rounded(p.y));
    g.insert("size".into(), rounded(p.size));
    let t = set
        .entry("logos")
        .or_insert_with(|| toml::Value::Table(Default::default()));
    if let Some(t) = t.as_table_mut() {
        t.insert(id.to_string(), toml::Value::Table(g));
    }
}

/// the place of all games
pub fn all(set: &toml::Table) -> LogoBox {
    let free = || {
        let t = set.get(ALL)?;
        Some(LogoBox {
            pin: 0,
            x: part(t, "x")?.clamp(0.0, 1.0),
            y: part(t, "y")?.clamp(0.0, 1.0),
            ax: part(t, "ax")?.clamp(0.0, 1.0),
            ay: part(t, "ay")?.clamp(0.0, 1.0),
            size: part(t, "size")?.clamp(0.3, 2.0),
        })
    };
    // only a size: at the usual place. Before there were free places the size was a setting, in percent.
    let size = || {
        let now = set.get(ALL).and_then(|t| part(t, "size"));
        let old = || {
            let t = set.get("params")?.get("logo-size")?;
            let f: f64 = t.as_str()?.parse().ok()?;
            f.is_finite().then_some(f / 100.0)
        };
        now.or_else(old).unwrap_or(1.0).clamp(0.3, 2.0)
    };
    free().unwrap_or_else(|| LogoBox {
        pin: 1,
        x: 0.5,
        y: 0.5,
        ax: 0.5,
        ay: 0.5,
        size: size(),
    })
}

/// Keep the place of all games.
pub fn put_all(set: &mut toml::Table, p: LogoBox) {
    // what it was kept in before
    if let Some(t) = set.get_mut("params").and_then(|t| t.as_table_mut()) {
        t.remove("logo-pin");
        t.remove("logo-size");
    }
    if p.pin == 1 && p.size == 1.0 {
        set.remove(ALL);
        return;
    }
    let mut g = toml::Table::new();
    if p.pin == 0 {
        for (k, v) in [("x", p.x), ("y", p.y), ("ax", p.ax), ("ay", p.ay)] {
            g.insert(k.into(), rounded(v));
        }
    }
    g.insert("size".into(), rounded(p.size));
    set.insert(ALL.into(), toml::Value::Table(g));
}

/// The same place, but for what the settings and the theme's numbers round away?
pub fn same(a: LogoBox, b: LogoBox) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() < 0.0002;
    a.pin == b.pin
        && near(a.size, b.size)
        && (a.pin != 0 || near(a.x, b.x) && near(a.y, b.y) && near(a.ax, b.ax) && near(a.ay, b.ay))
}

/// Which rows show the wide picture of the game in front. `art` is the setting, `page` the page of the dashboard, `group`
/// what a group's page lists, `channel` the row.
pub fn hero_shows(art: &str, page: &str, group: &str, channel: &str) -> bool {
    match (art, page) {
        ("rows", _) => true,
        ("games", "") => matches!(channel, "games" | "recent" | "favourites" | "categories"),
        ("games", "group") => group == "categories",
        _ => false,
    }
}

/// Does the page open over a picture of its own? `seen`: the home page, not its editor page, with the game's picture
/// in front of the screen already. False means the logo is drawn alone on the dark.
pub fn opens_alone(
    on_home: bool,
    on_editor: bool,
    picture_bare: bool,
    picture_of_game: bool,
) -> bool {
    let seen = on_home && !on_editor && !picture_bare && picture_of_game;
    !seen
}

/// The headline and the note of the draft: of all games in that mode, else the game's name and whose place it is.
pub fn draft_words(d: &Draft, name: &str) -> (String, String) {
    if d.all {
        (
            crate::ui_words::tr("All games"),
            crate::ui_words::tr("Games with a place of their own keep it"),
        )
    } else {
        (
            name.to_string(),
            crate::ui_words::tr(if d.own {
                "A place of its own"
            } else {
                "As in all games"
            }),
        )
    }
}

/// `LogoEditor.size-text`: the size as it is drawn (empty until the frame and the picture are known).
pub fn size_text(d: &Draft, picture: Option<(i64, i64)>, frame: Option<&Frame>) -> String {
    match (frame, picture) {
        (Some(f), Some((iw, ih))) => {
            format!("{} %", math_round(d.shown(iw, ih, f).scale * 100.0))
        }
        _ => String::new(),
    }
}

/// What the toast says after a save: `all_new` the place of all games changed; `now_own` the game has a place of its own
/// now; `was_own` it had one when the page opened.
pub fn saved_words(all_new: bool, now_own: bool, was_own: bool, name: &str) -> String {
    match (now_own, all_new) {
        (_, true) => "Logo position saved for all games".into(),
        (true, _) => format!("Logo position of {name} saved"),
        (false, _) if was_own => format!("{name} has the position of all games again"),
        _ => "Logo position saved".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_kept_for_its_game_only() {
        let p = LogoBox {
            pin: 0,
            x: 0.25,
            y: 0.4,
            ax: 0.5,
            ay: 0.5,
            size: 1.3,
        };
        let mut set = toml::Table::new();
        set.insert("sound".into(), toml::Value::Boolean(true));
        put_own(&mut set, 33, "army", Some(p));
        // as it is after a restart
        let text = toml::to_string(&set).expect("text");
        let mut set: toml::Table = text.parse().expect("a table");
        assert_eq!(own(&set, 33, "army"), Some(p));
        assert_eq!(own(&set, 34, "army"), None);
        assert_eq!(own(&set, 33, "another"), None);
        put_own(&mut set, 33, "army", None);
        assert_eq!(own(&set, 33, "army"), None);
        assert!(!set.contains_key("logos") && set.contains_key("sound"));
    }
    #[test]
    fn a_place_from_a_file_stays_on_the_screen() {
        let set: toml::Table = "[logos.5]\nslug = \"a\"\nx = 7\ny = -1.0\nsize = 90.0\n[logos.6]\nslug = \"a\"\nx = nan\ny = 0.5\nsize = 1.0\n"
            .parse()
            .expect("a table");
        let p = own(&set, 5, "a").expect("a place");
        assert_eq!((p.x, p.y, p.size), (1.0, 0.0, 2.0));
        assert_eq!(own(&set, 6, "a"), None);
    }
    #[test]
    fn all_games_have_a_free_place() {
        let mut set = toml::Table::new();
        let usual = all(&set);
        assert_eq!((usual.pin, usual.size), (1, 1.0));
        let p = LogoBox {
            pin: 0,
            x: 0.31234,
            y: 0.4,
            ax: 0.0,
            ay: 1.0,
            size: 1.3,
        };
        put_all(&mut set, p);
        let text = toml::to_string(&set).expect("text");
        let mut set: toml::Table = text.parse().expect("a table");
        assert!(same(all(&set), p) && !same(usual, p));
        // the usual place again, bigger
        put_all(
            &mut set,
            LogoBox {
                pin: 1,
                size: 1.5,
                ..p
            },
        );
        assert_eq!((all(&set).pin, all(&set).size), (1, 1.5));
    }
    #[test]
    fn the_size_that_was_a_setting_stays() {
        let mut set: toml::Table =
            "[params]\nlogo-pin = \"bottom-left\"\nlogo-size = \"50\"\nother = \"x\"\n"
                .parse()
                .expect("a table");
        let p = all(&set);
        assert_eq!((p.pin, p.size), (1, 0.5));
        // and does not come back once a place is saved
        put_all(&mut set, LogoBox { size: 1.0, ..p });
        assert_eq!(all(&set).size, 1.0);
        assert!(!set.contains_key(ALL));
        assert_eq!(set["params"].as_table().expect("params").len(), 1);
    }
    #[test]
    fn odd_numbers_for_all_games_do_no_harm() {
        let set: toml::Table = "[logo-all]\nx = nan\ny = 0.1\nax = 0\nay = 0\nsize = 9\n"
            .parse()
            .expect("a table");
        assert_eq!((all(&set).pin, all(&set).size), (1, 2.0));
        let set: toml::Table = "[logo-all]\nx = 4\ny = -1\nax = 3\nay = 0\nsize = 0\n"
            .parse()
            .expect("a table");
        let p = all(&set);
        assert_eq!((p.x, p.y, p.ax, p.size), (1.0, 0.0, 1.0, 0.3));
    }
    #[test]
    fn the_settings_keep_the_places_both_hosts_read() {
        let mut set = toml::Table::new();
        let p = LogoBox {
            pin: 0,
            x: 0.3,
            y: 0.6,
            ax: 0.0,
            ay: 1.0,
            size: 1.5,
        };
        put_all(&mut set, p);
        assert!(same(all(&set), p));
        put_own(
            &mut set,
            7,
            "game",
            Some(LogoBox {
                ax: 0.5,
                ay: 0.5,
                ..p
            }),
        );
        assert!(own(&set, 7, "game").is_some());
        // a game of another name has taken over the number
        assert_eq!(own(&set, 7, "other"), None);
        put_own(&mut set, 7, "game", None);
        assert_eq!(own(&set, 7, "game"), None);
        put_all(
            &mut set,
            LogoBox {
                pin: 1,
                x: 0.5,
                y: 0.5,
                ax: 0.5,
                ay: 0.5,
                size: 1.0,
            },
        );
        assert!(set.is_empty());
    }
    #[test]
    fn the_rows_that_show_the_picture() {
        for c in ["games", "recent", "favourites", "categories"] {
            assert!(hero_shows("games", "", "", c), "{c}");
        }
        assert!(!hero_shows("games", "", "", "sources"));
        assert!(hero_shows("games", "group", "categories", "category:RPG"));
        assert!(!hero_shows("games", "group", "sources", "source:steam"));
        assert!(hero_shows("rows", "group", "sources", "source:steam"));
        assert!(!hero_shows("none", "", "", "games"));
    }
    #[test]
    fn the_page_opens_alone_unless_the_games_picture_is_in_front() {
        assert!(!opens_alone(true, false, false, true));
        assert!(opens_alone(false, false, false, true));
        assert!(opens_alone(true, true, false, true));
        assert!(opens_alone(true, false, true, true));
        assert!(opens_alone(true, false, false, false));
    }
    #[test]
    fn the_draft_says_whose_place_it_is() {
        let mut d = Draft::default();
        assert_eq!(
            draft_words(&d, "Army"),
            ("Army".to_string(), "As in all games".to_string())
        );
        d.own = true;
        assert_eq!(draft_words(&d, "Army").1, "A place of its own");
        d.all = true;
        assert_eq!(draft_words(&d, "Army").0, "All games");
        assert_eq!(
            draft_words(&d, "Army").1,
            "Games with a place of their own keep it"
        );
    }
    #[test]
    fn the_size_is_said_once_the_frame_and_the_picture_are_known() {
        let d = Draft::default();
        let f = Frame {
            w: 1920.0,
            h: 1080.0,
            room: 1000.0,
            left: 100.0,
            low: 900.0,
            unit: 1.0,
            px: 1.0,
        };
        assert_eq!(size_text(&d, None, Some(&f)), "");
        assert_eq!(size_text(&d, Some((800, 300)), None), "");
        assert!(size_text(&d, Some((800, 300)), Some(&f)).ends_with(" %"));
    }
    #[test]
    fn a_save_is_said_by_what_changed() {
        assert_eq!(
            saved_words(true, true, true, "A"),
            "Logo position saved for all games"
        );
        assert_eq!(
            saved_words(false, true, false, "A"),
            "Logo position of A saved"
        );
        assert_eq!(
            saved_words(false, false, true, "A"),
            "A has the position of all games again"
        );
        assert_eq!(saved_words(false, false, false, "A"), "Logo position saved");
    }
}
