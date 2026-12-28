//! The queries of one Library view (spec 5.7, 5.8): the entry point that prepares a rule, the count, the
//! groups, the facets, the collection counts, the field lists and smart playlists.
//!
//! Every query of a view reads `t_game` as `g` with the one list predicate and `v_game` as `v` with the
//! rule ([`QueryConn::run`] does the same), so a count, a group, a facet and the cards of the same tab
//! agree. Values come from [`crate::compile::value_sql`], the text a rule leaf reads, so a group, a facet
//! and a rule cannot disagree about a value either. A value nobody reported is unknown: it is the last
//! group, "No value", and the last row of a facet, "Unknown" (D77); it is never 0.

use crate::compile::{CompileCtx, Compiled, Needs, compile, gated, value_sql};
use crate::conn::{Clock, Error, HIDDEN_VIEW_PREDICATE, ListOpts, QueryConn, Result, Timed};
use crate::ids::{Ids, Names};
use crate::registry::{
    Bucket, Buckets, CATEGORY_LIVE, FacetKind, FieldDef, Ns, Registry, STATUS_KEY, Source,
};
use crate::sort::{self, Sort, SortKey};
use crate::types::FieldType;
use lco_base::{ExtFieldSource, natural_cmp};
use rusqlite::params_from_iter;
use rusqlite::types::Value as SqlValue;
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Groups shown at most (5.7); the rest fold into one group "More".
pub const MAX_GROUPS: usize = 500;
/// Values of one facet at most (5.7); a search box finds the others.
pub const MAX_FACET_VALUES: usize = 100;
/// The title of the group of games whose value is unknown (always the last group).
pub const NO_VALUE: &str = "No value";
/// The title of the group that holds the groups after the first [`MAX_GROUPS`].
pub const MORE: &str = "More";
/// The label of a facet's Unknown row.
pub const UNKNOWN: &str = "Unknown";
/// The label of an extension field's Unknown row (8.1: values exist only for games that were fetched).
pub const NO_DATA_YET: &str = "No data yet";
/// Fields that are in none of the group, sort and facet lists before phase 10, whatever their counts
/// (5.3: console sessions are empty until then).
pub const NOT_LISTED_BEFORE_PHASE_10: &[&str] = &["play.sessions"];

/// One group of a grouped view (`Section`, 7.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// `<field id>:<value>`; the unknown group is `<field id>!none` and "More" is `<field id>!more`.
    pub id: String,
    pub title: String,
    /// The value as text (`Section.value`): an option or status key, a tag or category id, a member, the
    /// year, the lower end of a range; empty for "No value" and "More".
    pub value: String,
    /// The "No value" group.
    pub unknown: bool,
    /// The games of the group in list order. A game of a set field is in each of its groups (D14).
    pub keys: Vec<String>,
}

/// A grouped view: `Section.games` is authoritative and `keys` is the de-duplicated union in view order
/// (`Library.games`, 6.8).
#[derive(Debug, Clone, PartialEq)]
pub struct Grouped {
    pub field: String,
    /// The field groups as ranges (a number, duration or rating field, D54): `Choice.detail` "ranges".
    pub ranges: bool,
    pub groups: Vec<Group>,
    pub keys: Vec<String>,
    /// The list was cut at its limit (a playlist's `limit_n`, else [`crate::conn::DEFAULT_LIMIT`]), as
    /// `Outcome::Rows.more`: more games match than the sections hold. Not the "More" group.
    pub more: bool,
}

/// One row of a facet (`FacetValue`, 7.1).
#[derive(Debug, Clone, PartialEq)]
pub struct FacetValue {
    /// What a toggle stores: an option or status key, a tag or category id, `true` or `false`; empty for
    /// the Unknown row.
    pub value: String,
    pub label: String,
    /// Games of the current result with this facet's own filter removed (5.7).
    pub count: u64,
    /// The Unknown row (always the last row; absent for `state.tag` and `lutris.category`).
    pub unknown: bool,
}

/// The step of a ranged facet of dates: one day.
pub const DATE_STEP: f64 = 86_400.0;
/// The step of a ranged facet of durations: one hour.
pub const HOUR_STEP: f64 = 3_600.0;

/// The `min`, `max` and step of a ranged facet (numbers, durations, ratings and dates; dates as unix
/// seconds of their local start).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacetRange {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// One facet of the filter panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    pub field: String,
    pub kind: FacetKind,
    /// Values, then the Unknown row. A ranged facet holds exactly the Unknown row.
    pub values: Vec<FacetValue>,
    /// A ranged facet's known span; `None` when no game of the result has a value, or not ranged.
    pub range: Option<FacetRange>,
    /// More values than [`MAX_FACET_VALUES`] matched; the search box finds them.
    pub more: bool,
}

/// The counts of the tab strip and the Categories page (5.7): each one query, all with the list
/// predicate, so each equals the length of its list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionCounts {
    pub all: u64,
    pub favourites: u64,
    /// The n of "Hidden games (n)": the Hidden view's length (installed hidden and stale games; no search).
    pub hidden: u64,
    /// By registry id (`console_category.id`). A category with no listed game has no entry (count 0).
    pub categories: BTreeMap<i64, u64>,
}

/// One field of a list (`Choice`, 7.1): the rule editor's field picker, the group modes, the sorts and
/// the facets.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldChoice {
    pub id: String,
    /// "<extension name>: <label>" for an extension field, cut to 60 characters (5.3 "Labels").
    pub label: String,
    /// The namespace; `ns.group_label()` is `Choice.detail` of the rule editor's field picker (6.10).
    pub ns: Ns,
    /// Games with a known value (the picker's `Choice.count`; 0 is "no data yet").
    pub count: u64,
    /// Groups as ranges (`Choice.detail` "ranges" of a group mode).
    pub ranges: bool,
}

impl QueryConn {
    /// Prepare one request (5.4 steps 1 to 3): read the ids that exist (D46), compile the rule, copy the
    /// pga facts when the stamp or `identity_gen` moved, and build the lazy tables the rule and the sort of
    /// `opts` read. [`QueryConn::run`], [`QueryConn::count`] and [`QueryConn::groups`] then take the
    /// returned rule. A failed pga copy keeps the previous tables ([`QueryConn::last_error`]).
    pub fn prepare(
        &mut self,
        rule: &str,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        identity_gen: u64,
        now: i64,
        opts: &ListOpts,
    ) -> Result<Compiled> {
        let ids = Ids::load(&self.conn)?;
        let c = compile(
            rule,
            reg,
            &CompileCtx {
                zone: self.zone(),
                now,
                ids: &ids,
            },
        );
        self.refresh(identity_gen)?;
        let n = opts.sort.as_ref().map(SortKey::needs).unwrap_or_default();
        self.ensure(
            Needs {
                play: c.needs.play || n.play,
                field: c.needs.field || n.field,
            },
            reg,
            ext,
        )?;
        Ok(c)
    }

    /// The number of games [`QueryConn::run`] would list for `c` and `opts`: a playlist's, a preset's and
    /// the rule editor's count (5.7, 6.10). A playlist's `limit_n` (`opts.limit`) cuts it as it cuts the
    /// list, so the tab and its count agree; without one, the 5000-row cap of the list does not apply
    /// (the list says `more`).
    pub fn count(
        &mut self,
        c: &Compiled,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<u64>> {
        let mut params = c.params.clone();
        let from = self.view_from(&c.expr, opts, &mut params, "");
        let sql = format!("SELECT COUNT(*) {from}");
        let cut = opts
            .limit
            .map(|n| u64::from(n.min(crate::conn::DEFAULT_LIMIT)));
        self.timed(clock, |conn| {
            conn.query_row(&sql, params_from_iter(params.iter()), |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| cut.map_or(n as u64, |cut| (n as u64).min(cut)))
        })
    }

    /// Group the result of `c` by `field` (5.7, D54): one group per value of a scalar field, one per year
    /// of a date, fixed buckets for the known core numbers and five equal ranges over the whole library
    /// for any other number, duration or rating; a game of a set field is in each of its groups; unknown
    /// is the last group "No value"; at most [`MAX_GROUPS`] groups, the rest in "More". Within a group the
    /// games keep the order of `opts.sort`. The Hidden view is never grouped (5.7).
    pub fn groups(
        &mut self,
        c: &Compiled,
        field: &str,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<Grouped>> {
        let def = reg
            .get(field)
            .filter(|d| d.groupable)
            .cloned()
            .ok_or_else(|| Error::UnknownField(field.to_string()))?;
        let mut needs = opts.sort.as_ref().map(SortKey::needs).unwrap_or_default();
        needs.play |= def.reads_play();
        needs.field |= def.reads_field_best();
        self.ensure(needs, reg, ext)?;
        let names = Names::load(&self.conn)?;
        let auto = match def.buckets {
            None if def.ty.is_numeric() => match self.library_span(&def, clock)? {
                Timed::Done(s) => Some(AutoRanges::of(s, def.ty == FieldType::Duration)),
                Timed::TooSlow => return Ok(Timed::TooSlow),
            },
            _ => None,
        };
        let mut params = c.params.clone();
        let (join, gv) = member_value(&def, &mut params, true);
        let from = self.view_from(&c.expr, opts, &mut params, &join);
        let order = sort::order_by(opts.sort.as_ref(), &mut params);
        let sql = format!("SELECT v.game_key, {gv} {from} ORDER BY {order}");
        let rows = match self.timed(clock, |conn| {
            let mut st = conn.prepare(&sql)?;
            let rows = st.query_map(params_from_iter(params.iter()), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, SqlValue>(1)?))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        })? {
            Timed::Done(r) => r,
            Timed::TooSlow => return Ok(Timed::TooSlow),
        };
        // the sections hold the games the list holds: the first `limit` games in list order (5.7, a count
        // and the cards of a tab agree; verification 2)
        let limit = opts
            .limit
            .unwrap_or(crate::conn::DEFAULT_LIMIT)
            .min(crate::conn::DEFAULT_LIMIT);
        let (rows, more) = first_games(rows, limit as usize);
        let g = Grouper {
            def: &def,
            names: &names,
            zone: self.zone(),
            auto: auto.as_ref(),
        };
        let mut grouped = g.group(rows);
        grouped.more = more;
        Ok(Timed::Done(grouped))
    }

    /// The smallest and largest known value of a field over the whole library (installed, not stale;
    /// not the filtered result, so groups do not move when a filter changes, 5.7), and whether every value
    /// is whole, and how many distinct values there are.
    fn library_span(&mut self, def: &FieldDef, clock: &Arc<dyn Clock>) -> Result<Timed<Span>> {
        let mut params = Vec::new();
        let x = gated(def, value_sql(def, &mut params));
        let sql = format!(
            "SELECT MIN(x), MAX(x), COUNT(DISTINCT x), COUNT(CASE WHEN x <> CAST(x AS INTEGER) THEN 1 END)
             FROM (SELECT {x} AS x FROM t_game g JOIN v_game v ON v.lutris_id = g.id
                   WHERE {} AND typeof({x}) IN ('integer', 'real'))",
            crate::conn::list_predicate(true, false)
        );
        self.timed(clock, |conn| {
            conn.query_row(&sql, params_from_iter(params.iter()), |r| {
                Ok(Span {
                    min: r.get::<_, Option<f64>>(0)?,
                    max: r.get::<_, Option<f64>>(1)?,
                    distinct: r.get::<_, i64>(2)?,
                    fractional: r.get::<_, i64>(3)?,
                })
            })
        })
    }

    /// The facets of the filter panel for `fields` (5.7): for each, the values with the number of games of
    /// the current result **with that facet's own filter removed** (the children of the root `all` group
    /// whose leaves all name the field), the list predicate, the scope and the search kept. One query per
    /// facet. Every facet ends with its Unknown row except `state.tag` and `lutris.category`; a ranged
    /// facet gives `min`, `max` and a step and holds only that row. `search` keeps the values of one facet
    /// whose label contains the text (folded, D44) before the cap of [`MAX_FACET_VALUES`].
    #[allow(clippy::too_many_arguments)]
    pub fn facets(
        &mut self,
        rule: &str,
        fields: &[&str],
        search: Option<(&str, &str)>,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        now: i64,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<Vec<Facet>>> {
        let ids = Ids::load(&self.conn)?;
        let names = Names::load(&self.conn)?;
        let ctx = CompileCtx {
            zone: &self.zone().clone(),
            now,
            ids: &ids,
        };
        let whole = compile(rule, reg, &ctx);
        let mut out = Vec::new();
        for id in fields {
            let Some(def) = reg.get(id).filter(|d| d.facet != FacetKind::None) else {
                continue;
            };
            // a damaged rule matches nothing, with or without the facet's children
            let c = match (whole.state, without_field(rule, id)) {
                (crate::compile::RuleState::Damaged(_), _) | (_, None) => whole.clone(),
                (_, Some(r)) => compile(&r, reg, &ctx),
            };
            self.ensure(
                Needs {
                    play: c.needs.play || def.reads_play(),
                    field: c.needs.field || def.reads_field_best(),
                },
                reg,
                ext,
            )?;
            let text = search.filter(|(f, _)| f == id).map(|(_, t)| t);
            match self.facet(def, &c, &names, text, opts, clock) {
                Ok(Timed::Done(f)) => out.push(f),
                Ok(Timed::TooSlow) => return Ok(Timed::TooSlow),
                // one facet that cannot be read is left out; the others still load (review 1 of the
                // build, p4-rv1-code-1: a text value once made every facet fail)
                Err(e) => tracing::warn!("facet {id} left out: {e}"),
            }
        }
        Ok(Timed::Done(out))
    }

    fn facet(
        &mut self,
        def: &FieldDef,
        c: &Compiled,
        names: &Names,
        search: Option<&str>,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<Facet>> {
        let unknown_label = if def.ns == Ns::Ext {
            NO_DATA_YET
        } else {
            UNKNOWN
        };
        let mut facet = Facet {
            field: def.id.clone(),
            kind: def.facet,
            values: Vec::new(),
            range: None,
            more: false,
        };
        let mut params = c.params.clone();
        let unknown: u64;
        if def.facet == FacetKind::Range {
            let x = range_value(def, &mut params);
            let from = self.view_from(&c.expr, opts, &mut params, "");
            // only a number is a known value of a range: a text one counts as unknown (p4-rv1-code-1)
            let sql = format!(
                "SELECT MIN(n), MAX(n), COUNT(*) - COUNT(n), COUNT(CASE WHEN n <> CAST(n AS INTEGER) THEN 1 END)
                 FROM (SELECT CASE WHEN typeof(x) IN ('integer', 'real') THEN x END AS n
                       FROM (SELECT {x} AS x {from}))"
            );
            let r = self.timed(clock, |conn| {
                conn.query_row(&sql, params_from_iter(params.iter()), |r| {
                    Ok((
                        r.get::<_, Option<f64>>(0)?,
                        r.get::<_, Option<f64>>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
            })?;
            let Timed::Done((min, max, unk, fractional)) = r else {
                return Ok(Timed::TooSlow);
            };
            unknown = unk as u64;
            if let (Some(min), Some(max)) = (min, max) {
                let step = match def.ty {
                    FieldType::Date => DATE_STEP,
                    FieldType::Duration => HOUR_STEP,
                    _ if fractional == 0 => 1.0,
                    _ => 0.1,
                };
                facet.range = Some(FacetRange { min, max, step });
            }
        } else {
            let (join, gv) = member_value(def, &mut params, false);
            let set = def.ty == FieldType::Set;
            let from = self.view_from(&c.expr, opts, &mut params, &join);
            let count = if set {
                "COUNT(DISTINCT v.game_key)"
            } else {
                "COUNT(*)"
            };
            let sql = format!("SELECT {gv} AS fv, {count} {from} GROUP BY fv");
            let rows = match self.timed(clock, |conn| {
                let mut st = conn.prepare(&sql)?;
                let rows = st.query_map(params_from_iter(params.iter()), |r| {
                    Ok((r.get::<_, SqlValue>(0)?, r.get::<_, i64>(1)? as u64))
                })?;
                rows.collect::<rusqlite::Result<Vec<_>>>()
            })? {
                Timed::Done(r) => r,
                Timed::TooSlow => return Ok(Timed::TooSlow),
            };
            let mut unk = 0;
            let mut values: Vec<(OrderKey, FacetValue)> = Vec::new();
            for (v, n) in rows {
                match label_of(def, names, &v) {
                    Some((value, label, key)) => values.push((
                        key,
                        FacetValue {
                            value,
                            label,
                            count: n,
                            unknown: false,
                        },
                    )),
                    None => unk += n,
                }
            }
            if set && !def.known_empty {
                // a game with no member row is unknown for a custom multi_enum or a metadata set (5.5)
                let mut p2 = c.params.clone();
                let known = set_known(def, &mut p2);
                let from = self.view_from(&c.expr, opts, &mut p2, "");
                let sql = format!("SELECT COUNT(*) {from} AND NOT ({known})");
                match self.timed(clock, |conn| {
                    conn.query_row(&sql, params_from_iter(p2.iter()), |r| r.get::<_, i64>(0))
                })? {
                    Timed::Done(n) => unk = n as u64,
                    Timed::TooSlow => return Ok(Timed::TooSlow),
                }
            }
            unknown = unk;
            values.sort_by(|a, b| a.0.cmp(&b.0));
            let mut values: Vec<FacetValue> = values.into_iter().map(|(_, v)| v).collect();
            if let Some(t) = search {
                let t = lco_base::fold(t);
                values.retain(|v| lco_base::fold(&v.label).contains(&t));
            }
            if values.len() > MAX_FACET_VALUES {
                values.truncate(MAX_FACET_VALUES);
                facet.more = true;
            }
            facet.values = values;
        }
        if !def.known_empty {
            facet.values.push(FacetValue {
                value: String::new(),
                label: unknown_label.to_string(),
                count: unknown,
                unknown: true,
            });
        }
        Ok(Timed::Done(facet))
    }

    /// The counts of the built-in tabs and of every category (5.7): one query each, the category counts
    /// one `GROUP BY` over `t_link` joined to the registry, all with the list predicate (and the search
    /// when one is active). The hidden count is the Hidden view's, which ignores the search (6.6).
    /// Test and bench support.
    pub fn collection_counts(&mut self, show_hidden: bool) -> Result<CollectionCounts> {
        let pred = crate::conn::list_predicate(show_hidden, self.search_hash.is_some());
        let one = |sql: &str| -> Result<u64> {
            Ok(self.conn.query_row(sql, [], |r| r.get::<_, i64>(0))? as u64)
        };
        let all = one(&format!("SELECT COUNT(*) FROM t_game g WHERE {pred}"))?;
        let favourites = one(&format!(
            "SELECT COUNT(*) FROM t_game g WHERE {pred} AND g.id IN (SELECT game_id FROM t_fav)"
        ))?;
        let hidden = one(&format!(
            "SELECT COUNT(*) FROM t_game g WHERE {HIDDEN_VIEW_PREDICATE}"
        ))?;
        let sql = format!(
            "SELECT cc.id, COUNT(*) FROM t_link l JOIN console_category cc ON cc.lutris_id = l.cat_id
             JOIN t_game g ON g.id = l.game_id WHERE {pred} AND {CATEGORY_LIVE} GROUP BY cc.id"
        );
        let mut categories = BTreeMap::new();
        let mut st = self.conn.prepare(&sql)?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (id, n) = r?;
            categories.insert(id, n as u64);
        }
        Ok(CollectionCounts {
            all,
            favourites,
            hidden,
            categories,
        })
    }

    /// For every field of `reg`, the number of listed games (the list predicate without the search) with
    /// a known value (5.3 "Which lists a field appears in"): the picker's count and the filter of
    /// [`group_fields`], [`sort_fields`] and [`facet_fields`]. A set field counts the games with at least
    /// one member (an empty set is a known state, but it gives nothing to group or filter by). Builds
    /// `t_play` and the field tables when they are due; the caller has called [`QueryConn::refresh`].
    pub fn known_counts(
        &mut self,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        show_hidden: bool,
    ) -> Result<BTreeMap<String, u64>> {
        let needs = Needs {
            play: reg.fields().iter().any(FieldDef::reads_play),
            field: reg.fields().iter().any(FieldDef::reads_field_best),
        };
        self.ensure(needs, reg, ext)?;
        let mut params = Vec::new();
        let cols: Vec<String> = reg
            .fields()
            .iter()
            .map(|d| {
                if d.ty == FieldType::Set {
                    let any = gated(d, set_any_member(d, &mut params));
                    format!("COUNT(CASE WHEN {any} THEN 1 END)")
                } else {
                    format!("COUNT({})", gated(d, value_sql(d, &mut params)))
                }
            })
            .collect();
        let sql = format!(
            "SELECT {} FROM t_game g JOIN v_game v ON v.lutris_id = g.id WHERE {}",
            cols.join(", "),
            crate::conn::list_predicate(show_hidden, false)
        );
        let counts: Vec<i64> = self
            .conn
            .query_row(&sql, params_from_iter(params.iter()), |r| {
                (0..cols.len()).map(|i| r.get::<_, i64>(i)).collect()
            })?;
        Ok(reg
            .fields()
            .iter()
            .zip(counts)
            .map(|(d, n)| (d.id.clone(), n as u64))
            .collect())
    }

    /// A smart playlist (5.8, D37): its rule, its stored sort and `limit_n` (`None` or 0: no limit, at most
    /// 5000 rows), evaluated now; never stored as member rows. The compiled rule carries the per-node
    /// diags (a deleted tag, status or category is a `missing` node, 5.6).
    #[allow(clippy::too_many_arguments)]
    pub fn smart_playlist(
        &mut self,
        rule: &str,
        sort: &str,
        limit_n: Option<i64>,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        identity_gen: u64,
        now: i64,
        show_hidden: bool,
        clock: &Arc<dyn Clock>,
    ) -> Result<(Compiled, crate::conn::Outcome)> {
        let opts = ListOpts {
            show_hidden,
            limit: playlist_limit(limit_n),
            sort: Some(Sort::parse(sort).resolve(reg)),
            ..ListOpts::default()
        };
        let c = self.prepare(rule, reg, ext, identity_gen, now, &opts)?;
        let out = self.run(&c, &opts, clock)?;
        Ok((c, out))
    }
}

/// `limit_n` of a playlist as a row limit: `None` and 0 are no limit (the 5000 rows of 5.6), larger values
/// are cut to 5000, a negative one is no limit.
pub fn playlist_limit(limit_n: Option<i64>) -> Option<u32> {
    match limit_n {
        Some(n) if n > 0 => Some(n.min(i64::from(crate::conn::DEFAULT_LIMIT)) as u32),
        _ => None,
    }
}

/// The rule with the facet's own filter removed (5.7): the children of the root `all` group that are a
/// leaf on `field`, or a group whose children are all leaves on `field` (a toggle's `none` group, 5.8).
/// `None` when the root is not an `all` group (nothing to remove: the rule is used as it is).
pub fn without_field(rule: &str, field: &str) -> Option<String> {
    let mut root: Value = serde_json::from_str(rule).ok()?;
    let o = root.as_object_mut()?;
    if o.contains_key("any") || o.contains_key("none") || o.contains_key("field") {
        return None;
    }
    let children = o.get_mut("all")?.as_array_mut()?;
    let on_field =
        |n: &Value| n.get("field").and_then(Value::as_str) == Some(field) && n.get("op").is_some();
    children.retain(|c| {
        let own = on_field(c)
            || ["all", "any", "none"].iter().any(|k| {
                c.get(*k)
                    .and_then(Value::as_array)
                    .is_some_and(|l| !l.is_empty() && l.iter().all(on_field))
            });
        !own
    });
    Some(root.to_string())
}

/// The rule editor's field picker (5.3 "Labels"): every rule field, in the registry's order, with its
/// count (0 is "no data yet"). `ext_name` gives an extension's display name by its id.
pub fn rule_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {
    choices(reg, counts, ext_name, |d| d.is_rule_field(), false)
}

/// `Library.group-modes` (5.3, 5.7): the groupable fields with at least one known value ("None" is the
/// caller's first row).
pub fn group_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {
    choices(reg, counts, ext_name, |d| d.groupable, true)
}

/// `Library.sorts` (5.7): the sortable fields with at least one known value.
pub fn sort_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {
    choices(
        reg,
        counts,
        ext_name,
        |d| d.sortable && d.ty != FieldType::Set,
        true,
    )
}

/// The facets of the filter panel (5.7): the fields with a facet and at least one known value.
pub fn facet_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {
    choices(reg, counts, ext_name, |d| d.facet != FacetKind::None, true)
}

fn choices(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
    keep: impl Fn(&FieldDef) -> bool,
    only_known: bool,
) -> Vec<FieldChoice> {
    reg.fields()
        .iter()
        .filter(|d| keep(d))
        .filter_map(|d| {
            let count = counts.get(&d.id).copied().unwrap_or(0);
            let hidden =
                only_known && (count == 0 || NOT_LISTED_BEFORE_PHASE_10.contains(&d.id.as_str()));
            (!hidden).then(|| FieldChoice {
                id: d.id.clone(),
                label: reg.display_label(&d.id, ext_name),
                ns: d.ns,
                count,
                ranges: d.ty.is_numeric(),
            })
        })
        .collect()
}

/// The rows of the first `limit` games of `rows` (in list order; a game of a set field has a row per
/// member), and whether a game was left out.
fn first_games(rows: Vec<(String, SqlValue)>, limit: usize) -> (Vec<(String, SqlValue)>, bool) {
    let mut kept = std::collections::HashSet::new();
    let mut more = false;
    let rows = rows
        .into_iter()
        .filter(|(key, _)| {
            if kept.contains(key) {
                return true;
            }
            if kept.len() == limit {
                more = true;
                return false;
            }
            kept.insert(key.clone());
            true
        })
        .collect();
    (rows, more)
}

/// The facet value of a ranged field: a number, or the local start of a date (a timestamp is itself).
fn range_value(def: &FieldDef, params: &mut Vec<SqlValue>) -> String {
    let x = gated(def, value_sql(def, params));
    if def.ty == FieldType::Date && !def.is_timestamp() {
        format!("lco_date_start({x})")
    } else {
        x
    }
}

/// The join and the value of a field for group-by and facets: a set field joins its member rows (`LEFT`
/// for group-by, so a game with none is in "No value"; inner for facet counts), a scalar has its value
/// expression. `state.status` gives its key (a rule compares the id).
fn member_value(def: &FieldDef, params: &mut Vec<SqlValue>, left: bool) -> (String, String) {
    let j = if left { "LEFT JOIN" } else { "JOIN" };
    let bind = |v: SqlValue, params: &mut Vec<SqlValue>| {
        params.push(v);
        format!("?{}", params.len())
    };
    match &def.source {
        Source::Func(_) if def.id == "state.tag" => (
            format!("{j} game_tag m ON m.game_key = v.game_key"),
            "m.tag_id".to_string(),
        ),
        Source::Func(_) if def.id == "lutris.category" => (
            // reserved names have no registry row, so `favorite`, `.hidden` and `all` never make a group
            format!(
                "{j} (SELECT l.game_id AS gid, cc.id AS mv FROM t_link l JOIN console_category cc ON cc.lutris_id = l.cat_id WHERE {CATEGORY_LIVE}) m ON m.gid = v.lutris_id"
            ),
            gated(def, "m.mv".to_string()),
        ),
        Source::Custom(id) if def.ty == FieldType::Set => {
            let p = bind(SqlValue::Integer(*id), params);
            (
                format!("{j} custom_field_multi m ON m.game_key = v.game_key AND m.field_id = {p}"),
                "m.value".to_string(),
            )
        }
        Source::Members(f) => {
            let p = bind(SqlValue::Text(f.clone()), params);
            (
                format!("{j} t_field_member m ON m.game_key = v.game_key AND m.field = {p}"),
                "m.value".to_string(),
            )
        }
        Source::Func(_) => (String::new(), "NULL".to_string()),
        _ if def.id == "state.status" => (String::new(), STATUS_KEY.to_string()),
        _ => (String::new(), gated(def, value_sql(def, params))),
    }
}

/// "The game has at least one member" of a set field.
fn set_any_member(def: &FieldDef, params: &mut Vec<SqlValue>) -> String {
    match &def.source {
        Source::Func(_) if def.id == "state.tag" => {
            "EXISTS (SELECT 1 FROM game_tag m WHERE m.game_key = v.game_key)".to_string()
        }
        Source::Func(_) if def.id == "lutris.category" => format!(
            "EXISTS (SELECT 1 FROM t_link l JOIN console_category cc ON cc.lutris_id = l.cat_id WHERE l.game_id = v.lutris_id AND {CATEGORY_LIVE})"
        ),
        Source::Custom(id) => {
            params.push(SqlValue::Integer(*id));
            format!(
                "EXISTS (SELECT 1 FROM custom_field_multi m WHERE m.game_key = v.game_key AND m.field_id = ?{})",
                params.len()
            )
        }
        Source::Members(f) => {
            params.push(SqlValue::Text(f.clone()));
            format!(
                "EXISTS (SELECT 1 FROM t_field_member m WHERE m.game_key = v.game_key AND m.field = ?{})",
                params.len()
            )
        }
        _ => "0".to_string(),
    }
}

/// "The value of the set field is known" (5.3): a custom multi_enum with a value row, a metadata set
/// whose best text is a valid array; tags and categories are always known (D77).
fn set_known(def: &FieldDef, params: &mut Vec<SqlValue>) -> String {
    match &def.source {
        Source::Custom(id) => {
            params.push(SqlValue::Integer(*id));
            format!(
                "EXISTS (SELECT 1 FROM custom_field_multi c WHERE c.game_key = v.game_key AND c.field_id = ?{})",
                params.len()
            )
        }
        Source::Members(f) => {
            params.push(SqlValue::Text(f.clone()));
            format!(
                "EXISTS (SELECT 1 FROM t_field_best b WHERE b.game_key = v.game_key AND b.field = ?{} AND b.v_text IS NOT NULL)",
                params.len()
            )
        }
        _ => "1".to_string(),
    }
}

/// How groups and facet values are ordered: by rank (fixed buckets, statuses, Yes before No), by number
/// (years, decades, ranges), by natural text order (`LCO_NAT`).
#[derive(Debug, Clone, PartialEq)]
enum OrderKey {
    Rank(i64),
    Num(f64),
    Text(String),
}

impl Eq for OrderKey {}

impl PartialOrd for OrderKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderKey {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (OrderKey::Rank(a), OrderKey::Rank(b)) => a.cmp(b),
            (OrderKey::Num(a), OrderKey::Num(b)) => a.total_cmp(b),
            (OrderKey::Text(a), OrderKey::Text(b)) => natural_cmp(a, b),
            (a, b) => a.tag().cmp(&b.tag()),
        }
    }
}

impl OrderKey {
    fn tag(&self) -> u8 {
        match self {
            OrderKey::Rank(_) => 0,
            OrderKey::Num(_) => 1,
            OrderKey::Text(_) => 2,
        }
    }
}

/// The value, label and order of one facet row (or `None` for unknown).
fn label_of(def: &FieldDef, names: &Names, v: &SqlValue) -> Option<(String, String, OrderKey)> {
    let text = |v: &SqlValue| match v {
        SqlValue::Text(t) => Some(t.clone()),
        SqlValue::Integer(i) => Some(i.to_string()),
        SqlValue::Real(r) => Some(r.to_string()),
        _ => None,
    };
    let int = |v: &SqlValue| match v {
        SqlValue::Integer(i) => Some(*i),
        SqlValue::Real(r) => Some(*r as i64),
        _ => None,
    };
    match def.ty {
        FieldType::Bool => {
            let b = int(v)? != 0;
            Some((
                b.to_string(),
                if b { "Yes" } else { "No" }.to_string(),
                OrderKey::Rank(i64::from(!b)),
            ))
        }
        FieldType::Set if def.id == "state.tag" => {
            let id = int(v)?;
            let name = names
                .tags
                .get(&id)
                .cloned()
                .unwrap_or_else(|| id.to_string());
            Some((id.to_string(), name.clone(), OrderKey::Text(name)))
        }
        FieldType::Set if def.id == "lutris.category" => {
            let id = int(v)?;
            let name = names
                .categories
                .get(&id)
                .cloned()
                .unwrap_or_else(|| id.to_string());
            Some((id.to_string(), name.clone(), OrderKey::Text(name)))
        }
        _ if def.id == "state.status" => {
            let key = text(v)?;
            let (label, rank) = names
                .statuses
                .get(&key)
                .cloned()
                .unwrap_or_else(|| (key.clone(), i64::MAX));
            Some((key, label, OrderKey::Rank(rank)))
        }
        _ => {
            let t = text(v)?;
            let label = def
                .options
                .iter()
                .find(|o| o.key == t)
                .map_or_else(|| t.clone(), |o| o.label.clone());
            Some((t, label.clone(), OrderKey::Text(label)))
        }
    }
}

/// The largest magnitude up to which every whole number is an exact `f64` (2^53).
const EXACT_WHOLE: f64 = 9_007_199_254_740_992.0;

/// Smallest and largest known value of a field over the library.
struct Span {
    min: Option<f64>,
    max: Option<f64>,
    distinct: i64,
    fractional: i64,
}

/// The automatic ranges of a number, duration or rating field without a fixed bucket list (D54): five
/// equal-width ranges between the smallest and the largest known value of the whole library, edges whole
/// when every value is whole; one group per value when there are fewer than five distinct whole values;
/// one group when the smallest equals the largest.
#[derive(Debug, Clone, PartialEq)]
enum AutoRanges {
    /// No known value, or fewer than five distinct whole values: one group per value.
    Each { dur: bool },
    /// Edges `e0 .. e5`, `e5` one past the largest value; range i is `e_i ..= e_{i+1} - 1`.
    Whole { edges: [i64; 6], dur: bool },
    /// Edges `min + i * (max - min) / 5`; the last range includes `max`. Also whole values beyond 2^53.
    Real { min: f64, max: f64, dur: bool },
}

impl AutoRanges {
    fn of(s: Span, dur: bool) -> AutoRanges {
        let (Some(min), Some(max)) = (s.min, s.max) else {
            return AutoRanges::Each { dur };
        };
        let whole = s.fractional == 0;
        if min == max || (whole && s.distinct < 5) {
            return AutoRanges::Each { dur };
        }
        // whole edges only while every value is an exact whole f64 (|x| <= 2^53): the edge arithmetic
        // in i64 then cannot overflow and each edge shows as the number it is (verification 1)
        if whole && min.abs() <= EXACT_WHOLE && max.abs() <= EXACT_WHOLE {
            let (lo, hi) = (min as i64, max as i64);
            let n = hi - lo + 1;
            let mut edges = [0i64; 6];
            for (i, e) in edges.iter_mut().enumerate() {
                *e = lo + (i as i64 * n) / 5;
            }
            AutoRanges::Whole { edges, dur }
        } else {
            AutoRanges::Real { min, max, dur }
        }
    }

    /// (value text, title, order) of the range holding `v`.
    fn bucket(&self, v: f64) -> (String, String, OrderKey) {
        match self {
            AutoRanges::Each { dur } => (fmt_num(v), fmt_val(v, *dur), OrderKey::Num(v)),
            AutoRanges::Whole { edges, dur } => {
                let x = v.floor() as i64;
                let i = (0..5).rev().find(|&i| edges[i] <= x).unwrap_or(0);
                let (lo, hi) = (edges[i], edges[i + 1] - 1);
                (
                    lo.to_string(),
                    format!(
                        "{} to {}",
                        fmt_val(lo as f64, *dur),
                        fmt_val(hi as f64, *dur)
                    ),
                    OrderKey::Num(lo as f64),
                )
            }
            AutoRanges::Real { min, max, dur } => {
                // in halves, so `max - min` and `v - min` stay finite for values near f64::MAX (no
                // infinity, no NaN title); halving is exact, so other values get the same edges
                let (a, b, x) = (min / 2.0, max / 2.0, v / 2.0);
                let half_w = (b - a) / 5.0;
                let i = (((x - a) / half_w).floor() as i64).clamp(0, 4);
                let lo_half = a + i as f64 * half_w;
                let lo = 2.0 * lo_half;
                let hi = if i == 4 {
                    *max
                } else {
                    2.0 * (lo_half + half_w)
                };
                (
                    fmt_num(lo),
                    format!("{} to {}", fmt_val(lo, *dur), fmt_val(hi, *dur)),
                    OrderKey::Num(lo),
                )
            }
        }
    }
}

/// A number as text: whole numbers without a decimal point, others with at most two decimals.
fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 9.0e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A value in its display unit: durations in hours ("2.5 h"), the rest as numbers.
fn fmt_val(v: f64, dur: bool) -> String {
    if dur {
        format!("{} h", fmt_num(v / 3600.0))
    } else {
        fmt_num(v)
    }
}

struct Grouper<'a> {
    def: &'a FieldDef,
    names: &'a Names,
    zone: &'a crate::dates::Zone,
    auto: Option<&'a AutoRanges>,
}

impl Grouper<'_> {
    /// The group of one value: (id part and value text, title, order); `None` is "No value".
    fn of(&self, v: &SqlValue) -> Option<(String, String, OrderKey)> {
        if matches!(v, SqlValue::Null) {
            return None;
        }
        let num = match v {
            SqlValue::Integer(i) => Some(*i as f64),
            SqlValue::Real(r) => Some(*r),
            _ => None,
        };
        let def = self.def;
        match def.ty {
            FieldType::Date => {
                let year = if def.is_timestamp() {
                    self.zone.date_of(num? as i64)?.year()
                } else {
                    let SqlValue::Text(t) = v else { return None };
                    let (s, _) = self.zone.period(t)?;
                    self.zone.date_of(s)?.year()
                };
                Some((
                    year.to_string(),
                    year.to_string(),
                    OrderKey::Num(f64::from(year)),
                ))
            }
            FieldType::Number | FieldType::Duration | FieldType::Rating => {
                let x = num?;
                match (def.buckets, self.auto) {
                    (Some(Buckets::Fixed(list)), _) => fixed_bucket(list, x),
                    (Some(Buckets::Decade), _) => {
                        let d = (x / 10.0).floor() * 10.0;
                        Some((fmt_num(d), format!("{}s", fmt_num(d)), OrderKey::Num(d)))
                    }
                    (Some(Buckets::WholePoint), _) => {
                        let p = x.floor();
                        Some((fmt_num(p), fmt_num(p), OrderKey::Num(p)))
                    }
                    (None, Some(a)) => Some(a.bucket(x)),
                    (None, None) => Some((fmt_num(x), fmt_num(x), OrderKey::Num(x))),
                }
            }
            _ => label_of(def, self.names, v),
        }
    }

    fn group(&self, rows: Vec<(String, SqlValue)>) -> Grouped {
        let field = &self.def.id;
        let mut known: HashMap<String, (OrderKey, Group)> = HashMap::new();
        let mut none = Group {
            id: format!("{field}!none"),
            title: NO_VALUE.to_string(),
            value: String::new(),
            unknown: true,
            keys: Vec::new(),
        };
        for (key, v) in rows {
            match self.of(&v) {
                Some((value, title, order)) => {
                    let g = known.entry(value.clone()).or_insert_with(|| {
                        (
                            order,
                            Group {
                                id: format!("{field}:{value}"),
                                title,
                                value,
                                unknown: false,
                                keys: Vec::new(),
                            },
                        )
                    });
                    if g.1.keys.last() != Some(&key) {
                        g.1.keys.push(key);
                    }
                }
                None => {
                    if none.keys.last() != Some(&key) {
                        none.keys.push(key);
                    }
                }
            }
        }
        // a game whose member rows all failed to name a group, and that has another group, is not in
        // "No value" twice; a set game with no member is in "No value" once
        let mut ordered: Vec<(OrderKey, Group)> = known.into_values().collect();
        ordered.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| natural_cmp(&a.1.title, &b.1.title))
        });
        let mut groups: Vec<Group> = ordered.into_iter().map(|(_, g)| g).collect();
        if groups.len() > MAX_GROUPS {
            let rest = groups.split_off(MAX_GROUPS);
            let mut more = Group {
                id: format!("{field}!more"),
                title: MORE.to_string(),
                value: String::new(),
                unknown: false,
                keys: Vec::new(),
            };
            let mut seen = std::collections::HashSet::new();
            for g in rest {
                for k in g.keys {
                    if seen.insert(k.clone()) {
                        more.keys.push(k);
                    }
                }
            }
            groups.push(more);
        }
        if !none.keys.is_empty() {
            groups.push(none);
        }
        let mut seen = std::collections::HashSet::new();
        let keys = groups
            .iter()
            .flat_map(|g| g.keys.iter())
            .filter(|k| seen.insert((*k).clone()))
            .cloned()
            .collect();
        Grouped {
            field: field.clone(),
            ranges: self.def.ty.is_numeric(),
            groups,
            keys,
            more: false,
        }
    }
}

fn fixed_bucket(list: &[Bucket], x: f64) -> Option<(String, String, OrderKey)> {
    list.iter().enumerate().find_map(|(i, b)| {
        let above = b.lo.is_none_or(|lo| x >= lo);
        let below = b.hi.is_none_or(|hi| x < hi);
        (above && below).then(|| {
            (
                format!(
                    "{}..{}",
                    b.lo.map(fmt_num).unwrap_or_default(),
                    b.hi.map(fmt_num).unwrap_or_default()
                ),
                b.title.to_string(),
                OrderKey::Rank(i as i64),
            )
        })
    })
}
