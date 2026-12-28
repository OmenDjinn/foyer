//! The PresentMon sessions page's drill-down: which game is open, which session a row of the list means, where the
//! cursor stands and what is shown after each change. The rules were in the NXE theme (`pages/presentmon.slint`:
//! `open`, `open-key`, `settle`, `target`, `sync`, `resel`, `show`, `enter`, `leave-game`); the host works them out now
//! and the theme draws the answer (API 1.21: `Frames.open-game`, `cursor-row`, `enter`, `leave`, `cursor`).
//! SPDX-License-Identifier: GPL-3.0-only

/// One game of `Frames.games`, as far as the drill-down needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    /// the library key of the game ("" when it has none)
    pub key: String,
    /// its name
    pub title: String,
    /// the number in `Frames.sessions` of its first session
    pub first: i64,
    /// how many sessions it has
    pub count: i64,
    /// the number in `Frames.sessions` of the session shown while the game is in front, -1 for none
    pub front: i64,
}

/// The state of the page: what the theme kept in its own properties before API 1.21.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// the games as of the last rebuild of the list
    pub games: Vec<Game>,
    /// the open game's number in `games`, -1 = the list of games
    pub open: i64,
    /// who the open game is, to find it again when the games change: its key, else its name
    open_key: String,
    open_title: String,
    /// the row of the list the cursor stands on
    pub cursor: i64,
    /// the player's cursor has been reported once since the page was filled: from then on the host re-selects
    /// the cursor's row itself (the theme did it from its first focus)
    pub placed: bool,
    /// `Frames.selected` and the number of sessions as of the last look (a change of either is looked at)
    last_selected: i64,
    last_count: i64,
}

impl Default for Page {
    fn default() -> Self {
        Page {
            games: Vec::new(),
            open: -1,
            open_key: String::new(),
            open_title: String::new(),
            cursor: 0,
            placed: false,
            last_selected: -1,
            last_count: 0,
        }
    }
}

impl Page {
    /// How many rows the list has: the games, or the sessions of the open game.
    pub fn rows(&self) -> i64 {
        match self.open_game() {
            None => self.games.len() as i64,
            Some(g) => g.count,
        }
    }

    fn open_game(&self) -> Option<&Game> {
        usize::try_from(self.open)
            .ok()
            .and_then(|i| self.games.get(i))
    }

    /// The number in `Frames.sessions` of what row `i` of the list shows: a game's front session (-1 when it has
    /// none), or the session itself.
    pub fn target(&self, i: i64) -> i64 {
        if self.open >= 0 {
            return self.open_game().map_or(0, |g| g.first) + i;
        }
        usize::try_from(i)
            .ok()
            .and_then(|i| self.games.get(i))
            .map_or(-1, |g| g.front)
    }

    /// Row `i` of the list is in front: the session to show for it (`None`: there is no such row).
    fn show(&self, i: i64) -> Option<i64> {
        (i >= 0 && i < self.rows()).then(|| self.target(i))
    }

    /// The row of the list that shows session `selected`: its game among the games, or its place in the open game
    /// (`None` when it is not in the open game, or there is no such session).
    pub fn row_of(&self, selected: i64) -> Option<i64> {
        if selected < 0 {
            return None;
        }
        let at = match self.open_game() {
            None => self
                .games
                .iter()
                .position(|g| selected >= g.first && selected < g.first + g.count)?
                as i64,
            Some(g) => selected - g.first,
        };
        (at >= 0 && at < self.rows()).then_some(at)
    }

    /// The number of the game that is `key` (else, with no key, called `title`).
    pub fn find(games: &[Game], key: &str, title: &str) -> Option<usize> {
        games.iter().position(|g| {
            if key.is_empty() {
                g.title == title
            } else {
                g.key == key
            }
        })
    }

    /// The page is filled anew: the list of games, the cursor on the first.
    pub fn reset(&mut self) {
        *self = Page::default();
    }

    /// The session in front went away while the list is being rebuilt: the next look is taken whatever it sees
    /// (the theme looked once the new list was in, so a list as long as before still showed the cursor's row).
    pub fn forget(&mut self) {
        self.last_selected = i64::MIN;
    }

    /// The list was rebuilt (`games` are the new ones, `selected` the session in front, `count` the number of
    /// sessions): the open game is found again, or the page goes back to the games when it is gone, the cursor
    /// follows the session in front, and the session to show is answered (`Some(n)`: select number n, `Some(-1)`
    /// clears, `None`: nothing to do).
    pub fn rebuilt(
        &mut self,
        games: Vec<Game>,
        selected: i64,
        count: i64,
        comparing: bool,
    ) -> Option<i64> {
        let before = std::mem::replace(&mut self.games, games);
        let mut show = None;
        if self.open >= 0 {
            match Page::find(&self.games, &self.open_key, &self.open_title) {
                Some(i) => self.open = i as i64,
                None => {
                    // it has no sessions left: the list of games, at the nearest row
                    let was = self.open;
                    self.open = -1;
                    self.open_key.clear();
                    self.open_title.clear();
                    self.cursor = was.min(self.games.len() as i64 - 1).max(0);
                    show = self.show(self.cursor);
                }
            }
        }
        // the list keeps its cursor on a row that is there
        let rows = self.rows();
        if rows > 0 && self.cursor > rows - 1 {
            self.cursor = rows - 1;
        }
        if let Some(s) = self.selected(selected, count, comparing) {
            show = Some(s);
        }
        // the game in front on the list of games shows another session of its own now (a recording ended); it is
        // found among the old games by who it is, and its front is counted from its own first session, so games
        // coming or going before it change nothing
        if self.open < 0 && self.placed {
            let now = usize::try_from(self.cursor)
                .ok()
                .and_then(|at| self.games.get(at));
            if let Some(now) = now {
                let was = Page::find(&before, &now.key, &now.title).map(|i| &before[i]);
                if was.is_some_and(|was| own_front(was) != own_front(now)) && selected != now.front
                {
                    show = Some(now.front);
                }
            }
        }
        show
    }

    /// `Frames.selected` or the number of sessions may have changed: the cursor goes to the row of the session in
    /// front, and when the host cleared it while no comparison is shown, the row the cursor stands on is shown.
    pub fn selected(&mut self, selected: i64, count: i64, comparing: bool) -> Option<i64> {
        if selected == self.last_selected && count == self.last_count {
            return None;
        }
        self.last_selected = selected;
        self.last_count = count;
        if count > 0
            && let Some(at) = self.row_of(selected)
        {
            self.cursor = at;
        }
        if self.placed && self.rows() > 0 && selected < 0 && !comparing {
            let at = self.cursor.clamp(0, self.rows() - 1);
            return self.show(at);
        }
        None
    }

    /// A on row `i`: a game is opened (the cursor on its front session, which is shown), or a session is shown.
    pub fn enter(&mut self, i: i64) -> Option<i64> {
        if i < 0 || i >= self.rows() {
            return None;
        }
        if self.open >= 0 {
            return self.show(i);
        }
        let g = self.games[i as usize].clone();
        self.open_key = g.key;
        self.open_title = g.title;
        self.open = i;
        self.cursor = if g.front >= 0 { g.front - g.first } else { 0 };
        let rows = self.rows();
        self.cursor = self.cursor.clamp(0, (rows - 1).max(0));
        self.show(self.cursor)
    }

    /// B with a game open: back to the games, the cursor on that game, whose front session is shown.
    pub fn leave(&mut self) -> Option<i64> {
        if self.open < 0 {
            return None;
        }
        let was = self.open;
        self.open = -1;
        self.open_key.clear();
        self.open_title.clear();
        self.cursor = was.max(0);
        let rows = self.rows();
        self.cursor = self.cursor.clamp(0, (rows - 1).max(0));
        self.show(self.cursor)
    }

    /// The theme's cursor moved to row `i`: the session to show for it.
    pub fn at(&mut self, i: i64) -> Option<i64> {
        self.placed = true;
        if i < 0 || i >= self.rows() {
            return None;
        }
        self.cursor = i;
        self.show(i)
    }
}

/// The place of a game's front session among its own sessions, -1 for none.
fn own_front(g: &Game) -> i64 {
    if g.front < 0 { -1 } else { g.front - g.first }
}

#[cfg(test)]
#[path = "frames_page_tests.rs"]
mod tests;
