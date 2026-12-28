//! The Details page and the rule engine pick the same value (spec 5.4; ext.md X-15, X-17).
//!
//! `lco_ext::merge::merge_field` ranks what the Details page shows; `lco_rules::value::best_value`
//! is the Rust twin of `t_field_best`, which rules, facets, groups and badges use. `lco-ext` must
//! not depend on `lco-rules`, so the two orders are written twice; this test (M4 ext merge) holds
//! them to the same answer on every combination of override, priority (listed or not), `as_of`
//! and `fetched_at` for three sources.

use lco_base::SourcePriority;
use lco_ext::merge::{Candidate, FieldValue, merge_field};
use lco_rules::value::{FieldRow, best_value};
use serde_json::json;

/// `None`: the source is not in `t_source_prio` (an extension that is off); the host hands the
/// Details page 0 for it (X-15) and `best_value` counts it at 0.
const PRIOS: [Option<i64>; 4] = [None, Some(0), Some(20), Some(50)];
const AS_OF: [Option<i64>; 3] = [None, Some(100), Some(200)];
const FETCHED: [i64; 2] = [1000, 2000];

#[derive(Clone, Copy)]
struct Row {
    prio: Option<i64>,
    as_of: Option<i64>,
    fetched: i64,
}

fn all_rows() -> Vec<Row> {
    let mut v = Vec::new();
    for prio in PRIOS {
        for as_of in AS_OF {
            for fetched in FETCHED {
                v.push(Row {
                    prio,
                    as_of,
                    fetched,
                });
            }
        }
    }
    v
}

/// The winning source of each side for one combination. `user` is the index of the row that
/// is the user's own value (`override = 1`, source `user`), if any.
fn winners(rows: &[Row; 3], user: Option<usize>) -> (String, String) {
    let name = |i: usize| -> String {
        if user == Some(i) {
            "user".into()
        } else {
            // not in name order of the index, so the last tie-break is exercised both ways
            ["ext.b", "ext.c", "ext.a"][i].into()
        }
    };
    let cands: Vec<Candidate> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| Candidate {
            source: name(i),
            priority: r.prio.unwrap_or(0),
            value: FieldValue {
                value: json!(format!("v{i}")),
                as_of: r.as_of,
                ..Default::default()
            },
            kind: "text".into(),
            user: user == Some(i),
            stale: false,
            fetched_at: Some(r.fetched),
        })
        .collect();
    let details = merge_field("core.genre", &cands)
        .expect("three known values")
        .source;

    let stored: Vec<FieldRow> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| FieldRow {
            source: name(i),
            v_text: Some(format!("v{i}")),
            v_num: None,
            is_override: user == Some(i),
            as_of: r.as_of,
            fetched_at: r.fetched,
        })
        .collect();
    let prio: Vec<SourcePriority> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            r.prio.map(|p| SourcePriority {
                source: name(i),
                priority: p,
            })
        })
        .collect();
    let rules = best_value(&stored, &prio)
        .expect("three rows")
        .source
        .clone();
    (details, rules)
}

#[test]
fn details_ranking_matches_lco_rules_best_value() {
    let all = all_rows();
    let mut checked = 0usize;
    let mut decided_by = [0usize; 5]; // override, priority, as_of, fetched_at, source name
    for a in &all {
        for b in &all {
            for c in &all {
                let rows = [*a, *b, *c];
                for user in [None, Some(0), Some(2)] {
                    let (details, rules) = winners(&rows, user);
                    assert_eq!(
                        details,
                        rules,
                        "the Details page and the rules disagree: rows (priority, as_of, fetched_at) \
                         {:?}, user row {user:?}",
                        rows.map(|r| (r.prio, r.as_of, r.fetched))
                    );
                    checked += 1;
                    // count which key decided, so the test proves it reached every tie-break
                    let top = rows.iter().map(|r| r.prio.unwrap_or(0)).max().unwrap();
                    let at_top: Vec<&Row> =
                        rows.iter().filter(|r| r.prio.unwrap_or(0) == top).collect();
                    let newest = at_top.iter().map(|r| r.as_of).max().unwrap();
                    let at_newest: Vec<&&Row> =
                        at_top.iter().filter(|r| r.as_of == newest).collect();
                    let latest = at_newest.iter().map(|r| r.fetched).max().unwrap();
                    let k = if user.is_some() {
                        0
                    } else if at_top.len() == 1 {
                        1
                    } else if at_newest.len() == 1 {
                        2
                    } else if at_newest.iter().filter(|r| r.fetched == latest).count() == 1 {
                        3
                    } else {
                        4
                    };
                    decided_by[k] += 1;
                }
            }
        }
    }
    assert_eq!(checked, 24 * 24 * 24 * 3);
    assert!(
        decided_by.iter().all(|&n| n > 0),
        "every key of the order decided some case: {decided_by:?}"
    );
}
