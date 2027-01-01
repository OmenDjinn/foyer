// SPDX-License-Identifier: GPL-3.0-only
//! What a page stood on when another page opened on top of it, so that B brings it back as it was left. A place on the
//! stack says only which page it is; the form the settings show and the profile the layout editor is bound to are
//! kept once for the whole console, and a second page of the same kind on top replaces them. Both are kept here by the
//! depth of the place in the stack (1 = Home), as many as there are places.

use super::*;

#[derive(Default)]
pub(super) struct Under {
    /// (depth, the form the settings stood on)
    forms: RefCell<Vec<(usize, usize)>>,
    /// (depth, what the page of the controller layouts was opened for)
    bound: RefCell<Vec<(usize, layout::Bound)>>,
    /// (depth, the page that holds others and its row that was pressed)
    rows: RefCell<Vec<(usize, (&'static str, String))>>,
}

/// Keeps `v` for the place at `at`; what was kept for it and for places above it is forgotten.
fn keep<T>(list: &mut Vec<(usize, T)>, at: usize, v: Option<T>) {
    list.retain(|(d, _)| *d < at);
    list.extend(v.map(|v| (at, v)));
}

/// What the stack of `len` places can still come back to: nothing at Home, else its own places.
fn prune<T>(list: &mut Vec<(usize, T)>, len: usize) {
    list.retain(|(d, _)| len > 1 && *d <= len);
}

impl Live {
    /// A page is about to open on top of this one: the settings keep the form they stand on.
    pub(super) fn under_note(&self) {
        let form = (self.top().route == "settings").then(|| self.form.get());
        keep(
            &mut self.under.forms.borrow_mut(),
            self.stack.borrow().len(),
            form,
        );
    }
    /// A page of the controller layouts opened: what it is for goes with its place.
    pub(super) fn under_bind(&self) {
        let here = self.layout_game_page() || self.layout_profiles_here();
        let bound = here.then(|| self.layout_bound());
        keep(
            &mut self.under.bound.borrow_mut(),
            self.stack.borrow().len(),
            bound,
        );
    }
    /// The stack changed: what stood on places that are gone is forgotten.
    pub(super) fn under_prune(&self) {
        let len = self.stack.borrow().len();
        prune(&mut self.under.forms.borrow_mut(), len);
        prune(&mut self.under.bound.borrow_mut(), len);
        prune(&mut self.under.rows.borrow_mut(), len);
        if len <= 1 {
            self.pads.mem.borrow_mut().clear();
        }
    }
    /// A on a row of `group`, a page that holds others and was opened by itself: the page of that row opens on top.
    pub(super) fn under_row_left(&self, group: &'static str, row: &str) {
        let at = self.stack.borrow().len();
        keep(
            &mut self.under.rows.borrow_mut(),
            at,
            Some((group, row.to_owned())),
        );
    }
    /// B comes back to no row here any more.
    pub(super) fn under_row_gone(&self) {
        let at = self.stack.borrow().len();
        keep(&mut self.under.rows.borrow_mut(), at, None);
    }
    /// The row of `group` that B comes back to.
    pub(super) fn under_row(&self, group: &str) -> Option<String> {
        let at = self.stack.borrow().len();
        let l = self.under.rows.borrow();
        l.iter()
            .find(|(d, (g, _))| *d == at && *g == group)
            .map(|(_, (_, r))| r.clone())
    }
    /// B came back to the settings: the form they were left on, else the one their place names.
    pub(super) fn under_form(&self) -> Option<usize> {
        let at = self.stack.borrow().len();
        let mut l = self.under.forms.borrow_mut();
        match l.iter().position(|(d, _)| *d == at) {
            Some(i) => Some(l.remove(i).1),
            None => form_at(&self.top().params),
        }
    }
    /// B came back to a page of the controller layouts: bound again to what it was opened for. The settings that were not
    /// opened for a game show those of all games.
    pub(super) fn under_rebind(&self) {
        let at = self.stack.borrow().len();
        let l = self.under.bound.borrow();
        if let Some((_, b)) = l.iter().find(|(d, _)| *d == at) {
            self.layout_rebind(b);
        } else if self.top().route == "settings" {
            self.layout_profiles_global();
        }
    }
    /// Is a page of the controller settings among those kept (its row is still to be put back)?
    pub(super) fn under_pads(&self) -> bool {
        let l = self.under.forms.borrow();
        l.iter().any(|(_, i)| pads::is_page(FORMS[*i].0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_keeps_its_own_and_what_lay_above_it_is_forgotten() {
        let mut l = vec![];
        keep(&mut l, 2, Some("a"));
        keep(&mut l, 4, Some("b"));
        assert_eq!(l, [(2, "a"), (4, "b")]);
        // place 3 opened something else: what was kept for place 4 belongs to a page that is gone
        keep(&mut l, 3, Some("c"));
        assert_eq!(l, [(2, "a"), (3, "c")]);
        keep(&mut l, 3, None);
        assert_eq!(l, [(2, "a")]);
    }

    #[test]
    fn home_keeps_nothing() {
        let all = vec![(1, "h"), (2, "a"), (3, "b"), (4, "c")];
        let mut l = all.clone();
        prune(&mut l, 3);
        assert_eq!(l, all[..3]);
        prune(&mut l, 1);
        assert!(l.is_empty());
    }
}
