//! Keyed list patching (phase 4 spec 9 "Incremental model updates", 7.1 `Library.groups`).
//!
//! `ApiHost` used to patch a list by index, so one game inserted at the front rewrote every row
//! after it. Here rows are matched by a key (`Game.key`, `Section.id`): a removal is one
//! `remove`, a new row one `insert`, a changed row one `set_row_data`, one row that moved a
//! `remove` plus an `insert`, and a sort or a view change (many rows moved, or most rows
//! replaced) one `set_vec`. A list with a key twice falls back to the index patch.

use super::value::same_value;
use slint::{Model, VecModel};
use slint_interpreter::Value;
use std::collections::HashMap;

/// What one patch did to a model.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Done {
    /// Model notifications (row sets, inserts, removals; a `set_vec` counts one).
    pub writes: usize,
    /// True when the model was replaced with `set_vec` while it had rows and gets rows: every
    /// view of it builds its delegates again.
    pub reset: bool,
}

/// Patch `model` (holding the rows of `old`, in order) to the rows of `new`, matched by key.
/// `changed(o, n)` says whether old row `o` differs from new row `n` (same key);
/// `value(n)` builds new row `n`. `None` when a key is listed twice (the caller patches by index).
pub fn patch_keyed(
    model: &VecModel<Value>,
    old: &[&str],
    new: &[&str],
    changed: &mut dyn FnMut(usize, usize) -> bool,
    value: &mut dyn FnMut(usize) -> Value,
) -> Option<Done> {
    let old_pos: HashMap<&str, usize> = old.iter().enumerate().map(|(i, k)| (*k, i)).collect();
    if old_pos.len() != old.len() {
        return None;
    }
    let new_pos: HashMap<&str, usize> = new.iter().enumerate().map(|(i, k)| (*k, i)).collect();
    if new_pos.len() != new.len() {
        return None;
    }
    let kept_old: Vec<&str> = old
        .iter()
        .copied()
        .filter(|k| new_pos.contains_key(k))
        .collect();
    let kept_new: Vec<&str> = new
        .iter()
        .copied()
        .filter(|k| old_pos.contains_key(k))
        .collect();
    let removed = old.len() - kept_old.len();
    let inserted = new.len() - kept_new.len();
    // the order of the rows both lists hold: the same, one row moved, or reordered (a sort)
    let moved = if kept_old == kept_new {
        Some(None)
    } else {
        one_move(&kept_old, &kept_new).map(Some)
    };
    let ops = removed + inserted + if matches!(moved, Some(Some(_))) { 2 } else { 0 };
    let replace = moved.is_none() || (ops > 2 && ops * 2 > old.len().max(new.len()));
    if replace {
        model.set_vec((0..new.len()).map(&mut *value).collect::<Vec<_>>());
        return Some(Done {
            writes: 1,
            reset: !old.is_empty() && !new.is_empty(),
        });
    }
    let mut writes = 0;
    for i in (0..old.len()).rev() {
        if !new_pos.contains_key(old[i]) {
            model.remove(i);
            writes += 1;
        }
    }
    if let Some(Some((from, to))) = moved {
        let row = model.row_data(from).unwrap_or_default();
        model.remove(from);
        model.insert(to, row);
        writes += 2;
    }
    // the model now holds `kept_new` in order; new rows go in where they belong
    for (j, k) in new.iter().enumerate() {
        match old_pos.get(k) {
            Some(&o) => {
                if changed(o, j) {
                    model.set_row_data(j, value(j));
                    writes += 1;
                }
            }
            None => {
                model.insert(j, value(j));
                writes += 1;
            }
        }
    }
    Some(Done {
        writes,
        reset: false,
    })
}

/// `b` is `a` with one row moved: `(from, to)` in `a`'s indices, else `None`.
/// Both hold the same keys and differ.
fn one_move(a: &[&str], b: &[&str]) -> Option<(usize, usize)> {
    let lo = (0..a.len()).find(|&i| a[i] != b[i])?;
    let hi = (0..a.len()).rev().find(|&i| a[i] != b[i])?;
    if b[hi] == a[lo] && a[lo + 1..=hi] == b[lo..hi] {
        return Some((lo, hi));
    }
    if b[lo] == a[hi] && a[lo..hi] == b[lo + 1..=hi] {
        return Some((hi, lo));
    }
    None
}

/// The index patch of h3 (rows compared position by position): an unchanged list notifies
/// nothing, a changed row redraws only that row. `changed(i)` compares row `i` of both lists.
pub fn patch_index(
    model: &VecModel<Value>,
    new_len: usize,
    changed: &mut dyn FnMut(usize) -> bool,
    value: &mut dyn FnMut(usize) -> Value,
) -> Done {
    let old = model.row_count();
    let common = old.min(new_len);
    let mut writes = 0;
    for i in 0..common {
        if changed(i) {
            model.set_row_data(i, value(i));
            writes += 1;
        }
    }
    for _ in new_len..old {
        model.remove(model.row_count() - 1);
        writes += 1;
    }
    for i in common..new_len {
        model.push(value(i));
        writes += 1;
    }
    Done {
        writes,
        reset: false,
    }
}

/// The index patch for rows that are only values: row `i` changed when it differs from the
/// model's row `i`.
pub fn patch_values(model: &VecModel<Value>, vals: Vec<Value>) -> Done {
    let n = vals.len();
    let mut cmp = |i: usize| model.row_data(i).is_none_or(|o| !same_value(&o, &vals[i]));
    let changed: Vec<bool> = (0..n.min(model.row_count())).map(&mut cmp).collect();
    patch_index(model, n, &mut |i| changed[i], &mut |i| vals[i].clone())
}

#[cfg(test)]
#[path = "keyed_tests.rs"]
mod tests;
