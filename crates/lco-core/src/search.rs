//! Search matching and ranking (phase 2). Pure; the UI calls [`score`] per game on every keystroke
//! (42 games today, thousands would still be instant).
//!
//! Rules (spec section 5): the query is trimmed and lowercased; empty matches everything.
//! Ranking, best first: exact name, name prefix, word prefix, substring, then fuzzy
//! (all query chars in order, gaps allowed, at least 3 chars to avoid noise). The sort within one
//! score is the caller's current sort order (this module returns scores only).

use crate::library::Game;

/// How well a name matches. Higher is better; `None` from [`score`] means no match.
pub type Score = u32;

/// Score of exact match.
pub const EXACT: Score = 100;
/// Name starts with the query.
pub const PREFIX: Score = 80;
/// A word of the name starts with the query.
pub const WORD_PREFIX: Score = 60;
/// Substring anywhere.
pub const SUBSTRING: Score = 40;
/// Fuzzy subsequence; the score is `FUZZY` minus the number of skipped characters, floored at 1.
pub const FUZZY: Score = 20;

/// Score `name` against `query`, or `None` if it does not match. Case-insensitive.
pub fn score(query: &str, name: &str) -> Option<Score> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let n = name.to_lowercase();
    if n == q {
        return Some(EXACT);
    }
    if n.starts_with(&q) {
        return Some(PREFIX);
    }
    if n.split(|c: char| !c.is_alphanumeric())
        .any(|w| !w.is_empty() && w.starts_with(&q))
    {
        return Some(WORD_PREFIX);
    }
    if n.contains(&q) {
        return Some(SUBSTRING);
    }
    if q.chars().count() >= 3 {
        let mut it = n.chars();
        let mut skipped = 0u32;
        for qc in q.chars() {
            loop {
                match it.next() {
                    Some(c) if c == qc => break,
                    Some(_) => skipped += 1,
                    None => return None,
                }
            }
        }
        return Some(FUZZY.saturating_sub(skipped).max(1));
    }
    None
}

/// Games matching `query`, best score first, ties keep the input order (stable).
pub fn filter<'a>(query: &str, games: &[&'a Game]) -> Vec<&'a Game> {
    let mut v: Vec<(Score, &Game)> = games
        .iter()
        .filter_map(|g| score(query, &g.name).map(|s| (s, *g)))
        .collect();
    v.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    v.into_iter().map(|(_, g)| g).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranking_tiers() {
        assert_eq!(score("gears 5", "Gears 5"), Some(EXACT));
        assert_eq!(score("gea", "Gears 5"), Some(PREFIX));
        assert_eq!(score("war", "Gears of War 4"), Some(WORD_PREFIX));
        assert_eq!(score("ars", "Gears 5"), Some(SUBSTRING));
        assert!(score("gr5", "Gears 5").unwrap() >= 1);
        assert_eq!(score("zz", "Gears 5"), None);
        assert_eq!(score("  ", "x"), Some(0));
    }

    #[test]
    fn filter_orders_by_score() {
        let a = Game::fake(1, "Total War Gears");
        let b = Game::fake(2, "Gears 5");
        let r = filter("gears", &[&a, &b]);
        assert_eq!(r.iter().map(|g| g.id).collect::<Vec<_>>(), [2, 1]);
    }

    /// The phase 2 matcher, pinned (spec 10.8, D44): search keeps `to_lowercase` and never uses `lco_base::fold`.
    /// Forty ordinary names, then the Turkish dotted I, an NFD "Café", "ß", "CAFÉ" and a 61-character name.
    /// Each row is a query and the matches `filter` gives, as (index into `NAMES`, `score`), best first.
    /// Generated once from the phase 2 code (commit 3cde603, unchanged since) and checked by hand for the
    /// rows that fold would change: "strasse" does not find "Straße", "café" does not find the NFD name.
    #[test]
    fn search_matching_unchanged() {
        const NAMES: [&str; 45] = [
            "Gears 5",
            "Gears of War 4",
            "Total War: WARHAMMER III",
            "Halo 2",
            "Halo: The Master Chief Collection",
            "Counter-Strike 2",
            "Half-Life 2",
            "Portal 2",
            "The Witcher 3",
            "Cyberpunk 2077",
            "Doom Eternal",
            "DOOM",
            "Hades",
            "Hollow Knight",
            "Celeste",
            "Stardew Valley",
            "Terraria",
            "Factorio",
            "RimWorld",
            "Disco Elysium",
            "Baldur's Gate 3",
            "Elden Ring",
            "Dark Souls III",
            "Sekiro",
            "Hitman 3",
            "Return of the Obra Dinn",
            "Outer Wilds",
            "Subnautica",
            "No Man's Sky",
            "Mass Effect",
            "Dragon Age: Origins",
            "Fallout: New Vegas",
            "Skyrim",
            "Oblivion",
            "Morrowind",
            "Deus Ex",
            "System Shock 2",
            "Thief Gold",
            "Army of Two",
            "Ready or Not",
            "\u{130}zmir Racing",
            "Cafe\u{301} Club",
            "Stra\u{df}e Racer",
            "CAF\u{c9} OWNER",
            "Sixty-one characters is a long name for a game, isn't it? yes",
        ];
        let table: [(&str, &[(usize, Score)]); 25] = [
            ("gears", &[(0, 80), (1, 80)]),
            ("war", &[(1, 60), (2, 60)]),
            ("halo 2", &[(3, 100)]),
            ("ctrs", &[(5, 15), (44, 4)]),
            (
                "2",
                &[(3, 60), (5, 60), (6, 60), (7, 60), (9, 60), (36, 60)],
            ),
            ("doom", &[(11, 100), (10, 80)]),
            ("izmir", &[(40, 19)]),
            ("\u{130}zmir", &[(40, 80)]),
            ("IZMIR", &[(40, 19)]),
            ("i\u{307}zmir", &[(40, 80)]),
            ("caf\u{e9}", &[(43, 80)]),
            ("CAF\u{c9}", &[(43, 80)]),
            ("cafe", &[(41, 80), (43, 15), (44, 1)]),
            ("cafe\u{301}", &[(41, 80)]),
            ("strasse", &[(44, 1)]),
            ("stra\u{df}e", &[(42, 80)]),
            ("STRASSE", &[(44, 1)]),
            ("  hades  ", &[(12, 100)]),
            ("zz", &[]),
            ("sixty", &[(44, 80)]),
            (
                "Sixty-one characters is a long name for a game, isn't it? yes",
                &[(44, 100)],
            ),
            ("dark souls", &[(22, 80)]),
            (
                "the",
                &[(8, 80), (4, 60), (25, 60), (37, 19), (44, 5), (2, 4)],
            ),
            (
                "ra",
                &[(40, 60), (42, 60), (16, 40), (25, 40), (30, 40), (44, 40)],
            ),
            ("owner", &[(43, 60)]),
        ];
        assert_eq!(NAMES[44].chars().count(), 61);
        let games: Vec<Game> = NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| Game::fake(i as i64 + 1, n))
            .collect();
        let refs: Vec<&Game> = games.iter().collect();
        for (q, want) in table {
            let got: Vec<(usize, Score)> = filter(q, &refs)
                .iter()
                .map(|g| (g.id as usize - 1, score(q, &g.name).unwrap()))
                .collect();
            assert_eq!(got, want, "query {q:?}");
        }
        // the empty query matches every name, in the input order
        let all: Vec<i64> = filter("", &refs).iter().map(|g| g.id).collect();
        assert_eq!(all, (1..=45).collect::<Vec<i64>>());
        // the rows fold would change, spelled out
        assert_eq!(score("strasse", "Stra\u{df}e Racer"), None);
        assert_eq!(score("caf\u{e9}", "Cafe\u{301} Club"), None);
        assert_eq!(score("izmir", "\u{130}zmir Racing"), Some(19));
    }
}
