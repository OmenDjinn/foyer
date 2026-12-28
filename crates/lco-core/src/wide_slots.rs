//! The three slots of `WideCovers.items` (End 3, E3-2b.2): which slot the wide picture of the game in front goes to, and
//! the order in which a slot's members are written, so that a theme never sees a key with the old picture. Host-neutral:
//! the NXE host writes the steps into its Slint model, the Hub into its typed list.
//! SPDX-License-Identifier: GPL-3.0-only

/// How many slots there are.
pub const SLOTS: usize = 3;

/// One member of a slot that a step writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// `key`: the game's key, or "" for none
    Key(String),
    /// `image` and `has-image: true`
    Image,
    /// `at`: the place in the row
    At(usize),
}

/// One slot and what is written into it, in this order.
pub type Step = (usize, Vec<Part>);

/// Which game and picture each slot holds, and the slot that was used last.
#[derive(Clone, Default, Debug)]
pub struct WideSlots {
    places: [(i64, String, usize); SLOTS],
    last: usize,
}

impl WideSlots {
    /// Does a slot hold this game's picture of this make?
    pub fn holds(&self, id: i64, mark: &str) -> bool {
        id != 0 && self.places.iter().any(|p| p.0 == id && p.1 == mark)
    }

    /// Game `id` is gone: the slots that held it are emptied, and these are their numbers.
    pub fn forget(&mut self, id: i64) -> Vec<usize> {
        let mut gone = vec![];
        if id == 0 {
            return gone;
        }
        for (i, p) in self.places.iter_mut().enumerate() {
            if p.0 == id {
                *p = Default::default();
                gone.push(i);
            }
        }
        gone
    }

    /// The wide picture of game `id` (picture made as `mark`, one that is at hand) stands at place `at` of the row in front.
    /// The steps to write: a place that already holds it only moves its `at`; otherwise a slot that is not the one used last
    /// is taken, the same game's other picture is let go first (at most once).
    pub fn show(&mut self, id: i64, mark: &str, at: usize) -> Vec<Step> {
        let there = self.places.iter().position(|p| p.0 == id && p.1 == mark);
        let i = there.unwrap_or((self.last + 1) % SLOTS);
        self.last = i;
        if there.is_some_and(|i| self.places[i].2 == at) {
            return vec![];
        }
        let mut steps: Vec<Step> = vec![];
        // key "" first, then the picture and the place, the key last
        if there.is_none() {
            if let Some(old) = self.places.iter().position(|p| p.0 == id) {
                self.places[old] = Default::default();
                steps.push((old, vec![Part::Key(String::new())]));
            }
            steps.push((i, vec![Part::Key(String::new()), Part::Image]));
        }
        steps.push((i, vec![Part::At(at)]));
        steps.push((i, vec![Part::Key(id.to_string())]));
        self.places[i] = (id, mark.to_string(), at);
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_picture_takes_the_slot_after_the_last_and_the_key_comes_last() {
        let mut w = WideSlots::default();
        let s = w.show(7, "m", 2);
        assert_eq!(
            s,
            vec![
                (1, vec![Part::Key(String::new()), Part::Image]),
                (1, vec![Part::At(2)]),
                (1, vec![Part::Key("7".into())]),
            ]
        );
        assert!(w.holds(7, "m"));
        assert!(!w.holds(7, "other"));
    }

    #[test]
    fn the_same_picture_at_the_same_place_writes_nothing_and_at_another_only_moves() {
        let mut w = WideSlots::default();
        w.show(7, "m", 2);
        assert!(w.show(7, "m", 2).is_empty());
        assert_eq!(
            w.show(7, "m", 3),
            vec![(1, vec![Part::At(3)]), (1, vec![Part::Key("7".into())])]
        );
    }

    #[test]
    fn a_game_with_another_picture_lets_the_old_slot_go_first() {
        let mut w = WideSlots::default();
        w.show(7, "a", 0);
        let s = w.show(7, "b", 0);
        assert_eq!(s[0], (1, vec![Part::Key(String::new())]));
        assert_eq!(s[1].0, 2);
        assert!(!w.holds(7, "a"));
        assert!(w.holds(7, "b"));
    }

    #[test]
    fn a_game_that_is_gone_empties_the_slots_that_held_it() {
        let mut w = WideSlots::default();
        w.show(7, "m", 2);
        w.show(8, "m", 0);
        assert_eq!(w.forget(7), vec![1]);
        assert!(!w.holds(7, "m") && w.holds(8, "m"));
        assert!(w.forget(7).is_empty());
    }

    #[test]
    fn a_slot_nobody_took_belongs_to_no_game() {
        let mut w = WideSlots::default();
        // the empty places are number 0: no game has it
        assert!(!w.holds(0, "") && w.forget(0).is_empty());
        w.show(5, "m", 4);
        assert!(w.holds(5, "m") && !w.holds(0, ""));
        assert_eq!(w.forget(0), Vec::<usize>::new());
        assert!(w.holds(5, "m"));
    }
}
