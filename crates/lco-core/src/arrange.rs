//! What the user made of a channel that a theme lets them arrange (`[[channel]] arrange = true`, API 1.49): an order of their own, and
//! what they took out of it. Only names are kept, so a channel whose items come and go, or a theme that brings a new one, still
//! fits. SPDX-License-Identifier: GPL-3.0-only

/// The arrangement of one channel, as settings.toml keeps it: `{ order = ["last", "page:gallery"], out = ["themes"] }`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arranged {
    /// the items as the user has put them; empty: as the theme has them
    pub order: Vec<String>,
    /// what the user took out
    pub out: Vec<String>,
}

/// The most names of one channel that are kept: a theme may have 60 items in one.
const MOST: usize = 120;

/// The name of an item: its id, but the game played last is always the same item, whatever game that is.
pub fn name_of(id: &str) -> &str {
    if id.starts_with("last:") { "last" } else { id }
}

impl Arranged {
    /// What is kept; anything that is no arrangement counts as none.
    pub fn of(v: Option<&toml::Value>) -> Arranged {
        let words = |k: &str| {
            let mut l: Vec<String> = vec![];
            for w in v
                .and_then(|v| v.get(k))
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|w| w.as_str())
            {
                if l.len() < MOST && !l.iter().any(|x| x == w) {
                    l.push(w.to_string());
                }
            }
            l
        };
        Arranged {
            order: words("order"),
            out: words("out"),
        }
    }

    /// How it is kept; `None`: there is nothing to keep, the channel is as the theme has it.
    pub fn to_toml(&self) -> Option<toml::Value> {
        if *self == Arranged::default() {
            return None;
        }
        let words = |l: &[String]| {
            toml::Value::Array(l.iter().map(|w| toml::Value::String(w.clone())).collect())
        };
        let mut t = toml::Table::new();
        t.insert("order".into(), words(&self.order));
        t.insert("out".into(), words(&self.out));
        Some(toml::Value::Table(t))
    }

    /// The items (each with its id) as the user wants them: those that are shown, and those that were taken out. One the order does
    /// not know (the theme is new, or the item was not there when the user arranged it) stands behind the one it follows in the theme.
    pub fn sort<T>(&self, items: Vec<(String, T)>) -> (Vec<T>, Vec<T>) {
        let names: Vec<String> = items.iter().map(|(id, _)| name_of(id).into()).collect();
        let shown = self.shown(&names);
        let mut slots: Vec<Option<T>> = items.into_iter().map(|(_, t)| Some(t)).collect();
        let first = shown.into_iter().filter_map(|i| slots[i].take()).collect();
        (first, slots.into_iter().flatten().collect())
    }

    /// The places in `names` of those that are shown, in the user's order.
    fn shown(&self, names: &[String]) -> Vec<usize> {
        let mut l: Vec<usize> = vec![];
        for w in self.order.iter().filter(|w| !self.out.contains(w)) {
            // (several items of one name, the games of a list, stay together)
            l.extend((0..names.len()).filter(|i| names[*i] == *w));
        }
        for (i, name) in names.iter().enumerate() {
            if self.out.contains(name) || l.contains(&i) {
                continue;
            }
            let after = (0..i).rev().find_map(|b| l.iter().position(|x| *x == b));
            l.insert(after.map_or(0, |a| a + 1), i);
        }
        l
    }

    /// The item `id` goes to this place among those that are shown now (`ids`, all items in the theme's order); one that was taken
    /// out comes back there. False: there is no such item.
    pub fn place(&mut self, ids: &[String], id: &str, to: usize) -> bool {
        let names: Vec<String> = ids.iter().map(|i| name_of(i).into()).collect();
        let name = name_of(id).to_string();
        if !names.contains(&name) {
            return false;
        }
        let mut l: Vec<String> = vec![];
        for i in self.shown(&names) {
            if names[i] != name && !l.contains(&names[i]) {
                l.push(names[i].clone());
            }
        }
        l.insert(to.min(l.len()), name.clone());
        self.out.retain(|w| *w != name);
        self.order = self.with_absent(l, &names);
        true
    }

    /// The item `id` is taken out. False: there is no such item, or it is the last one: an empty channel could not be arranged any more.
    pub fn take_out(&mut self, ids: &[String], id: &str) -> bool {
        let names: Vec<String> = ids.iter().map(|i| name_of(i).into()).collect();
        let name = name_of(id).to_string();
        let shown = self.shown(&names);
        if !shown.iter().any(|i| names[*i] == name) || shown.iter().all(|i| names[*i] == name) {
            return false;
        }
        let mut l: Vec<String> = vec![];
        for i in shown {
            if names[i] != name && !l.contains(&names[i]) {
                l.push(names[i].clone());
            }
        }
        self.order = self.with_absent(l, &names);
        self.out.push(name);
        self.out.truncate(MOST);
        true
    }

    /// The new order `l`, and in it the names the old one knows of items that are not there at the moment (captures while there are
    /// none): each behind the one it followed.
    fn with_absent(&self, mut l: Vec<String>, names: &[String]) -> Vec<String> {
        for (i, w) in self.order.iter().enumerate() {
            if names.contains(w) || self.out.contains(w) || l.contains(w) {
                continue;
            }
            let after = self.order[..i]
                .iter()
                .rev()
                .find_map(|b| l.iter().position(|x| x == b));
            l.insert(after.map_or(0, |a| a + 1), w.clone());
        }
        l.truncate(MOST);
        l
    }
}

#[cfg(test)]
#[path = "arrange_tests.rs"]
mod tests;
