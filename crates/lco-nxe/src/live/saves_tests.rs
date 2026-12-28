//! Ludusavi's list of games that are left out: whose name and whose title stand in it. Ludusavi itself is never started here,
//! what it would answer is given.
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::unlocks::tests::game;

/// A library with games of these names (their slugs: game-1, game-2, ...), and a list with these.
fn rig(names: &[&str], left: &[&str]) -> Rig {
    let r = rig_on("_golden-api144");
    let d = |n: &str| r.tmp.path().join(n);
    *r.live.rows.borrow_mut() = (names.iter().zip(1..))
        .map(|(name, id)| Row {
            name: name.to_string(),
            ..game(id, 0, false, false)
        })
        .collect();
    std::fs::create_dir_all(d("ludusavi")).unwrap();
    *r.live.saves.ludu.borrow_mut() = Some(d("ludusavi"));
    let cfg = Cfg {
        program: lco_media::saves::Program {
            path: d("no-such-program"),
            first: vec![],
        },
        settings: d("saves.toml"),
        data: d("data"),
        roots: r.live.disk_roots(),
        ludu: Some(d("ludusavi")),
    };
    assert!(r.live.saves.cfg.set(cfg).is_ok());
    let left: Vec<String> = left.iter().map(|x| x.to_string()).collect();
    r.live.ludu_change(|c| c.set_ignored_games(&left));
    r
}

impl Rig {
    fn left(&self) -> Vec<String> {
        self.live.ludu().unwrap().ignored_games()
    }
    /// Ludusavi's answer about the first games of the library
    fn answer(&self, titles: &[&str], other: bool) {
        let games: Vec<Game> = (1..=titles.len())
            .map(|k| self.live.saves_game(&k.to_string()).unwrap())
            .collect();
        let titles: Vec<String> = titles.iter().map(|t| t.to_string()).collect();
        self.live.ludu_named(&games, &titles, other);
    }
    fn stored(&self) -> Vec<(String, String)> {
        self.live.saves_settings().titles.into_iter().collect()
    }
    /// The user ticks (or unticks) the row with this title.
    fn tick(&self, title: &str) {
        let c = self.live.ludu().unwrap();
        let l = self.live.ludu_games(&c);
        let i = l.iter().position(|x| x.0 == title).unwrap();
        self.live.saves_check("saves-ignored", i);
    }
}

#[test]
fn every_game_of_a_name_that_was_left_out_stays_left_out() {
    let r = rig(&["Same", "Same", "Blue"], &["Zebra", "Same", "Blue"]);
    r.answer(&["Same (2001)", "Same (2023)"], false);
    assert_eq!(r.left(), ["Zebra", "Same (2001)", "Same (2023)", "Blue"]);
    let title = |g: &str, t: &str| (g.to_string(), t.to_string());
    assert_eq!(
        r.stored(),
        [
            title("game-1", "Same (2001)"),
            title("game-2", "Same (2023)")
        ]
    );
    // the same answer again changes nothing
    r.answer(&["Same (2001)", "Same (2023)"], false);
    assert_eq!(r.left(), ["Zebra", "Same (2001)", "Same (2023)", "Blue"]);
}

#[test]
fn the_name_stays_for_a_game_ludusavi_does_not_know() {
    let r = rig(&["Same", "Same"], &["Same", "Blue"]);
    r.answer(&["Same (2001)", ""], true);
    assert_eq!(r.left(), ["Same", "Blue", "Same (2001)"]);
    assert_eq!(r.stored().len(), 1);
    // one it does not know at all: nothing is written
    let r = rig(&["Homemade"], &["Homemade"]);
    r.answer(&[""], true);
    assert_eq!(r.left(), ["Homemade"]);
    assert!(r.stored().is_empty());
}

/// "Resident Evil 4" is the game of 2005 for Ludusavi, and the name the library has for the one of 2023.
#[test]
fn the_entry_of_another_game_is_never_touched() {
    let r = rig(&["Evil 4"], &["Evil 4"]);
    r.answer(&["Evil 4 (2023)"], true);
    assert_eq!(r.left(), ["Evil 4", "Evil 4 (2023)"]);
    r.tick("Evil 4 (2023)");
    assert_eq!(r.left(), ["Evil 4"]);
    r.tick("Evil 4 (2023)");
    assert_eq!(r.left(), ["Evil 4", "Evil 4 (2023)"]);
    // its title is known: there is nothing to ask, and no answer takes the other one out
    assert!(r.live.saves.asker.get().is_none());
}

#[test]
fn an_answer_that_comes_after_the_untick_adds_nothing() {
    let r = rig(&["Same"], &["Blue"]);
    r.answer(&["Same (2001)"], false);
    assert_eq!(r.left(), ["Blue"]);
    assert_eq!(r.stored().len(), 1);
}
