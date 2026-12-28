//! The result cache of the query thread (spec 9): key lists per `(rule hash, state epoch, ext_prio_gen,
//! pga stamp, local calendar day when the rule has an age_* leaf, the build keys of the lazy tables the
//! query reads)`, a small LRU of 16 entries. A hit costs
//! nothing; a miss runs the query. A query that ran out of its budget (`TooSlow`) is never stored, so the
//! previous result and its key stay (5.4 step 5).

use crate::compile::{Compiled, Needs};
use crate::conn::{ListOpts, PgaStamp, QueryConn, Result, Scope};
use crate::sort::SortKey;
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Entries kept.
pub const CACHE_ENTRIES: usize = 16;

/// What a cached list depends on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    /// The compiled text, its bound values, the view options (sort, scope, limit, hidden), the set of
    /// search keys, and the part of [`CacheKey::with_part`].
    rule: u64,
    /// `PRAGMA data_version` of state.db (D71).
    state_epoch: i64,
    /// The extension host's priority generation (5.4).
    ext_prio_gen: u64,
    /// The pga stamp and identity epoch of the tables the query read.
    pga: Option<(PgaStamp, u64)>,
    /// The local day of the `age_*` bounds, for rules that have one (5.2); `None` for the others.
    day: Option<String>,
    /// What the lazy tables the query reads (`t_play`; the field tables) were built for, read inside
    /// the builds: a commit between a build in `prepare` and this key would otherwise store the list of
    /// the old table under the key of the rebuilt one (verification 2). `None` for a table not read.
    tables: (Option<(i64, u64)>, Option<u64>),
}

impl QueryConn {
    /// The cache key of a list of `c` with `opts`, now. Call it after [`QueryConn::refresh`] and after
    /// [`QueryConn::set_search`] or [`QueryConn::clear_search`]: the pga part is the stamp of the tables
    /// the query will read, and the set of search keys is part of the key. For groups add the field with
    /// [`CacheKey::with_part`].
    pub fn cache_key(&self, c: &Compiled, opts: &ListOpts, ext_prio_gen: u64) -> Result<CacheKey> {
        let mut h = DefaultHasher::new();
        c.expr.hash(&mut h);
        for p in &c.params {
            format!("{p:?}").hash(&mut h);
        }
        opts.show_hidden.hash(&mut h);
        opts.limit.hash(&mut h);
        match opts.scope {
            Scope::All => 0u8.hash(&mut h),
            Scope::Category(id) => (1u8, id).hash(&mut h),
            Scope::Favourites => 2u8.hash(&mut h),
        }
        opts.sort
            .as_ref()
            .map(|s| (s.field().to_string(), s.desc()))
            .hash(&mut h);
        // the set of keys the matcher accepted, not only whether a search is on (verification 1)
        self.search_hash.hash(&mut h);
        let sorted = opts.sort.as_ref().map(SortKey::needs).unwrap_or_default();
        let tables = self.build_keys(Needs {
            play: c.needs.play || sorted.play,
            field: c.needs.field || sorted.field,
        });
        Ok(CacheKey {
            rule: h.finish(),
            state_epoch: self.state_epoch()?,
            ext_prio_gen,
            pga: self.pga_key.clone(),
            day: c.day_key.clone(),
            tables,
        })
    }
}

impl CacheKey {
    /// The key of a result that also depends on `part`: the field of [`QueryConn::groups`] (or of a
    /// facet), so one [`ResultCache`] holds the groups of several fields and one field's groups never
    /// answer for another's.
    pub fn with_part(mut self, part: &str) -> CacheKey {
        let mut h = DefaultHasher::new();
        self.rule.hash(&mut h);
        part.hash(&mut h);
        self.rule = h.finish();
        self
    }
}

/// A small LRU of results by [`CacheKey`].
#[derive(Debug, Clone, Default)]
pub struct ResultCache<T> {
    entries: VecDeque<(CacheKey, T)>,
}

impl<T: Clone> ResultCache<T> {
    pub fn new() -> Self {
        ResultCache {
            entries: VecDeque::new(),
        }
    }

    /// The result for `key`, made the most recent.
    pub fn get(&mut self, key: &CacheKey) -> Option<T> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let e = self.entries.remove(i)?;
        let v = e.1.clone();
        self.entries.push_front(e);
        Some(v)
    }

    /// Store a result; the least recent entry goes when there are [`CACHE_ENTRIES`].
    pub fn put(&mut self, key: CacheKey, v: T) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push_front((key, v));
        self.entries.truncate(CACHE_ENTRIES);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
