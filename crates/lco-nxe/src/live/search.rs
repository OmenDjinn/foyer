//! Search and typing: the field a game's name or a text is written in, its keys, and the games it finds.
//! SPDX-License-Identifier: GPL-3.0-only
use super::org::LiveOrg;
use super::*;

/// The guide is the layer in front: Search opened now stays over it, and B shows it again.
pub(super) fn guide_is_top(layers: &[(String, String)]) -> bool {
    layers.last().is_some_and(|l| l.0 == "main-menu")
}
/// The guide lies under the keyboard of a Search that was opened from it.
pub(super) fn guide_is_under(layers: &[(String, String)]) -> bool {
    layers.len() >= 2 && layers[layers.len() - 2].0 == "main-menu"
}

/// Done on an empty field is B: the in-game guide comes back when the flag says Search came from it.
pub(super) fn done_returns_to_overlay(flag: bool, value_is_empty: bool) -> bool {
    flag && value_is_empty
}

/// The word on the key that accepts, "" for the theme's own.
fn done_word(owner: &str) -> String {
    match owner.starts_with(friends::CHAT) {
        true => lco_core::ui_words::tr("Send"),
        false => String::new(),
    }
}

impl Live {
    /// Search is left for something else (a game, the page of all matches): the guide it was
    /// opened from goes too, so that it is not left over the place that was asked for. With nothing
    /// asked for (B, Done on an empty field) only the keyboard goes, and the guide is there again.
    fn leave_search(&self, goes_on: bool) {
        if goes_on && guide_is_under(&self.layers.borrow()) {
            self.close_layers();
        } else {
            self.search_back.set(false);
            self.close_layer();
        }
    }
    // ---- search and typing
    /// The keyboard over the page that is there: the best matches come under the field while
    /// one types, one of them goes to its game, Done shows them all on the search page; the page
    /// behind stays until then.
    pub(super) fn search(self: &Rc<Live>, first: &str) {
        if self.top().route != "search" {
            self.find("");
            self.put("Search", "query", s(""));
            self.search_words();
        }
        let q = text(&self.get("Search", "query"));
        let v: Vec<char> = if first.is_empty() {
            q.chars().collect()
        } else {
            first.chars().collect()
        };
        self.put("TextEntry", "title", s("Search"));
        self.put(
            "TextEntry",
            "hint",
            s(if self.top().route == "search" {
                "Type a part of a game's name."
            } else if self.theme_id.is_some() {
                // (which button is Done is for the theme's own keyboard to say)
                "Type a part of a game's name. Up picks one of the games under the field, Done shows all that match."
            } else {
                "Type a part of a game's name. Up picks one of the games under the field, Start shows all that match."
            }),
        );
        self.type_in(
            "osk",
            Entry {
                owner: "search".into(),
                cursor: v.len(),
                value: v,
                shift: false,
                page: "alpha",
            },
        );
    }
    pub(super) fn type_in(self: &Rc<Live>, layer: &str, e: Entry) {
        self.put("TextEntry", "owner", s(&e.owner));
        self.put("TextEntry", "layout", s("text"));
        self.put("TextEntry", "max-length", n(most(&e.owner) as f64));
        let done = done_word(&e.owner);
        self.put("TextEntry", "done-label", s(&done));
        // (the keys are made anew: one of them has that word)
        self.osk.set(None);
        *self.entry.borrow_mut() = Some(e);
        self.show_entry();
        self.open_layer(layer, "");
    }
    pub(super) fn show_entry(&self) {
        let (owner, v, before, cur, shift, page) = {
            let e = self.entry.borrow();
            let Some(e) = e.as_ref() else { return };
            // the secret is not for everyone in the room
            let shown: Vec<char> = if e.owner == "form:igdb-secret"
                || e.owner == "form:nexus-key"
                || self.launch_hides(&e.owner)
                || self.ext_hides(&e.owner)
            {
                vec!['\u{2022}'; e.value.len()]
            } else {
                e.value.clone()
            };
            (
                e.owner.clone(),
                shown.iter().collect::<String>(),
                shown[..e.cursor].iter().collect::<String>(),
                e.cursor,
                e.shift,
                e.page,
            )
        };
        self.put("TextEntry", "error", s(""));
        self.put("TextEntry", "cursor", n(cur as f64));
        self.put("TextEntry", "before-cursor", s(&before));
        self.put("TextEntry", "value", s(&v));
        self.put("TextEntry", "shift", b(shift));
        let want = (page, shift);
        if self.osk.replace(Some(want)) != Some(want) {
            // the app's own rows (lco-ui, api/textentry.rs), shared with the in-game overlay
            let key = |k: &lco_core::osk::Key| {
                self.made(
                    "key",
                    &[
                        ("label", s(&k.label)),
                        ("action", s(&k.action)),
                        ("wide", n(f64::from(k.wide))),
                        ("kind", s(k.kind)),
                        ("enabled", b(k.enabled)),
                        ("active", b(k.active)),
                    ],
                )
            };
            let mut all = lco_core::osk::rows(page, shift, false);
            // 1.60: what is done with a message is said
            let done = done_word(&text(&self.get("TextEntry", "owner")));
            if !done.is_empty() {
                let keys = all.iter_mut().flatten();
                keys.filter(|k| k.action == "done")
                    .for_each(|k| k.label.clone_from(&done));
            }
            let l: Vec<Value> = all
                .iter()
                .map(|r| self.made("keys", &[("keys", rows(r.iter().map(key).collect()))]))
                .collect();
            self.put("TextEntry", "keys", rows(l));
            // 1.21: the typing keys alone and the six at the sides (this host's entry is a one-line text, no caps lock)
            let grid: Vec<Value> = lco_core::osk::pad_grid(page, "text", shift, &all)
                .iter()
                .map(|r| self.made("keys", &[("keys", rows(r.iter().map(key).collect()))]))
                .collect();
            self.put("TextEntry", "pad-grid", rows(grid));
            let grid: Vec<Value> = lco_core::osk::type_grid(page, "text", shift, &all)
                .iter()
                .map(|r| self.made("keys", &[("keys", rows(r.iter().map(key).collect()))]))
                .collect();
            self.put("TextEntry", "type-grid", rows(grid));
            let side = lco_core::osk::side_keys("text", page, false, shift, false, &done);
            self.put(
                "TextEntry",
                "side-keys",
                rows(side.iter().map(key).collect()),
            );
            self.put("TextEntry", "page", s(page));
        }
        let mut picks = vec![];
        if owner == "search" {
            self.put("Search", "query", s(&v));
            self.search_words();
            let found = self.find(&v);
            // on the search page the list is there already
            if self.top().route != "search" {
                picks = found.into_iter().take(SEARCH_PICKS).collect();
            }
        }
        self.put("TextEntry", "suggestions", self.choices(&picks));
    }
    /// A game under the search field: straight to it.
    pub(super) fn pick_suggestion(self: &Rc<Live>, id: &str) {
        let search = self
            .entry
            .borrow()
            .as_ref()
            .is_some_and(|e| e.owner == "search");
        if !search || id.is_empty() {
            return;
        }
        self.entry.borrow_mut().take();
        self.sound("accept-layer");
        self.leave_search(true);
        self.go("game", id, "");
    }
    pub(crate) fn typed(&self, t: &str) {
        if let Some(e) = self.entry.borrow_mut().as_mut() {
            let most = most(&e.owner);
            e.type_text(t, most);
        }
        self.show_entry();
        self.org_entry_edited();
        self.friends_typing();
    }
    /// Puts the text of the clipboard into the entry that is open. False when none is.
    pub fn paste(self: &Rc<Live>, window: &slint::Window) -> bool {
        let open = self
            .layers
            .borrow()
            .last()
            .is_some_and(|l| l.0 == "osk" || l.0 == "text-entry");
        if !open || self.entry.borrow().is_none() {
            return false;
        }
        let t = i_slint_core::window::WindowInner::from_pub(window)
            .context()
            .platform()
            .clipboard_text(i_slint_core::platform::Clipboard::DefaultClipboard);
        match t.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => self.typed(t),
            _ => self.toast("There is no text to paste."),
        }
        true
    }
    pub(super) fn press(self: &Rc<Live>, k: &str) {
        if k == "done" {
            self.commit();
            return;
        }
        self.sound("key");
        if let Some(e) = self.entry.borrow_mut().as_mut() {
            let most = most(&e.owner);
            e.press(k, most);
        }
        self.show_entry();
        self.org_entry_edited();
        self.friends_typing();
    }
    pub(super) fn commit(self: &Rc<Live>) {
        let Some(e) = self.entry.borrow_mut().take() else {
            return;
        };
        let v: String = e.value.iter().collect();
        if e.owner == "search" {
            self.sound("accept-layer");
            // Done on an empty field is B: back to the in-game guide when that is where Search came from
            let empty = v.trim().is_empty();
            let to_overlay = done_returns_to_overlay(self.search_back.replace(false), empty);
            self.leave_search(!empty);
            if to_overlay {
                self.search_to_overlay();
            }
            if self.top().route != "search" && !v.trim().is_empty() {
                self.under_note();
                self.change(
                    |st| {
                        st.push(Place {
                            route: "search".into(),
                            ..Default::default()
                        })
                    },
                    "push",
                );
            }
            return;
        }
        if org::is_org_owner(&e.owner) {
            self.org_commit(e, &v);
            return;
        }
        if let Some(who) = e.owner.strip_prefix(friends::CHAT) {
            self.friends_typed(who, &v);
            return;
        }
        if e.owner.starts_with("category:") {
            self.new_category(e, &v);
            return;
        }
        if e.owner.starts_with("coll-") {
            self.coll_named(e, &v);
            return;
        }
        if e.owner.starts_with(modes::MENU) {
            self.modes_named(e, &v);
            return;
        }
        if e.owner == "form:lay-name" || e.owner == "form:lay-label" {
            self.layout_named(&v);
            return;
        }
        if e.owner == "form:profile-name" {
            self.layout_profile_named(&v);
            return;
        }
        if e.owner == "form:pad-name" {
            self.pad_named(&v);
            return;
        }
        if self.on_ext()
            && let Some(id) = e.owner.strip_prefix("form:")
        {
            if let Err(why) = self.ext_typed(id, &v) {
                *self.entry.borrow_mut() = Some(e);
                self.sound("error");
                self.put("TextEntry", "error", s(&why));
                return;
            }
            self.sound("accept-layer");
            self.close_layer();
            return;
        }
        if self.on_launch()
            && let Some(id) = e.owner.strip_prefix("form:")
        {
            if let Err(why) = self.launch_typed(id, &v) {
                *self.entry.borrow_mut() = Some(e);
                self.sound("error");
                self.put("TextEntry", "error", s(&why));
                return;
            }
            self.sound("accept-layer");
            self.close_layer();
            self.launch_show();
            return;
        }
        // 1.54: a note for a backup
        if e.owner == saves_page::NOTE {
            self.sound("accept-layer");
            self.close_layer();
            self.backups_noted(&v);
            return;
        }
        // Nexus Mods (1.31): the search words, or the API key (checked here, kept by its worker)
        if e.owner == "nexus-search" || e.owner == "form:nexus-key" {
            match self.nexus_typed(&e.owner, &v) {
                Err(why) => {
                    *self.entry.borrow_mut() = Some(e);
                    self.sound("error");
                    self.put("TextEntry", "error", s(&why));
                }
                Ok(()) => {
                    self.sound("accept-layer");
                    self.close_layer();
                    if e.owner.starts_with("form:") {
                        self.show_form();
                    }
                }
            }
            return;
        }
        let key = e.owner.strip_prefix("form:");
        let key = key.filter(|k| page::KEYS.iter().any(|x| x.0 == *k));
        if let Some(r) = e
            .owner
            .strip_prefix("form:")
            .and_then(|o| self.saves_typed(o, &v))
        {
            match r {
                Err(why) => {
                    *self.entry.borrow_mut() = Some(e);
                    self.sound("error");
                    self.put("TextEntry", "error", s(&why));
                }
                Ok(next) => {
                    self.sound("accept-layer");
                    self.close_layer();
                    if let Some(x) = next {
                        self.ask_text(&x);
                    }
                    self.show_form();
                }
            }
            return;
        }
        if let Some(k) = key.map(str::to_string) {
            if let Err(why) = self.key_set(&k, &v) {
                *self.entry.borrow_mut() = Some(e);
                self.sound("error");
                self.put("TextEntry", "error", s(&why));
                return;
            }
        }
        self.sound("accept-layer");
        self.close_layer();
        if let Some(k) = e.owner.strip_prefix("form:") {
            if key.is_some() {
                // kept already, and not with the settings
            } else if k == "name" {
                self.keep("name", toml::Value::String(v.trim().into()));
                self.fixed_name(&v);
            } else {
                self.set_param(k, v.trim());
            }
            self.show_form();
        }
    }
    fn fixed_name(&self, v: &str) {
        let v = v.trim();
        if v.is_empty() {
            return;
        }
        self.put("Profile", "name", s(v));
        self.put("System", "user-name", s(v));
        self.put("Profile", "initial", s(&initial_of(v)));
        self.channels();
    }
    pub(super) fn cancel_entry(self: &Rc<Live>) {
        let e = self.entry.borrow_mut().take();
        self.sound("close");
        // B on a facet's search: the values are whole again (as the Hub's cancel does)
        let facet = e
            .as_ref()
            .and_then(|e| e.owner.strip_prefix(lco_org::OWNER_FACET_SEARCH))
            .map(str::to_string);
        let search = e.as_ref().is_some_and(|e| e.owner == "search");
        // B on Search that the in-game guide asked for: back to the game with that guide
        let to_overlay = search && self.search_back.replace(false);
        // B on Search that the console's guide was over: the guide is there again, the page behind stays
        let guide_back = search && guide_is_under(&self.layers.borrow());
        let owner_of = e.as_ref().map(|e| e.owner.clone());
        self.close_layer();
        if let Some(o) = owner_of {
            self.org_entry_cancelled(&o);
        }
        if let Some(f) = facet {
            LiveOrg::run(self, |o| lco_org::facet_search_text(o, &f, ""));
        }
        if to_overlay {
            self.search_to_overlay();
        } else if !guide_back
            && e.is_some_and(|e| e.owner == "search" && e.value.is_empty())
            && self.top().route == "search"
        {
            self.back();
        }
    }
    /// The game's own guide again: the console steps back (the game gets the focus) and the overlay
    /// that was spawned for it is shown by the same path as the Guide button.
    fn search_to_overlay(self: &Rc<Live>) {
        if self.running.borrow().is_empty() {
            return;
        }
        // the overlay opens once the game is in front: a late activation would put the game over it
        self.raise_game_then(Some(|h| h.overlay_open()));
    }
    /// 1.21: `Search.count-text` and `empty-text`, again whenever the query or the results change
    pub(super) fn search_words(&self) {
        use lco_core::ui_words as w;
        let q = text(&self.get("Search", "query"));
        let found = match self.get("Search", "result-count") {
            Value::Number(x) => x as i64,
            _ => 0,
        };
        self.put("Search", "count-text", s(&w::search_count_text(&q, found)));
        self.put("Search", "empty-text", s(&w::search_empty_text(&q)));
    }
    /// the games that match, best first, as (key, name)
    pub(super) fn find(&self, q: &str) -> Vec<(String, String)> {
        let l = self.rows.borrow();
        let q = q.trim().to_lowercase();
        let mut v: Vec<(usize, &Row)> = if q.is_empty() {
            vec![]
        } else {
            l.iter()
                .filter(|r| !r.hidden)
                .filter_map(|r| {
                    let nm = &r.sort_name;
                    let at = nm.find(&q)?;
                    Some((
                        if at == 0 {
                            0
                        } else if nm[..at].ends_with(' ') {
                            1
                        } else {
                            2
                        },
                        r,
                    ))
                })
                .collect()
        };
        v.sort_by(|a, b| (a.0, &a.1.sort_name).cmp(&(b.0, &b.1.sort_name)));
        let out: Vec<Value> = v
            .iter()
            .filter_map(|r| self.values.borrow().get(&r.1.key).cloned())
            .collect();
        self.put("Search", "result-count", n(out.len() as f64));
        self.put("Search", "results", rows(out));
        self.search_words();
        self.side_look(false);
        v.iter()
            .map(|r| (r.1.key.clone(), r.1.name.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(names: &[&str]) -> Vec<(String, String)> {
        names
            .iter()
            .map(|n| (n.to_string(), String::new()))
            .collect()
    }

    /// The text of one function of this file (up to the next one at the same depth).
    fn body(head: &str) -> String {
        let src = include_str!("search.rs");
        let src = &src[..src.find("#[cfg(test)]").unwrap()];
        let at = src.find(head).unwrap_or_else(|| panic!("no {head}"));
        let rest = &src[at + head.len()..];
        let end = rest
            .find("\n    pub(super) fn ")
            .or_else(|| rest.find("\n    fn "))
            .unwrap_or(rest.len());
        rest[..end].to_string()
    }

    #[test]
    fn search_stays_over_the_guide_only_when_the_guide_is_in_front() {
        assert!(guide_is_top(&l(&["main-menu"])));
        assert!(!guide_is_top(&l(&[])));
        assert!(!guide_is_top(&l(&["main-menu", "context-menu"])));
        assert!(!guide_is_top(&l(&["power"])));
    }

    #[test]
    fn the_guide_under_the_keyboard_is_found_and_nothing_else() {
        assert!(guide_is_under(&l(&["main-menu", "osk"])));
        assert!(!guide_is_under(&l(&["osk"])));
        assert!(!guide_is_under(&l(&["main-menu"])));
        assert!(!guide_is_under(&l(&["power", "osk"])));
        assert!(!guide_is_under(&l(&["main-menu", "context-menu", "osk"])));
    }

    #[test]
    fn done_on_an_empty_field_returns_like_b_only_from_the_overlay() {
        assert!(done_returns_to_overlay(true, true));
        assert!(!done_returns_to_overlay(true, false));
        assert!(!done_returns_to_overlay(false, true));
        assert!(!done_returns_to_overlay(false, false));
    }

    #[test]
    fn b_on_search_gives_the_guide_back_and_leaves_the_page_alone() {
        let b = body("pub(super) fn cancel_entry");
        // the console's guide: only the keyboard layer goes; no page is left behind
        assert!(b.contains("guide_is_under"));
        assert!(b.contains("!guide_back"));
        assert!(!b.contains("close_layers"));
        // the in-game guide: the flag is taken, so that it works once
        assert!(b.contains("self.search_back.replace(false)"));
        assert!(b.contains("search_to_overlay"));
    }

    #[test]
    fn every_other_way_out_of_search_ends_the_return() {
        // leaving for a game or the page of matches closes the guide too and drops the flag
        let c = body("fn leave_search");
        assert!(c.contains("self.close_layers()"));
        assert!(c.contains("self.search_back.set(false)"));
        assert!(body("pub(super) fn pick_suggestion").contains("leave_search(true)"));
        assert!(body("pub(super) fn commit").contains("leave_search(!empty)"));
        assert!(body("pub(super) fn commit").contains("search_to_overlay"));
        // go() clears the layers by itself, so it drops the flag too
        let live = include_str!("../live.rs");
        let at = live.find("let p = Place {").unwrap();
        let clear = live[at..].find("self.layers.borrow_mut().clear()").unwrap();
        assert!(live[at..at + clear].contains("self.search_back.set(false)"));
        // and any closing of all layers (Guide button, a page asked for by the overlay) too
        let live = include_str!("../live.rs");
        let at = live.find("fn close_layers").unwrap();
        assert!(live[at..at + 300].contains("self.search_back.set(false)"));
    }

    #[test]
    fn the_overlay_flag_is_set_only_for_search_over_a_running_game_after_the_layers_closed() {
        let o = include_str!("overlay.rs");
        let at = o.find("Do::Page(id) =>").unwrap();
        let s = &o[at..at + 500];
        let close = s.find("close_layers").unwrap();
        let flag = s.find("search_back.set(true)").unwrap();
        assert!(close < flag);
        assert!(s.contains("id == \"nav.search\""));
        assert!(s.contains("running.borrow().is_empty()"));
    }

    #[test]
    fn the_return_to_the_overlay_uses_the_guide_buttons_path() {
        let b = body("fn search_to_overlay");
        assert!(b.contains("self.raise_game_then(Some(|h| h.overlay_open()))"));
        assert!(b.contains("running.borrow().is_empty()"));
        // only the console's own overlay is woken, never a signal sent from here
        assert!(!b.contains("libc::"));
    }

    #[test]
    fn the_guide_x_key_keeps_the_guide_layer() {
        let live = include_str!("../live.rs");
        let at = live.find("\"nav.search\" =>").unwrap();
        let s = &live[at..at + 400];
        assert!(s.contains("guide_is_top"));
        assert!(s.contains("self.search(\"\")"));
    }
}
