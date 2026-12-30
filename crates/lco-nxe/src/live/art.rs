//! The pictures of a game: the page to choose them from, and the changes the SteamGrid mod makes to them.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::choose::{self, Chooser, Covers, Item, KINDS, Want, kinds, label};

const NO_KEY: &str =
    "SteamGridDB wants a key. In Lutris: right-click a game, SteamGrid, SteamGridDB API key.";
const NO_GAME: &str = "SteamGridDB does not know this game.";
const NO_PROGRAM: &str = "The SteamGrid mod of Lutris cannot be started.";
const OLD_MOD: &str = "The SteamGrid mod of Lutris is too old for these. A newer one has them.";
const BUSY: &str = "The last change is still being made.";

#[derive(Default)]
pub(super) struct Art {
    program: OnceCell<(choose::Dirs, Program)>,
    chooser: RefCell<Option<Chooser>>,
    /// which start of the chooser: its numbers begin anew each time
    start: Cell<u64>,
    page: RefCell<Option<Page>>,
    change: RefCell<Option<Change>>,
    /// E3-5b.2: the rows changed and one flush to the host is queued
    again: Cell<bool>,
}

impl Art {
    pub(super) fn set(&self, dirs: choose::Dirs, program: Program) {
        let _ = self.program.set((dirs, program));
    }
}

#[derive(Default)]
struct Section {
    items: Vec<Item>,
    /// the same, as the page draws them
    model: Rc<VecModel<Value>>,
    now: Option<i64>,
    chosen: bool,
    more: bool,
    /// the page of the list that comes next
    next: u32,
    /// the wish that has no answer yet
    wish: Option<u64>,
    /// only the mark is wanted, the pictures are there
    only_now: bool,
    asked: bool,
    note: String,
}

struct Page {
    key: String,
    game: choose::Game,
    at: usize,
    sections: [Section; KINDS.len()],
    wishes: HashMap<u64, usize>,
}

/// what the mod was told to do and has not done yet
struct Change {
    no: u64,
    id: i64,
    name: String,
    want: Want,
}

impl Live {
    pub(super) fn has_art(&self) -> bool {
        self.writer.is_some() && self.art_menu.program.get().is_some()
    }
    fn art_game(&self, key: &str) -> Option<choose::Game> {
        let rows = self.rows.borrow();
        let r = rows.iter().find(|r| r.key == key)?;
        Some(choose::Game {
            id: r.id,
            slug: r.slug.clone(),
            name: r.name.clone(),
            service: r.service.clone(),
            appid: r.appid.clone(),
            mark: self.own_cover(r.id).mark,
        })
    }
    /// The kinds of pictures there are to choose from, each with its place in [`KINDS`].
    fn art_kinds(&self) -> impl Iterator<Item = (usize, (&'static str, &'static str))> {
        kinds(self.shows_covers())
    }
    fn art_ask(&self, game: &choose::Game, want: &Want) -> Option<u64> {
        let (dirs, program) = self.art_menu.program.get()?;
        let mut c = self.art_menu.chooser.borrow_mut();
        c.get_or_insert_with(|| {
            let run = self.art_menu.start.get() + 1;
            self.art_menu.start.set(run);
            Chooser::new(dirs.clone(), program.clone(), move |no, said| {
                post(move |h| {
                    if h.art_menu.start.get() == run {
                        h.art_said(no, said);
                    }
                })
            })
        })
        .ask(game, want)
    }
    /// Has the mod change the pictures of a game, after Lutris' data were saved as before any other change.
    pub(super) fn art_change(self: &Rc<Live>, key: &str, want: Want) -> bool {
        let Some(game) = self.art_game(key) else {
            return false;
        };
        if self.art_menu.change.borrow().is_some() || self.writing.get() {
            self.refuse(BUSY);
            return false;
        }
        if !self.has_art() {
            self.refuse(NO_PROGRAM);
            return false;
        }
        *self.art_menu.change.borrow_mut() = Some(Change {
            no: 0,
            id: game.id,
            name: game.name.clone(),
            want: want.clone(),
        });
        self.art_publish();
        let id = game.id;
        self.write(
            move |w| w.before_outside_change(id),
            move |h, r| {
                let no = r.map(|()| h.art_ask(&game, &want));
                if let Ok(Some(no)) = no {
                    if let Some(c) = h.art_menu.change.borrow_mut().as_mut() {
                        c.no = no;
                    }
                    return;
                }
                h.art_menu.change.replace(None);
                h.art_publish();
                match no {
                    Err(e) => h.not_written(&e),
                    _ => h.refuse(NO_PROGRAM),
                }
                h.art_rest();
            },
        );
        true
    }
    /// a picture is being changed; whoever asks is told so
    pub(super) fn art_busy(self: &Rc<Live>) -> bool {
        let busy = self.art_menu.change.borrow().is_some();
        if busy {
            self.refuse(BUSY);
        }
        busy
    }
    // ---- the page
    pub(super) fn art_open(&self, key: &str) {
        let Some(game) = self.art_game(key) else {
            return;
        };
        self.put("Artwork", "title", s(&game.name));
        self.put("Artwork", "game-key", s(key));
        self.put("Artwork", "available", b(self.has_art()));
        *self.art_menu.page.borrow_mut() = Some(Page {
            key: key.into(),
            game,
            at: 0,
            sections: Default::default(),
            wishes: HashMap::new(),
        });
        self.art_section(0);
    }
    /// the page is out of sight
    pub(super) fn art_close(&self) {
        if self.art_menu.page.replace(None).is_some() {
            self.put("Artwork", "items", rows(vec![]));
            self.put("Artwork", "game-key", s(""));
            self.put("Artwork", "message", s(""));
            self.art_publish();
            self.art_rest();
        }
    }
    /// a page has been left
    pub(super) fn art_left(&self) {
        if self.top().route != "pictures" {
            self.art_close();
        }
    }
    /// the program ends when nobody needs it
    fn art_rest(&self) {
        if self.art_menu.page.borrow().is_none() && self.art_menu.change.borrow().is_none() {
            self.art_menu.chooser.replace(None);
        }
    }
    pub(super) fn art_section(&self, i: usize) {
        {
            let mut page = self.art_menu.page.borrow_mut();
            let Some(p) = page.as_mut() else { return };
            if !self.art_kinds().any(|(k, _)| k == i) {
                return;
            }
            p.at = i;
        }
        self.art_list(i, false);
        self.art_show(true);
    }
    /// the first pictures of a section, or the next ones
    fn art_list(&self, i: usize, go_on: bool) {
        let mut page = self.art_menu.page.borrow_mut();
        let Some(p) = page.as_mut() else { return };
        let sec = &mut p.sections[i];
        if sec.wish.is_some() || sec.asked && !(go_on && sec.more) {
            return;
        }
        sec.asked = true;
        sec.only_now = false;
        sec.note.clear();
        let want = Want::List {
            kind: KINDS[i].0,
            page: sec.next,
        };
        sec.wish = self.art_ask(&p.game, &want);
        match sec.wish {
            Some(no) => {
                p.wishes.insert(no, i);
            }
            None => {
                sec.note = NO_PROGRAM.into();
                sec.asked = false;
            }
        }
    }
    pub(super) fn art_more(&self) {
        let at = self.art_menu.page.borrow().as_ref().map(|p| p.at);
        if let Some(i) = at {
            self.art_list(i, true);
            self.art_show(false);
        }
    }
    /// E3-5b.1: the rows of the section in front go to the host again after a picture of a
    /// row arrived (the host holds a copy: an edit of Live's own model in place does not reach it).
    fn art_items_again(&self) {
        // E3-5b.2: 200 thumbnails would convert and put the whole list 200 times. The first one marks the list and queues
        // one flush behind the pictures already waiting in the event loop; the rest only find the mark.
        if self.art_menu.again.replace(true) {
            return;
        }
        post(|h| {
            h.art_menu.again.set(false);
            h.art_items_put();
        });
    }
    /// The rows of the section in front, put to the host once.
    fn art_items_put(&self) {
        let m = {
            let page = self.art_menu.page.borrow();
            page.as_ref()
                .map(|p| Value::Model(ModelRc::from(p.sections[p.at].model.clone())))
        };
        if let Some(m) = m {
            self.put("Artwork", "items", m);
        }
    }
    /// the section in front, as it is now
    fn art_show(&self, turned: bool) {
        let page = self.art_menu.page.borrow();
        let Some(p) = page.as_ref() else { return };
        let sec = &p.sections[p.at];
        if turned {
            let m = Value::Model(ModelRc::from(sec.model.clone()));
            self.put("Artwork", "items", m);
            self.put("Artwork", "kind", s(KINDS[p.at].0));
            let l: Vec<Value> = self
                .art_kinds()
                .map(|(i, k)| {
                    self.made(
                        "choice",
                        &[
                            ("id", s(k.0)),
                            ("label", s(k.1)),
                            ("enabled", b(true)),
                            ("checked", b(i == p.at)),
                        ],
                    )
                })
                .collect();
            self.put("Artwork", "kinds", rows(l));
        } else {
            // E3-5b.1: typed, the host holds a copy of the rows: Live's edits in place (marks, pictures, more rows) go in again
            let m = Value::Model(ModelRc::from(sec.model.clone()));
            self.put("Artwork", "items", m);
        }
        self.put("Artwork", "message", s(&sec.note));
        self.put("Artwork", "more", b(sec.more));
        self.put("Artwork", "chosen", b(sec.chosen));
        self.art_publish();
    }
    /// Artwork.state: "" closed | "saving" a change is being made | "loading" a list is on its way | "ready" | "no-key" | "no-game" | "error"
    /// ("off" does not occur here). A change in flight wins over a list on its way.
    fn art_publish(&self) {
        let state = {
            let page = self.art_menu.page.borrow();
            match page.as_ref() {
                None => "",
                Some(_) if self.art_menu.change.borrow().is_some() => "saving",
                Some(p) => {
                    let sec = &p.sections[p.at];
                    if sec.wish.is_some() {
                        "loading"
                    } else {
                        art_note_state(&sec.note)
                    }
                }
            }
        };
        self.put("Artwork", "state", s(state));
    }
    /// the section of a kind ("hero" | "wide" | "logo" | "cover" | "square") comes to the front
    pub(super) fn art_section_of(&self, kind: &str) {
        if let Some(i) = KINDS.iter().position(|k| k.0 == kind) {
            self.art_section(i);
        }
    }
    /// the picture with this `ArtItem.id` of the section in front becomes the game's
    pub(super) fn art_choose(self: &Rc<Live>, id: &str) {
        let at = {
            let page = self.art_menu.page.borrow();
            page.as_ref().and_then(|p| {
                p.sections[p.at]
                    .items
                    .iter()
                    .position(|x| x.id.to_string() == id)
            })
        };
        if let Some(k) = at {
            self.art_use(k);
        }
    }
    fn art_mark(sec: &Section) {
        for (k, item) in sec.items.iter().enumerate() {
            let Some(v) = sec.model.row_data(k) else {
                break;
            };
            let on = sec.now == Some(item.id);
            if field(&v, "current") != b(on) {
                let line = lco_core::ui_words::art_byline(
                    &item.by,
                    item.width as i64,
                    item.height as i64,
                    &item.style.replace('_', " "),
                    on,
                );
                sec.model
                    .set_row_data(k, with(&v, &[("current", b(on)), ("byline", s(&line))]));
            }
        }
    }
    /// the picture that is pressed becomes the game's
    pub(super) fn art_use(self: &Rc<Live>, k: usize) {
        let what = {
            let page = self.art_menu.page.borrow();
            page.as_ref().and_then(|p| {
                let sec = &p.sections[p.at];
                let item = sec.items.get(k)?;
                let same = sec.chosen && sec.now == Some(item.id);
                Some((p.key.clone(), KINDS[p.at].0, item.id, same))
            })
        };
        let Some((key, kind, pick, same)) = what else {
            return;
        };
        if same {
            self.sound("accept");
            self.toast(&format!(
                "This {} is in use.",
                words(kind, self.shows_covers())
            ));
        } else if self.art_change(&key, Want::Use { kind, pick }) {
            self.sound("accept");
        }
    }
    /// the pictures of a kind ("" = of every kind) go back to what they were
    pub(super) fn art_reset(self: &Rc<Live>, kind: &str) {
        let key = self.art_menu.page.borrow().as_ref().map(|p| p.key.clone());
        let want = match self.art_kinds().find(|(_, k)| k.0 == kind) {
            Some((_, k)) => Want::Reset(Some(k.0)),
            None if kind.is_empty() => Want::Reset(None),
            None => return,
        };
        if let Some(key) = key
            && self.art_change(&key, want)
        {
            self.sound("accept");
        }
    }
    // ---- what the program says
    fn art_said(self: &Rc<Live>, no: u64, said: choose::Said) {
        let mine = self
            .art_menu
            .change
            .borrow()
            .as_ref()
            .is_some_and(|c| c.no == no);
        if mine {
            if let Some(c) = self.art_menu.change.replace(None) {
                self.art_publish();
                self.art_changed(c, said);
            }
        } else {
            self.art_listed(no, said);
        }
        self.art_rest();
    }
    fn art_changed(self: &Rc<Live>, c: Change, said: choose::Said) {
        use choose::Said;
        let none = match said {
            Said::Done(none) => none,
            Said::NoKey => return self.refuse(NO_KEY),
            Said::NoGame => return self.refuse(NO_GAME),
            Said::NotKnown => return self.refuse(OLD_MOD),
            Said::Failed(e) => {
                tracing::warn!("pictures of {}: {e}", c.id);
                if e.starts_with("Can't reach SteamGridDB") {
                    return self.refuse("SteamGridDB could not be reached.");
                }
                return self.refuse(&format!("The picture could not be changed: {e}"));
            }
            Said::List { .. } | Said::Small(..) => return,
        };
        // the old ones are let go of and asked for again
        for h in [
            &self.heroes,
            &self.logos,
            &self.wides,
            &self.covers,
            &self.squares,
        ] {
            if let Some(h) = h.get() {
                h.reached();
            }
        }
        self.art.borrow_mut().remove(&c.id);
        self.thumb_forget(c.id);
        let other = matches!(
            c.want,
            Want::Use {
                kind: "hero" | "logo",
                ..
            } | Want::Reset(Some("hero" | "logo"))
        );
        // the upright ones go with the square one: they are asked for anew (the program has just put in the one that was chosen itself)
        let upright = matches!(
            c.want,
            Want::Use { kind: "cover", .. } | Want::Reset(Some("cover"))
        );
        if self.square_covers() && !other && !upright {
            own_pictures::forget(&self.covers_dir, c.id);
        }
        self.front_forget(c.id);
        self.hero_kept.borrow_mut().retain(|k| k.0 != c.id);
        self.logo_kept.borrow_mut().retain(|k| k.0 != c.id);
        self.wide_kept.borrow_mut().retain(|k| k.0 != c.id);
        let gone = self.wide_slots.borrow_mut().forget(c.id);
        for i in gone {
            // or two places would have the game, and the row would make room for both
            self.wide_put(i, &[("key", s(""))]);
        }
        for shown in [&self.hero_shown, &self.logo_shown] {
            if shown.get() == c.id {
                shown.set(0);
            }
        }
        if matches!(c.want, Want::Reset(None | Some("logo"))) {
            self.logo_forget(c.id);
        }
        self.hero.set(0);
        self.wide.set(0);
        self.reread();
        self.hero_look();
        self.sound("accept");
        let (name, shows) = (&c.name, self.shows_covers());
        self.toast(&match &c.want {
            Want::Use { kind, .. } => format!("{} changed", label(kind, shows)),
            Want::Reset(Some(kind)) => format!("{} is back to default", label(kind, shows)),
            Want::Reset(None) => format!("{name} has its default pictures again"),
            Want::Auto if none.len() == self.art_kinds().count() => {
                format!("SteamGridDB has no pictures for {name}")
            }
            Want::Auto if none.is_empty() => format!("Pictures of {name} replaced"),
            Want::Auto => {
                let l: Vec<String> = none.iter().map(|k| words(k, shows)).collect();
                format!(
                    "Pictures of {name} replaced; SteamGridDB has no {}",
                    l.join(" and no ")
                )
            }
            Want::List { .. } => return,
        });
        let mut page = self.art_menu.page.borrow_mut();
        let Some(p) = page.as_mut().filter(|p| p.game.id == c.id) else {
            return;
        };
        let at = |kind: &str| KINDS.iter().position(|k| k.0 == kind);
        match &c.want {
            Want::Use { kind, pick } => {
                if let Some(i) = at(kind) {
                    let sec = &mut p.sections[i];
                    sec.now = Some(*pick);
                    sec.chosen = true;
                    Live::art_mark(sec);
                }
            }
            Want::Reset(Some(kind)) => {
                if let Some(i) = at(kind) {
                    let sec = &mut p.sections[i];
                    sec.now = None;
                    sec.chosen = false;
                    Live::art_mark(sec);
                    // which one is it now?
                    if sec.wish.is_none() {
                        let want = Want::List {
                            kind: KINDS[i].0,
                            page: 0,
                        };
                        if let Some(no) = self.art_ask(&p.game, &want) {
                            sec.only_now = true;
                            sec.wish = Some(no);
                            p.wishes.insert(no, i);
                        }
                    }
                }
            }
            _ => {}
        }
        drop(page);
        self.art_show(false);
    }
    fn art_listed(&self, no: u64, said: choose::Said) {
        use choose::Said;
        {
            let mut page = self.art_menu.page.borrow_mut();
            let Some(p) = page.as_mut() else { return };
            let Some(&i) = p.wishes.get(&no) else {
                return;
            };
            let sec = &mut p.sections[i];
            let note = match said {
                Said::Small(id, pic) => {
                    if let Some(k) = sec.items.iter().position(|x| x.id == id)
                        && let Some(v) = sec.model.row_data(k)
                    {
                        let img = Value::Image(Image::from_rgba8(pic));
                        let v = with(&v, &[("image", img), ("has-image", b(true))]);
                        sec.model.set_row_data(k, v);
                    }
                    drop(page);
                    self.art_items_again();
                    return;
                }
                Said::List {
                    items,
                    now,
                    chosen,
                    more,
                } => {
                    sec.now = now;
                    sec.chosen = chosen;
                    if !sec.only_now {
                        sec.more = more;
                        sec.next += 1;
                        for x in items {
                            if sec.items.iter().any(|o| o.id == x.id) {
                                continue;
                            }
                            sec.model.push(self.made(
                                "art",
                                &[
                                    ("id", s(&x.id.to_string())),
                                    ("by", s(&x.by)),
                                    ("width", n(x.width as f64)),
                                    ("height", n(x.height as f64)),
                                    ("style", s(&x.style.replace('_', " "))),
                                    ("current", b(sec.now == Some(x.id))),
                                    // 1.22: "by", the size and the style in one line
                                    (
                                        "byline",
                                        s(&lco_core::ui_words::art_byline(
                                            &x.by,
                                            x.width as i64,
                                            x.height as i64,
                                            &x.style.replace('_', " "),
                                            sec.now == Some(x.id),
                                        )),
                                    ),
                                ],
                            ));
                            sec.items.push(x);
                        }
                    }
                    Live::art_mark(sec);
                    if sec.items.is_empty() {
                        let what = words(KINDS[i].0, self.shows_covers());
                        format!("SteamGridDB has no {what} for this game.")
                    } else {
                        String::new()
                    }
                }
                Said::NoKey => NO_KEY.into(),
                Said::NoGame => NO_GAME.into(),
                Said::NotKnown => OLD_MOD.into(),
                Said::Failed(e) => {
                    tracing::warn!("pictures of {}: {e}", p.game.id);
                    // another visit of the section tries again
                    sec.asked = !sec.items.is_empty();
                    "SteamGridDB could not be reached.".into()
                }
                Said::Done(_) => return,
            };
            if sec.wish == Some(no) {
                sec.wish = None;
                sec.only_now = false;
            }
            sec.note = note;
        }
        self.art_show(false);
    }
}

/// the `Artwork.state` a section's note means: no note = ready; the two known refusals; "has no" is a finished list; the rest is an error
fn art_note_state(note: &str) -> &'static str {
    match note {
        "" => "ready",
        NO_KEY => "no-key",
        NO_GAME => "no-game",
        _ if note.starts_with("SteamGridDB has no ") => "ready",
        _ => "error",
    }
}

/// its name within a sentence
fn words(kind: &str, shows: Covers) -> String {
    label(kind, shows).to_lowercase()
}
