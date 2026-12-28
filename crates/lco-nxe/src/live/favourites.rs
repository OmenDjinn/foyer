//! Favourites, categories and hidden games: who is in which list, what the user changes, and the rows that show it.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

impl Live {
    // ---- favourites, categories, hidden games
    pub(super) fn categories_of(&self, key: &str) -> Vec<String> {
        self.rows
            .borrow()
            .iter()
            .find(|r| r.key == key)
            .map(|r| r.categories.clone())
            .unwrap_or_default()
    }
    /// the category whose games are on the screen
    pub(super) fn category_here(&self) -> Option<String> {
        if self.top().route == "collection" {
            return match &*self.view.borrow() {
                View::Category(c) => Some(c.clone()),
                _ => None,
            };
        }
        if self.second() && text(&self.get("Channels", "group")) == "categories" {
            let id = self.sub_id()?;
            // its games leave it through "Remove from favourites"
            return id
                .strip_prefix("category:")
                .filter(|c| *c != FAVOURITES)
                .map(String::from);
        }
        None
    }
    /// the chosen channel of a group's page
    fn sub_id(&self) -> Option<String> {
        let c = num(&self.get("Channels", "sub-current")).max(0.0) as usize;
        match self.get("Channels", "sub") {
            Value::Model(m) => m.row_data(c).map(|ch| text(&field(&ch, "id"))),
            _ => None,
        }
    }
    /// `job` on a thread of its own, then `done` here. One at a time.
    pub(super) fn write<T: Send + 'static>(
        self: &Rc<Live>,
        job: impl FnOnce(&Writer) -> lco_core::Result<T> + Send + 'static,
        done: impl FnOnce(&Rc<Live>, lco_core::Result<T>) + Send + 'static,
    ) {
        let Some(w) = self.writer.clone() else {
            self.refuse("Lutris' data cannot be changed in this run.");
            return;
        };
        if self.writing.replace(true) {
            self.refuse("The last change is still being saved.");
            return;
        }
        /// also when the job panics
        struct Free;
        impl Drop for Free {
            fn drop(&mut self) {
                post(|h| h.writing.set(false));
            }
        }
        std::thread::spawn(move || {
            let free = Free;
            let r = job(&w);
            drop(free);
            post(move |h| done(h, r));
        });
    }
    /// what went wrong with a write, and what Lutris has now
    pub(super) fn not_written(self: &Rc<Live>, e: &lco_core::Error) {
        tracing::warn!("not written: {e}");
        self.reread();
        self.refuse(&organize::error_text(e));
    }
    /// The library as it is now. A game that left the list in front hands the choice to its neighbour.
    pub(super) fn reread(self: &Rc<Live>) {
        // the list chooses its first game when the chosen one is gone, so what was chosen is kept here
        let key = self.selected.borrow().clone();
        let was = self.index_of(&key);
        self.read_library();
        self.channels();
        if let Some(i) = was
            && self.index_of(&key).is_none()
        {
            let l = match self.get("Library", "games") {
                Value::Model(m) => m.row_count(),
                _ => 0,
            };
            if l == 0 {
                self.put("Library", "selected-index", n(0.0));
            } else {
                self.choose_at(i.min(l - 1));
            }
        }
        if self.on_game() {
            // its page stays on it; the place behind is made anew on the way back
            self.choose(&key);
            self.behind_old.set(true);
        } else {
            self.settle();
        }
        self.hero_look();
        self.gates();
    }
    /// a game's page, or its details
    pub(super) fn on_game(&self) -> bool {
        matches!(self.top().route.as_str(), "game" | "details" | "pictures")
    }
    /// The place in front after the library was read: its rows, and a choice that is among them.
    pub(super) fn settle(self: &Rc<Live>) {
        if self.second() {
            self.group_again();
        }
        match self.top().route.as_str() {
            "library" | "collection" | "hidden" => {
                let key = self.selected.borrow().clone();
                if self.index_of(&key).is_none() {
                    let l = match self.get("Library", "games") {
                        Value::Model(m) => m.row_count(),
                        _ => 0,
                    };
                    if l == 0 {
                        self.selected.borrow_mut().clear();
                        self.put("Library", "selected-index", n(0.0));
                    } else {
                        let i = num(&self.get("Library", "selected-index")).max(0.0) as usize;
                        self.choose_at(i.min(l - 1));
                    }
                }
            }
            "search" => {
                self.find(&text(&self.get("Search", "query")));
            }
            "home" => {
                let (l, cur) = self.lists();
                let c = num(&self.get("Channels", cur)).max(0.0) as usize;
                if let Value::Model(m) = self.get("Channels", l)
                    && let Some(ch) = m.row_data(c)
                {
                    self.front(num(&field(&ch, "at")) as i64);
                }
            }
            _ => {}
        }
    }
    /// the channels of the open group, the chosen one kept; none is left: back
    pub(super) fn group_again(self: &Rc<Live>) {
        let of = text(&self.get("Channels", "group"));
        let g = self.groups(&of);
        if g.is_empty() {
            // the page may be under another one or under a list
            self.put("Channels", "sub", rows(vec![]));
            self.put_sub_empty(&of, true);
            self.group_detail();
            self.back();
            return;
        }
        let was = self.sub_id().unwrap_or_default();
        let c = num(&self.get("Channels", "sub-current")).max(0.0) as usize;
        let mut ats: BTreeMap<String, f64> = BTreeMap::new();
        if let Value::Model(m) = self.get("Channels", "sub") {
            for ch in m.iter() {
                ats.insert(text(&field(&ch, "id")), num(&field(&ch, "at")));
            }
        }
        let new: Vec<Value> = self
            .subs(&of, &g)
            .iter()
            .map(|ch| {
                let at = ats.get(&text(&field(ch, "id"))).copied().unwrap_or(0.0);
                let last = (num(&field(ch, "count")) - 1.0).max(0.0);
                with(ch, &[("at", n(at.min(last)))])
            })
            .collect();
        let now = new
            .iter()
            .position(|ch| text(&field(ch, "id")) == was)
            .unwrap_or(c.min(new.len() - 1));
        self.put("Channels", "sub", rows(new));
        self.put("Channels", "sub-current", n(now as f64));
        self.group_detail();
    }
    /// A game that becomes a favourite has a sound of its own where the theme has one (NXE's is the one of A).
    pub(super) fn flag_sound(&self, flag: Flag, on: bool) {
        let own = self.theme_id.is_some() && self.has_sound("favourite");
        if own && on && matches!(flag, Flag::Favorite) {
            self.sound("favourite");
        } else {
            self.accept();
        }
    }
    pub(super) fn set_flag(self: &Rc<Live>, key: &str, flag: Flag) {
        let Some((id, name, on)) = self.rows.borrow().iter().find(|r| r.key == key).map(|r| {
            let on = match flag {
                Flag::Favorite => !r.favourite,
                Flag::Hidden => !r.hidden,
            };
            (r.id, r.name.clone(), on)
        }) else {
            return;
        };
        self.flag_sound(flag, on);
        self.close_layers();
        self.write(
            move |w| w.set_flag(id, flag, on),
            move |h, r| match r {
                Ok(()) => {
                    h.reread();
                    h.toast(&match (flag, on) {
                        (Flag::Favorite, true) => "Added to favourites".into(),
                        (Flag::Favorite, false) => "Removed from favourites".into(),
                        (Flag::Hidden, true) => h.hidden_words(&name),
                        (Flag::Hidden, false) => format!("{name} is back in your library"),
                    });
                }
                Err(e) => h.not_written(&e),
            },
        );
    }
    /// What is said when a game was hidden, with the way back to it: a look of its own may have the hidden games on any row.
    pub(super) fn hidden_words(&self, name: &str) -> String {
        let row = self.row_with("hidden");
        if self.theme_id.is_none() || row.is_empty() {
            format!("{name} hidden. It is in Hidden games now.")
        } else {
            format!("{name} hidden. Find it under {row}, Hidden games.")
        }
    }
    pub(super) fn leave_category(self: &Rc<Live>, key: &str) {
        let (Some(c), Ok(id)) = (self.category_here(), key.parse::<i64>()) else {
            return;
        };
        self.accept();
        self.close_layers();
        let name = self.name_of(key);
        let c2 = c.clone();
        self.write(
            move |w| organize::remove(w, id, &c2),
            move |h, r| match r {
                Ok(d) => {
                    h.reread();
                    h.toast(&if d.unlinked > 0 && d.check_failed.is_none() {
                        format!("Removed {name} from {c}")
                    } else {
                        organize::CHANGED.into()
                    });
                }
                Err(e) => h.not_written(&e),
            },
        );
    }
    pub(super) fn name_of(&self, key: &str) -> String {
        self.values
            .borrow()
            .get(key)
            .map(|g| text(&field(g, "name")))
            .unwrap_or_default()
    }
    /// the list of categories, once Lutris has said which there are
    pub(super) fn open_categories(self: &Rc<Live>, key: &str) {
        let Ok(id) = key.parse::<i64>() else { return };
        self.accept();
        let (key, name) = (key.to_string(), self.name_of(key));
        self.write(Writer::pga_categories, move |h, r| match r {
            Ok(l) => {
                // something else was opened meanwhile
                let top = h.layers.borrow().last().map(|l| l.0.clone());
                if top.as_deref().is_some_and(|l| l != "context-menu") {
                    return;
                }
                // the game's menu stays under it: B leads back to its row
                let mut names = vec![];
                organize::join(&mut names, l.into_iter().map(|c| c.1));
                h.put("Picker", "owner", s(&format!("categories:{key}")));
                h.put("Picker", "title", s(&format!("Add {name} to")));
                h.put("Picker", "multi", b(true));
                h.put("Picker", "selected", n(0.0));
                *h.chosen.borrow_mut() = Some(Chosen {
                    id,
                    key: key.clone(),
                    name,
                    names,
                });
                h.show_categories();
                h.put("Picker", "open", b(true));
                h.open_layer("add-to-category", &key);
            }
            Err(e) => h.not_written(&e),
        });
    }
    fn show_categories(&self) {
        let mut o = self.chosen.borrow_mut();
        let Some(o) = o.as_mut() else { return };
        let l = self.rows.borrow();
        let counts: BTreeMap<String, usize> = self
            .categories(&l.iter().filter(|r| !r.hidden).collect::<Vec<_>>())
            .into_iter()
            .collect();
        let mine = self.categories_of(&o.key);
        organize::join(&mut o.names, mine.iter().cloned());
        let choice = |id: &str, label: &str, icon: &str| {
            self.made(
                "choice",
                &[
                    ("id", s(id)),
                    ("label", s(label)),
                    ("icon", s(icon)),
                    ("enabled", b(true)),
                ],
            )
        };
        let mut m = vec![choice("new", "New collection...", "new")];
        m.extend(o.names.iter().map(|c| {
            with(
                &choice(&format!("cat:{c}"), c, ""),
                &[
                    ("checked", b(mine.contains(c))),
                    ("has-count", b(true)),
                    ("count", n(*counts.get(c).unwrap_or(&0) as f64)),
                ],
            )
        }));
        let m = m.iter().map(|c| self.choice_shown(c)).collect();
        self.put("Picker", "items", rows(m));
    }
    /// A on a row of the list
    pub(super) fn toggle_category(self: &Rc<Live>, row: &str) {
        let Some((id, key, name)) = self
            .chosen
            .borrow()
            .as_ref()
            .map(|o| (o.id, o.key.clone(), o.name.clone()))
        else {
            return;
        };
        if row == "new" {
            self.put("TextEntry", "title", s("New collection"));
            self.put(
                "TextEntry",
                "hint",
                s(&format!("Choose a name. {name} will be in it.")),
            );
            self.type_in(
                "osk",
                Entry {
                    owner: format!("category:{key}"),
                    value: vec![],
                    cursor: 0,
                    shift: true,
                    page: "alpha",
                },
            );
            return;
        }
        let Some(c) = row.strip_prefix("cat:").map(String::from) else {
            return;
        };
        self.accept();
        if self.categories_of(&key).contains(&c) {
            let c2 = c.clone();
            self.write(
                move |w| organize::remove(w, id, &c2),
                move |h, r| match r {
                    Ok(d) => {
                        let fine = d.unlinked > 0 && d.check_failed.is_none();
                        h.listed(fine, &format!("Removed {name} from {c}"))
                    }
                    Err(e) => h.not_listed(&e),
                },
            );
        } else {
            let c2 = c.clone();
            self.write(
                move |w| organize::add(w, id, &c2),
                move |h, r| match r {
                    Ok(d) => h.listed(d.check_failed.is_none(), &format!("Added {name} to {c}")),
                    Err(e) => h.not_listed(&e),
                },
            );
        }
    }
    fn listed(self: &Rc<Live>, fine: bool, t: &str) {
        self.reread();
        self.show_categories();
        self.toast(if fine { t } else { organize::CHANGED });
    }
    fn not_listed(self: &Rc<Live>, e: &lco_core::Error) {
        self.not_written(e);
        self.show_categories();
    }
    /// the name of a new category was typed
    pub(super) fn new_category(self: &Rc<Live>, e: Entry, typed: &str) {
        let Some((id, name, names)) = self
            .chosen
            .borrow()
            .as_ref()
            .map(|o| (o.id, o.name.clone(), o.names.clone()))
        else {
            self.close_layer();
            return;
        };
        match organize::new_name(typed, &names) {
            Err(why) => {
                *self.entry.borrow_mut() = Some(e);
                self.sound("error");
                self.put("TextEntry", "error", s(&why));
            }
            Ok(c) => {
                self.sound("accept-layer");
                self.close_layer();
                let c2 = c.clone();
                self.write(
                    move |w| organize::add(w, id, &c2),
                    move |h, r| match r {
                        Ok(d) => h.listed(
                            d.check_failed.is_none(),
                            &format!("Added {name} to new collection {c}"),
                        ),
                        Err(e) => h.not_listed(&e),
                    },
                );
            }
        }
    }
}
