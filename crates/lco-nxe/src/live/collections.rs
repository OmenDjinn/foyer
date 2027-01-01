//! The Collections page of Home: Favourites and Lutris' categories as a list, and what can be done to one (show its games,
//! add or remove games, rename, delete, a new one). The writes are `organize`'s, as in a game's menu. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::categories::Renamed;

/// the owner of the games list of a collection (Picker) and of its name (TextEntry)
const GAMES: &str = "coll-games:";
const NAME: &str = "coll-name:";
const NEW: &str = "coll-new";

impl Live {
    /// Favourites and the categories, and the one being edited while it has no games
    fn coll_groups(&self) -> Vec<(String, String, Vec<usize>)> {
        let mut g = self.groups("categories");
        if let Some(c) = self.coll.borrow().as_ref()
            && !g.iter().any(|x| &x.0 == c)
        {
            g.push((c.clone(), c.clone(), vec![]));
        }
        g
    }
    /// The list again; `Channels.sub-current` is where the edited one stands now, -1 when it is gone.
    fn coll_show(&self) {
        let g = self.coll_groups();
        let at = self
            .coll
            .borrow()
            .as_ref()
            .and_then(|c| g.iter().position(|x| &x.0 == c))
            .map_or(-1.0, |i| i as f64);
        self.put("Channels", "sub", rows(self.subs("categories", &g)));
        self.put("Channels", "sub-current", n(at));
        self.put_sub_empty("categories", g.is_empty());
        self.group_detail();
    }
    pub(super) fn coll_open(self: &Rc<Live>) {
        *self.coll.borrow_mut() = None;
        self.coll_show();
        self.put("Channels", "sub-current", n(0.0));
        self.put("Channels", "group", s("categories"));
        self.put("Channels", "group-label", s("Collections"));
        self.group_detail();
        self.go("home", "", "collections");
    }
    /// the name of a collection from the id of its channel ("category:<name>")
    fn coll_of(target: &str) -> String {
        target
            .strip_prefix("category:")
            .unwrap_or(target)
            .to_string()
    }
    fn coll_label(c: &str) -> String {
        if c == FAVOURITES {
            "Favourites".into()
        } else {
            c.into()
        }
    }
    fn coll_names(&self) -> Vec<String> {
        self.coll_groups()
            .into_iter()
            .filter(|g| g.0 != FAVOURITES)
            .map(|g| g.0)
            .collect()
    }
    /// Menu on a collection: its games, its name, away with it (Favourites: only its games)
    pub(super) fn coll_menu(&self, target: &str) -> bool {
        let c = Self::coll_of(target);
        if !self.coll_groups().iter().any(|g| g.0 == c) {
            return false;
        }
        let mut m = vec![organize::MenuRow {
            id: "coll.games",
            label: "Add or remove games",
            hint: String::new(),
            icon: "folder-plus",
        }];
        if c != FAVOURITES {
            m.push(organize::MenuRow {
                id: "coll.rename",
                label: "Rename",
                hint: String::new(),
                icon: "edit",
            });
            m.push(organize::MenuRow {
                id: "coll.delete",
                label: "Delete",
                hint: String::new(),
                icon: "trash",
            });
        }
        self.menu(&Self::coll_label(&c), target, 1, &m);
        self.put("Actions", "menu-target-kind", s("collection"));
        self.menu_subtitle();
        true
    }
    pub(super) fn coll_do(self: &Rc<Live>, id: &str, target: &str) {
        let c = Self::coll_of(target);
        // the menu it came from goes first: what it opens returns to the page
        if matches!(id, "coll.games" | "coll.rename" | "coll.delete") {
            self.close_layers();
        }
        match id {
            "coll.pick" => {
                self.accept();
                *self.coll.borrow_mut() = Some(c);
                self.coll_show();
            }
            "coll.show" => {
                if self.groups("categories").iter().any(|g| g.0 == c) {
                    self.accept();
                    self.open_group("categories", &c);
                } else {
                    self.refuse("There are no games in it yet.");
                }
            }
            "coll.games" => {
                *self.coll.borrow_mut() = Some(c.clone());
                self.accept();
                self.coll_games(&c, true);
            }
            "coll.rename" if c != FAVOURITES => {
                *self.coll.borrow_mut() = Some(c.clone());
                self.put("TextEntry", "title", s(&format!("Rename {c}")));
                self.put("TextEntry", "hint", s("Its games stay in it."));
                let value: Vec<char> = c.chars().collect();
                self.type_in(
                    "osk",
                    Entry {
                        owner: format!("{NAME}{c}"),
                        cursor: value.len(),
                        value,
                        shift: false,
                        page: "alpha",
                    },
                );
            }
            "coll.delete" if c != FAVOURITES => {
                *self.coll.borrow_mut() = Some(c.clone());
                self.ask(
                    "coll-delete",
                    &format!("Delete {c}?"),
                    "Only the collection goes. Its games stay in your library.",
                    &["Delete", "Cancel"],
                );
            }
            "coll.new" => {
                self.put("TextEntry", "title", s("New collection"));
                self.put(
                    "TextEntry",
                    "hint",
                    s("Choose a name. Then choose its games."),
                );
                self.type_in(
                    "osk",
                    Entry {
                        owner: NEW.into(),
                        value: vec![],
                        cursor: 0,
                        shift: true,
                        page: "alpha",
                    },
                );
            }
            _ => self.refuse("Favourites cannot be renamed or deleted."),
        }
    }
    /// The games list of a collection: every game of the library, a check at those in it.
    fn coll_games(self: &Rc<Live>, c: &str, open: bool) {
        let fav = c == FAVOURITES;
        let mut l: Vec<(String, String, String, bool)> = self
            .rows
            .borrow()
            .iter()
            .filter(|r| !r.hidden)
            .map(|r| {
                let on = if fav {
                    r.favourite
                } else {
                    r.categories.iter().any(|x| x == c)
                };
                (
                    r.sort_name.to_lowercase(),
                    r.key.clone(),
                    r.name.clone(),
                    on,
                )
            })
            .collect();
        l.sort();
        let m: Vec<Value> = l
            .into_iter()
            .map(|(_, key, name, on)| {
                self.made(
                    "choice",
                    &[
                        ("id", s(&format!("game:{key}"))),
                        ("label", s(&name)),
                        ("enabled", b(true)),
                        ("checked", b(on)),
                        ("detail", s(" ")),
                    ],
                )
            })
            .collect();
        let m: Vec<Value> = m.iter().map(|c| self.choice_shown(c)).collect();
        self.put("Picker", "items", rows(m));
        if open {
            self.put("Picker", "owner", s(&format!("{GAMES}{c}")));
            self.put(
                "Picker",
                "title",
                s(&format!("Games in {}", Self::coll_label(c))),
            );
            self.put("Picker", "multi", b(true));
            self.put("Picker", "selected", n(0.0));
            self.put("Picker", "open", b(true));
            self.open_layer("add-to-category", "");
        }
    }
    /// A on a row of a Picker: the games of a collection, or the collections of a game
    pub(super) fn toggled(self: &Rc<Live>, row: &str) {
        let owner = text(&self.get("Picker", "owner"));
        if let Some(c) = owner.strip_prefix(GAMES) {
            self.coll_toggle(c.to_string(), row);
        } else {
            self.toggle_category(row);
        }
    }
    fn coll_toggle(self: &Rc<Live>, c: String, row: &str) {
        let Some(key) = row.strip_prefix("game:") else {
            return;
        };
        let Some((id, name, on)) = self.rows.borrow().iter().find(|r| r.key == key).map(|r| {
            let on = if c == FAVOURITES {
                r.favourite
            } else {
                r.categories.contains(&c)
            };
            (r.id, r.name.clone(), on)
        }) else {
            return;
        };
        self.accept();
        let label = Self::coll_label(&c);
        let said = if on {
            format!("Removed {name} from {label}")
        } else {
            format!("Added {name} to {label}")
        };
        let fav = c == FAVOURITES;
        let c2 = c.clone();
        let done = move |h: &Rc<Live>, fine: lco_core::Result<bool>| match fine {
            Ok(fine) => {
                h.reread();
                h.coll_show();
                h.coll_games(&c, false);
                h.toast(if fine { &said } else { organize::CHANGED });
            }
            Err(e) => {
                h.not_written(&e);
                h.coll_show();
                h.coll_games(&c, false);
            }
        };
        if fav {
            self.write(
                move |w| w.set_flag(id, Flag::Favorite, !on).map(|_| true),
                done,
            );
        } else if on {
            self.write(
                move |w| {
                    organize::remove(w, id, &c2).map(|d| d.unlinked > 0 && d.check_failed.is_none())
                },
                done,
            );
        } else {
            self.write(
                move |w| organize::add(w, id, &c2).map(|d| d.check_failed.is_none()),
                done,
            );
        }
    }
    /// a name was typed: a new collection, or a new name of one
    pub(super) fn coll_named(self: &Rc<Live>, e: Entry, typed: &str) {
        let old = e.owner.strip_prefix(NAME).map(String::from);
        let taken: Vec<String> = self
            .coll_names()
            .into_iter()
            .filter(|x| Some(x) != old.as_ref())
            .collect();
        let c = match organize::new_name(typed, &taken) {
            Err(why) => {
                *self.entry.borrow_mut() = Some(e);
                self.sound("error");
                self.put("TextEntry", "error", s(&why));
                return;
            }
            Ok(c) => c,
        };
        self.sound("accept-layer");
        self.close_layer();
        let Some(old) = old else {
            // it is made when its first game goes in
            *self.coll.borrow_mut() = Some(c.clone());
            self.coll_show();
            self.coll_games(&c, true);
            return;
        };
        if old == c {
            return;
        }
        let o2 = old.clone();
        let c2 = c.clone();
        let has_games = self.groups("categories").iter().any(|g| g.0 == old);
        if !has_games {
            // only here, not in Lutris yet
            *self.coll.borrow_mut() = Some(c.clone());
            self.coll_show();
            return;
        }
        self.write(
            move |w| organize::rename(w, &o2, &c2),
            move |h, r| match r {
                Ok(Renamed::Done {
                    name, check_failed, ..
                }) => {
                    *h.coll.borrow_mut() = Some(name.clone());
                    h.coll_follow(&old, &name);
                    h.reread();
                    h.coll_show();
                    let said = format!("Renamed {old} to {name}");
                    h.toast(if check_failed.is_none() {
                        &said
                    } else {
                        organize::CHANGED
                    });
                }
                Ok(Renamed::Merge { target }) => {
                    h.refuse(&format!(
                        "There is a collection named {} already.",
                        target.name
                    ));
                }
                Err(e) => {
                    h.not_written(&e);
                    h.coll_show();
                }
            },
        );
    }
    /// The list that is open behind the page (`Library`) was this collection: it is the one with the new name now.
    pub(super) fn coll_follow(&self, old: &str, name: &str) {
        let mut v = self.view.borrow_mut();
        if matches!(&*v, View::Category(c) if c == old) {
            *v = View::Category(name.into());
        }
    }
    pub(super) fn coll_delete(self: &Rc<Live>) {
        let Some(c) = self.coll.borrow().clone() else {
            return;
        };
        if c == FAVOURITES {
            return;
        }
        if !self.groups("categories").iter().any(|g| g.0 == c) {
            // only here, not in Lutris yet
            *self.coll.borrow_mut() = None;
            self.coll_show();
            return;
        }
        let c2 = c.clone();
        self.write(
            move |w| organize::delete(w, &c2),
            move |h, r| match r {
                Ok(d) => {
                    *h.coll.borrow_mut() = None;
                    h.reread();
                    h.coll_show();
                    let said = format!("Deleted {c}");
                    h.toast(if d.check_failed.is_none() {
                        &said
                    } else {
                        organize::CHANGED
                    });
                }
                Err(e) => {
                    h.not_written(&e);
                    h.coll_show();
                }
            },
        );
    }
}
