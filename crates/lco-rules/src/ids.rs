//! The ids a rule may name (D46): tags by `tag.id`, categories by `console_category.id`, statuses by key.
//! The compiler checks each id of a leaf against this snapshot (5.4 step 2, "Resolve"); an id that is not
//! here makes the node `missing` (5.6).

use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

/// A snapshot of the existing tag ids, category registry ids and status keys of state.db.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ids {
    pub tags: HashSet<i64>,
    /// Registry rows a rule may use. A row in its Undo window (`attention = 'deleted'`) or gone from
    /// Lutris (`'gone-in-lutris'`) is missing until it comes back (decision RU-6).
    pub categories: HashSet<i64>,
    /// Status key to `completion_status.id`.
    pub statuses: HashMap<String, i64>,
}

impl Ids {
    /// Read the three lists from state.db (the main schema of the query connection).
    pub fn load(conn: &Connection) -> rusqlite::Result<Ids> {
        let mut ids = Ids::default();
        let mut st = conn.prepare("SELECT id FROM main.tag")?;
        for r in st.query_map([], |r| r.get::<_, i64>(0))? {
            ids.tags.insert(r?);
        }
        let mut st = conn.prepare(
            "SELECT id FROM main.console_category WHERE attention NOT IN ('deleted', 'gone-in-lutris')",
        )?;
        for r in st.query_map([], |r| r.get::<_, i64>(0))? {
            ids.categories.insert(r?);
        }
        let mut st = conn.prepare("SELECT key, id FROM main.completion_status")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            let (k, id) = r?;
            ids.statuses.insert(k, id);
        }
        Ok(ids)
    }
}

/// The names a user sees for the ids a rule, a group or a facet holds (D46: a rename changes the name
/// shown and nothing stored): tag names, category names, status labels with their place in the list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    pub tags: HashMap<i64, String>,
    /// Every registry row, by registry id.
    pub categories: HashMap<i64, String>,
    /// The rows among them that are deleted, as in [`Ids::categories`]: a rule that names one still shows its name, but
    /// nothing offers it.
    pub categories_gone: HashSet<i64>,
    /// Status key to (label, place): the place orders statuses as the user's list does (`sort`, then id).
    pub statuses: HashMap<String, (String, i64)>,
}

impl Names {
    /// Read the three lists from state.db (the main schema of the query connection).
    pub fn load(conn: &Connection) -> rusqlite::Result<Names> {
        let mut n = Names::default();
        let mut st = conn.prepare("SELECT id, name FROM main.tag")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = r?;
            n.tags.insert(id, name);
        }
        let mut st = conn.prepare(
            "SELECT id, name, attention IN ('deleted', 'gone-in-lutris') FROM main.console_category",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })? {
            let (id, name, is_gone) = r?;
            n.categories.insert(id, name);
            if is_gone {
                n.categories_gone.insert(id);
            }
        }
        let mut st =
            conn.prepare("SELECT key, label, sort * 1000000 + id FROM main.completion_status")?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })? {
            let (k, label, place) = r?;
            n.statuses.insert(k, (label, place));
        }
        Ok(n)
    }
}
