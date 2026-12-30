//! The wall of the Captures page (Theme API 1.42, `Gallery`): a [`ShareTab`] with a shape. The preview, its menu, the
//! delete question and the thumbnails are the Share tab's own; this adds the tabs (videos, screenshots, all), the game
//! filter, the pages, the cursor on a grid and the words over it. A second instance of the machine is made for it: the
//! guide's strip has no shape and works as before.

use std::collections::HashSet;
use std::time::SystemTime;

use super::{Capture, Item, Kind, ShareTab, View};
use crate::captures;
use crate::downloads::size_text;
use crate::ui_words::tr;

/// The tabs, in their order; the page opens on the first.
pub const TABS: [&str; 3] = ["Videos", "Screenshots", "All"];
const VIDEOS: usize = 0;
const SHOTS: usize = 1;
const ALL: usize = 2;

/// The shape of a wall and what it shows.
pub struct Wall {
    pub(super) columns: usize,
    pub(super) rows: usize,
    kind: usize,
    game: Option<String>,
    /// so many of the newest of all keep their pictures, page open or not
    kept: usize,
    /// the games (their folders) nothing but the page itself shows a capture of
    quiet: HashSet<String>,
    /// every capture of every game, newest first
    pub(super) all: Vec<(String, Capture)>,
}

/// The captures there are, of every game, whatever the wall shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// videos
    pub videos: usize,
    /// screenshots
    pub shots: usize,
}

impl Tally {
    /// "8 videos", "8 videos, 3 screenshots"; "" for none.
    pub fn text(&self) -> String {
        let one = |n: usize, one: &str, many: &str| {
            (n > 0).then(|| format!("{n} {}", tr(if n == 1 { one } else { many })))
        };
        [
            one(self.videos, "video", "videos"),
            one(self.shots, "screenshot", "screenshots"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// What `Gallery` shows besides the preview. `view.items` are the cards of the page in front, `view.cursor` is the
/// card among them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WallView {
    /// the cards and the preview
    pub view: View,
    /// the captures the tab and the game filter leave, on all pages
    pub count: usize,
    /// "8 videos · 412 MB", "" for none
    pub count_text: String,
    /// cards across
    pub columns: usize,
    /// cards down
    pub rows: usize,
    /// the page in front, from 0
    pub page: usize,
    /// the pages, at least 1
    pub pages: usize,
    /// "1 of 3", "" with one page
    pub page_text: String,
    /// the names of the tabs
    pub kinds: Vec<String>,
    /// the tab in front
    pub kind: usize,
    /// "All games" or the game of the filter
    pub game_text: String,
}

impl Wall {
    fn keeps(&self, c: &Capture) -> bool {
        (match self.kind {
            VIDEOS => c.kind == Kind::Clip,
            SHOTS => c.kind == Kind::Shot,
            _ => true,
        }) && self.game.as_ref().is_none_or(|g| *g == c.game)
    }

    fn filtered(&self) -> Vec<(String, Capture)> {
        self.all
            .iter()
            .filter(|(_, c)| self.keeps(c))
            .cloned()
            .collect()
    }

    /// The games that have a capture, the one with the newest first.
    fn games(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        self.all
            .iter()
            .map(|(_, c)| c.game.as_str())
            .filter(|g| seen.insert(*g))
            .collect()
    }

    /// Every capture that may be shown outside the page.
    fn open(&self) -> impl Iterator<Item = &(String, Capture)> {
        self.all
            .iter()
            .filter(|(_, c)| !self.quiet.contains(&c.game))
    }

    /// Those of [`ShareTab::keep_newest`].
    pub(super) fn newest(&self) -> impl Iterator<Item = &(String, Capture)> {
        self.open().take(self.kept)
    }

    fn per_page(&self) -> usize {
        (self.columns * self.rows).max(1)
    }
}

impl ShareTab {
    /// This one is a wall of `columns` by `rows` cards that holds every capture.
    pub fn with_wall(mut self, columns: usize, rows: usize) -> ShareTab {
        self.wall = Some(Wall {
            columns: columns.max(1),
            rows: rows.max(1),
            kind: VIDEOS,
            game: None,
            kept: 0,
            quiet: HashSet::new(),
            all: Vec::new(),
        });
        self
    }

    /// The newest `n` captures of all have their pictures from now on, whether the page is open or not (Theme API 1.49,
    /// `Gallery.latest`).
    pub fn keep_newest(mut self, n: usize) -> ShareTab {
        if let Some(w) = &mut self.wall {
            w.kept = n;
        }
        self
    }

    /// The captures of these games (named as their folders are) are for the page alone: the newest ones that are shown outside it
    /// pass them over. True when that is another set than before.
    pub fn keep_quiet(&mut self, games: HashSet<String>) -> bool {
        match &mut self.wall {
            Some(w) if w.quiet != games => w.quiet = games,
            _ => return false,
        }
        true
    }

    pub(super) fn kept(&self) -> impl Iterator<Item = &(String, Capture)> {
        self.wall.iter().flat_map(Wall::newest)
    }

    /// The captures of [`Self::keep_newest`], newest first, with the pictures there are by now.
    pub fn newest(&self, now: SystemTime) -> Vec<Item> {
        let l = self.kept();
        l.map(|(id, c)| self.item(id, c, now)).collect()
    }

    /// The page opened: the first tab, all games, the newest card; the folders are read again.
    pub fn open_wall(&mut self) {
        self.close_preview();
        if let Some(w) = &mut self.wall {
            w.kind = VIDEOS;
            w.game = None;
        }
        self.refilter();
        self.show();
    }

    /// Reads the folders without showing anything: for the counts while the page is closed.
    pub fn peek(&mut self) {
        self.scan();
    }

    /// Where the thumbnail of this capture is, once it was made.
    pub fn thumb_file(&self, id: &str) -> std::path::PathBuf {
        self.cache.join(format!("{id}.jpg"))
    }

    /// The videos and screenshots there are; `None` until the folders were read.
    pub fn tally(&self) -> Option<Tally> {
        let w = self.wall.as_ref()?;
        self.scanned.then(|| {
            let videos = w.all.iter().filter(|(_, c)| c.kind == Kind::Clip).count();
            Tally {
                videos,
                shots: w.all.len() - videos,
            }
        })
    }

    /// The newest video, its thumbnail's id.
    pub fn newest_video(&self) -> Option<&str> {
        let mut l = self.wall.as_ref()?.open();
        l.find(|(_, c)| c.kind == Kind::Clip)
            .map(|(id, _)| id.as_str())
    }

    /// The newest video while the page is closed and there is no thumbnail of it yet: the panel on Home shows it. Then those of
    /// [`Self::keep_newest`].
    pub(super) fn face_wanted(&self) -> Option<&(String, Capture)> {
        let w = self.wall.as_ref()?;
        let face = w.open().find(|(_, c)| c.kind == Kind::Clip);
        let kept = self.kept();
        face.filter(|(id, _)| !self.thumb_file(id).is_file())
            .into_iter()
            .chain(kept.filter(|(id, _)| !self.thumbs.contains_key(id)))
            .find(|(id, _)| !self.no_thumb.contains(id) && !self.busy.contains_key(id))
    }

    /// Takes in a scan of every capture.
    pub(super) fn take_all(&mut self, all: Vec<(String, Capture)>) {
        let Some(w) = &mut self.wall else {
            return self.put_list(all);
        };
        w.all = all;
        // a game whose last capture went is no filter any more
        if w.game
            .as_ref()
            .is_some_and(|g| !w.games().contains(&g.as_str()))
        {
            w.game = None;
        }
        let list = w.filtered();
        self.put_list(list);
    }

    /// The list without this capture (it was moved to the trash).
    pub(super) fn drop_card(&mut self, id: &str) {
        let mut all = match &self.wall {
            Some(w) => w.all.clone(),
            None => self.list.clone(),
        };
        all.retain(|(i, _)| i != id);
        self.take_all(all);
    }

    /// A capture that was just made (it is not in the list yet), in its place among the others. One of the same file
    /// goes: this is what the file is now.
    pub(super) fn put_card(&mut self, id: &str, cap: Capture) {
        let mut all = match &self.wall {
            Some(w) => w.all.clone(),
            None => self.list.clone(),
        };
        all.retain(|(_, c)| c.path != cap.path);
        // newest first, as `captures::scan_with` has them
        let at = all.partition_point(|(_, c)| (c.when, &c.path) > (cap.when, &cap.path));
        all.insert(at, (id.to_string(), cap));
        self.take_all(all);
    }

    /// The tab or the filter changed: the list anew, from the newest.
    fn refilter(&mut self) {
        let Some(w) = &self.wall else { return };
        let list = w.filtered();
        self.close_preview();
        self.list = list;
        self.cursor = 0;
        self.trim_thumbs();
    }

    /// The preview, its menu and the question leave the wall alone.
    fn busy_with_card(&self) -> bool {
        self.menu || self.asking || self.grown.is_some()
    }

    /// Another tab (0 videos, 1 screenshots, 2 all). True when it changed.
    pub fn set_kind(&mut self, kind: usize) -> bool {
        if self.busy_with_card() || kind >= TABS.len() {
            return false;
        }
        match &mut self.wall {
            Some(w) if w.kind != kind => w.kind = kind,
            _ => return false,
        }
        self.refilter();
        true
    }

    /// The next game that has a capture, after the last one all games again. True when it changed.
    pub fn next_game(&mut self) -> bool {
        if self.busy_with_card() {
            return false;
        }
        let Some(w) = &mut self.wall else {
            return false;
        };
        let games = w.games();
        let next = match &w.game {
            None => games.first(),
            Some(g) => games
                .iter()
                .position(|x| x == g)
                .and_then(|i| games.get(i + 1)),
        }
        .map(|g| g.to_string());
        if next == w.game {
            return false;
        }
        w.game = next;
        self.refilter();
        true
    }

    /// The ids of all captures, the newest first.
    pub fn ids(&self) -> Vec<String> {
        let w = self.wall.iter();
        w.flat_map(|w| w.all.iter().map(|(i, _)| i.clone()))
            .collect()
    }

    /// There is a capture of this id.
    pub fn holds(&self, id: &str) -> bool {
        let w = self.wall.as_ref();
        w.is_some_and(|w| w.all.iter().any(|(i, _)| i == id))
    }

    /// The wall on this one capture, which a theme shows elsewhere too (Theme API 1.57): the captures of its game, of every kind, and its
    /// card in front. False when there is none of that id any more.
    pub fn show_card(&mut self, id: &str) -> bool {
        let Some(w) = &mut self.wall else {
            return false;
        };
        let Some(game) = (w.all.iter())
            .find(|(i, _)| i == id)
            .map(|(_, c)| c.game.clone())
        else {
            return false;
        };
        w.kind = ALL;
        w.game = Some(game);
        self.refilter();
        self.cursor = (self.list.iter()).position(|(i, _)| i == id).unwrap_or(0);
        self.trim_thumbs();
        true
    }

    fn go_to(&mut self, to: usize) -> bool {
        if to == self.cursor || to >= self.list.len() {
            return false;
        }
        self.cursor = to;
        self.trim_thumbs();
        true
    }

    /// The cursor one card over (`dx`) or down (`dy`); past a side edge the page turns, on the same row. False when
    /// there is nowhere to go (up from the top row: the theme goes to its tabs).
    pub fn move_by(&mut self, dx: i32, dy: i32) -> bool {
        let Some(w) = &self.wall else { return false };
        if self.busy_with_card() || self.list.is_empty() {
            return false;
        }
        let (cols, per, n) = (w.columns, w.per_page(), self.list.len());
        let at = self.cursor;
        let (page, col, row) = (at / per, at % cols, at % per / cols);
        let pages = n.div_ceil(per);
        let to = if dx > 0 {
            if col + 1 < cols && at + 1 < n {
                Some(at + 1)
            } else {
                (page + 1 < pages).then(|| ((page + 1) * per + row * cols).min(n - 1))
            }
        } else if dx < 0 {
            if col > 0 {
                Some(at - 1)
            } else {
                (page > 0).then(|| (page - 1) * per + row * cols + cols - 1)
            }
        } else if dy > 0 {
            // below a short last row: its last card
            let next = page * per + (row + 1) * cols;
            (row + 1 < w.rows && next < n).then(|| (at + cols).min(n - 1))
        } else if dy < 0 {
            (row > 0).then(|| at - cols)
        } else {
            None
        };
        to.is_some_and(|to| self.go_to(to))
    }

    /// The page before (-1) or after (+1), on the same place or the last card there is.
    pub fn turn(&mut self, by: i32) -> bool {
        let Some(w) = &self.wall else { return false };
        if self.busy_with_card() || self.list.is_empty() {
            return false;
        }
        let per = w.per_page();
        let pages = self.list.len().div_ceil(per) as i64;
        let page = (self.cursor / per) as i64 + i64::from(by);
        if !(0..pages).contains(&page) {
            return false;
        }
        let to = (page as usize * per + self.cursor % per).min(self.list.len() - 1);
        self.go_to(to)
    }

    /// The card of this place on the page in front (a pointer). True when the cursor moved there.
    pub fn select(&mut self, place: usize) -> bool {
        let Some(w) = &self.wall else { return false };
        let per = w.per_page();
        if self.busy_with_card() || place >= per {
            return false;
        }
        self.go_to(self.cursor / per * per + place)
    }

    /// The cards of the page in front and of the one after it, as places in the list.
    pub(super) fn wall_span(&self) -> Option<std::ops::Range<usize>> {
        let per = self.wall.as_ref()?.per_page();
        let from = self.cursor / per * per;
        Some(from..(from + 2 * per).min(self.list.len()))
    }

    /// The words when the wall is empty.
    pub(super) fn wall_empty_text(&self) -> Option<String> {
        let w = self.wall.as_ref()?;
        if !self.list.is_empty() {
            return Some(String::new());
        }
        if w.all.is_empty() {
            return Some(tr("No captures yet"));
        }
        let what = match w.kind {
            VIDEOS => "videos",
            SHOTS => "screenshots",
            _ => "captures",
        };
        Some(match &w.game {
            Some(g) => format!("{} {g}", tr(&format!("No {what} of"))),
            None => tr(&format!("No {what} yet")),
        })
    }

    /// Everything `Gallery` shows but the moving picture; `now` words the days.
    pub fn wall_view(&self, now: SystemTime) -> WallView {
        let mut view = self.view(now);
        let Some(w) = &self.wall else {
            return WallView {
                view,
                ..WallView::default()
            };
        };
        let per = w.per_page();
        view.cursor = self.cursor % per;
        let count = self.list.len();
        let videos = self
            .list
            .iter()
            .filter(|(_, c)| c.kind == Kind::Clip)
            .count();
        let tally = Tally {
            videos,
            shots: count - videos,
        };
        let count_text = if count == 0 {
            String::new()
        } else {
            let bytes = self.list.iter().map(|(_, c)| c.size).sum();
            format!("{} \u{b7} {}", tally.text(), size_text(bytes))
        };
        let (page, pages) = (self.cursor / per, count.div_ceil(per).max(1));
        WallView {
            view,
            count,
            count_text,
            columns: w.columns,
            rows: w.rows,
            page,
            pages,
            page_text: if pages > 1 {
                format!("{} {} {pages}", page + 1, tr("of"))
            } else {
                String::new()
            },
            kinds: TABS.iter().map(|t| tr(t)).collect(),
            kind: w.kind,
            game_text: w.game.clone().unwrap_or_else(|| tr("All games")),
        }
    }

    /// The legend of the page, `(glyph, label)` not translated. `tabs`: the theme's focus is on the tabs.
    pub fn wall_hints(&self, tabs: bool) -> Vec<(&'static str, &'static str)> {
        let Some(w) = &self.wall else {
            return Vec::new();
        };
        if let Some(g) = &self.grown {
            return self.grown_hints(g);
        }
        if self.menu {
            return captures::menu_hints();
        }
        let card = self.list.get(self.cursor).filter(|_| !tabs);
        let mut v = Vec::new();
        match card.map(|(_, c)| c.kind) {
            Some(Kind::Clip) => v.push(("a", "Play")),
            Some(Kind::Shot) => v.push(("a", "View")),
            None => {}
        }
        v.push(("b", "Back"));
        if !w.all.is_empty() {
            v.push(("x", "Filter by game"));
        }
        if card.is_some() {
            v.push(("start", "Options"));
        }
        v
    }
}

#[cfg(test)]
#[path = "share_tab_wall_tests.rs"]
mod tests;
