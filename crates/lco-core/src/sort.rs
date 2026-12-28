//! Library sort modes (phase 2). Pure functions over [`Game`]; the choice is remembered in
//! `Config::library_sort`.

use crate::library::Game;
use std::cmp::Ordering;

/// How the Library orders games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortMode {
    /// Case-insensitive name, ascending. Default.
    #[default]
    Name,
    /// Most recently played first; never played last, then by name.
    LastPlayed,
    /// Most playtime first; ties by name.
    Playtime,
}

impl SortMode {
    /// All modes in cycle order.
    pub const ALL: [SortMode; 3] = [SortMode::Name, SortMode::LastPlayed, SortMode::Playtime];

    /// Config key: `name`, `last_played`, `playtime`.
    pub fn key(self) -> &'static str {
        match self {
            SortMode::Name => "name",
            SortMode::LastPlayed => "last_played",
            SortMode::Playtime => "playtime",
        }
    }

    /// Parse a config key; unknown gives the default.
    pub fn from_key(s: &str) -> SortMode {
        Self::ALL
            .into_iter()
            .find(|m| m.key() == s)
            .unwrap_or_default()
    }

    /// Label for the UI: "Name", "Last played", "Playtime".
    pub fn label(self) -> &'static str {
        match self {
            SortMode::Name => "Name",
            SortMode::LastPlayed => "Last played",
            SortMode::Playtime => "Playtime",
        }
    }

    /// The next mode (wraps).
    pub fn next(self) -> SortMode {
        let i = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// Sort in place in the mode's own direction (Name A to Z, most recently played first, most playtime
/// first). Same as [`sort_games_in`] with `reverse` false.
pub fn sort_games(games: &mut [&Game], mode: SortMode) {
    sort_games_in(games, mode, false);
}

/// Sort in place, stable; `reverse` flips the mode's own direction. Names compare with
/// `lco_base::natural_cmp` (the body of the `LCO_NAT` collation, so the list and the rule queries order
/// names alike), then by id.
///
/// **Unknown is last in both directions (phase 4 spec 5.7, D15; review 1, requests-4):** for Playtime a game
/// whose total is unknown by `lco_base::play_total_unknown` (a Steam game: Lutris's own hours are not
/// Steam's; a game with no time and no start), for Last played a game with no start or a Steam game (its
/// Lutris start is no Steam date, 5.5). They follow the known ones by name, so a Steam game with 40 Lutris
/// hours never ranks first while its tile says "Playtime unknown". A caller that wants the other direction
/// passes `reverse` instead of reversing the list, which would put the unknown games first.
pub fn sort_games_in(games: &mut [&Game], mode: SortMode, reverse: bool) {
    let by_name =
        |a: &Game, b: &Game| lco_base::natural_cmp(&a.name, &b.name).then(a.id.cmp(&b.id));
    games.sort_by(|a, b| {
        let flip = |o: Ordering| if reverse { o.reverse() } else { o };
        match mode {
            SortMode::Name => flip(by_name(a, b)),
            SortMode::LastPlayed => {
                let known = |g: &Game| last_played_known(g).then_some(g.lastplayed).flatten();
                match (known(a), known(b)) {
                    (Some(x), Some(y)) => flip(y.cmp(&x)).then_with(|| by_name(a, b)),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => by_name(a, b),
                }
            }
            SortMode::Playtime => {
                let known = |g: &Game| playtime_known(g).then_some(g.playtime_hours);
                match (known(a), known(b)) {
                    (Some(x), Some(y)) => flip(y.total_cmp(&x)).then_with(|| by_name(a, b)),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => by_name(a, b),
                }
            }
        }
    });
}

/// The game's playtime is known (`lco_base::play_total_unknown` with no source row: the old path reads
/// Lutris's own numbers only, so a Steam game is unknown until phase 5 brings Steam's).
fn playtime_known(g: &Game) -> bool {
    !lco_base::play_total_unknown(&g.runner, &g.service, None, g.playtime_hours, g.lastplayed)
}

/// The game's last start is known and counts as "played" (a Steam game's Lutris start does not, 5.5).
fn last_played_known(g: &Game) -> bool {
    g.lastplayed.is_some() && !lco_base::masked_for_steam(&g.runner, &g.service, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    fn g(id: i64, name: &str, last: Option<i64>, h: f64) -> Game {
        Game {
            lastplayed: last,
            playtime_hours: h,
            ..Game::fake(id, name)
        }
    }

    #[test]
    fn modes_order() {
        let (a, b, c) = (
            g(1, "beta", Some(5), 1.0),
            g(2, "Alpha", None, 9.0),
            g(3, "gamma", Some(9), 1.0),
        );
        let mut v = vec![&a, &b, &c];
        sort_games(&mut v, SortMode::Name);
        assert_eq!(v.iter().map(|x| x.id).collect::<Vec<_>>(), [2, 1, 3]);
        sort_games(&mut v, SortMode::LastPlayed);
        assert_eq!(v.iter().map(|x| x.id).collect::<Vec<_>>(), [3, 1, 2]);
        sort_games(&mut v, SortMode::Playtime);
        assert_eq!(v.iter().map(|x| x.id).collect::<Vec<_>>(), [2, 1, 3]);
    }

    fn steam(id: i64, name: &str, hours: f64, last: Option<i64>) -> Game {
        Game {
            runner: "steam".into(),
            service: "steam".into(),
            lastplayed: last,
            playtime_hours: hours,
            ..Game::fake(id, name)
        }
    }

    fn wine(id: i64, name: &str, hours: f64, last: Option<i64>) -> Game {
        Game {
            runner: "wine".into(),
            lastplayed: last,
            playtime_hours: hours,
            ..Game::fake(id, name)
        }
    }

    fn ids(v: &[&Game]) -> Vec<i64> {
        v.iter().map(|g| g.id).collect()
    }

    /// `core_sort_playtime_steam_unknown_last` (phase 4 spec 5.7, review 1; requests-4): a Steam game with
    /// 40 Lutris hours and wine games with 1 h and 3 h. The Playtime sort, in both directions, puts the
    /// Steam game last, in the Library (`Library::visible`), the Hidden view and search results; the Last
    /// played sort does the same with its Lutris start; a game with no time and no start is unknown too.
    #[test]
    fn core_sort_playtime_steam_unknown_last() {
        let games = vec![
            steam(1, "Steam Game", 40.0, Some(900)),
            wine(2, "Wine Game", 1.0, Some(100)),
            wine(3, "Wine Game Three", 3.0, Some(200)),
            wine(4, "Zero Game", 0.0, None),
        ];
        let mut hidden = games.clone();
        for g in &mut hidden {
            g.hidden = true;
        }
        let lib = Library::from_games(games.clone());
        // the Library: the mode's own direction, and the other one through `reverse`
        assert_eq!(ids(&lib.visible(false, SortMode::Playtime)), [3, 2, 1, 4]);
        let mut v: Vec<&Game> = games.iter().collect();
        sort_games_in(&mut v, SortMode::Playtime, true);
        assert_eq!(
            ids(&v),
            [2, 3, 1, 4],
            "least first, the unknown ones still last"
        );
        // the Hidden view (Hub::hidden_games sorts the hidden games the same way)
        let mut h: Vec<&Game> = hidden.iter().collect();
        for reverse in [false, true] {
            sort_games_in(&mut h, SortMode::Playtime, reverse);
            assert_eq!(&ids(&h)[2..], [1, 4], "reverse {reverse}");
        }
        // search keeps the order it is given within one score
        let all = lib.visible(false, SortMode::Playtime);
        let found = crate::search::filter("game", &all);
        assert_eq!(ids(&found), [3, 2, 1, 4]);
        let mut v: Vec<&Game> = games.iter().collect();
        sort_games_in(&mut v, SortMode::Playtime, true);
        assert_eq!(ids(&crate::search::filter("game", &v)), [2, 3, 1, 4]);
        // Last played: the Steam game's Lutris start (the newest) is no Steam date
        let mut v: Vec<&Game> = games.iter().collect();
        sort_games_in(&mut v, SortMode::LastPlayed, false);
        assert_eq!(ids(&v), [3, 2, 1, 4]);
        sort_games_in(&mut v, SortMode::LastPlayed, true);
        assert_eq!(ids(&v), [2, 3, 1, 4]);
    }

    #[test]
    fn name_order_is_natural() {
        let (a, b, c) = (
            Game::fake(1, "Game 10"),
            Game::fake(2, "game 2"),
            Game::fake(3, "Game 1"),
        );
        let mut v = vec![&a, &b, &c];
        sort_games(&mut v, SortMode::Name);
        assert_eq!(ids(&v), [3, 2, 1]);
        sort_games_in(&mut v, SortMode::Name, true);
        assert_eq!(ids(&v), [1, 2, 3]);
    }

    #[test]
    fn keys_roundtrip_and_cycle() {
        for m in SortMode::ALL {
            assert_eq!(SortMode::from_key(m.key()), m);
        }
        assert_eq!(SortMode::from_key("zzz"), SortMode::Name);
        assert_eq!(SortMode::Playtime.next(), SortMode::Name);
    }
}
