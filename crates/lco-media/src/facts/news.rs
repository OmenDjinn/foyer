//! What is new with a game, and how many play it, as far as it is kept. SPDX-License-Identifier: GPL-3.0-only
use super::sources::{Asker, date, now};
use crate::data::month_name;
use lco_details::news::News;
use lco_ext::cache::{Cache, Lookup};
use serde_json::{Value, json};

pub use lco_details::news::Item;

/// How many play it now.
pub fn players(asker: &Asker, cache: &Cache, id: &str) -> Option<u64> {
    let t = now();
    // a count of a while ago says nothing
    if let Lookup::Fresh(v) = cache.get("nxe.players", 1, "get", id, "", t) {
        return v["n"].as_u64();
    }
    let n: u64 = asker.ask("players", &json!(id)).ok()?;
    cache.put_ok("nxe.players", 1, "get", id, "", &json!({"n": n}), 300, t);
    Some(n)
}

/// The newest first; `network`: Steam may be asked.
pub fn news(asker: &Asker, cache: &Cache, id: &str, network: bool) -> Vec<Item> {
    let t = now();
    let read = |v: Value| serde_json::from_value::<Vec<Item>>(v).unwrap_or_default();
    let found = cache.get("nxe.news", 1, "get", id, "", t);
    let old = match found {
        Lookup::Fresh(v) => return read(v),
        Lookup::Stale(v) => read(v),
        _ => vec![],
    };
    if !network {
        return old;
    }
    let n: News = asker.ask("news", &json!(id)).unwrap_or_default();
    if n.items.is_empty() && !old.is_empty() {
        return old;
    }
    if let Some(ttl) = n.ttl_s {
        cache.put_ok("nxe.news", 1, "get", id, "", &json!(n.items), ttl, t);
    }
    n.items
}

/// 2 December, or 2 December 2025 when it was another year
pub fn day(at: i64, now: i64) -> String {
    let of = |t: i64| date(t);
    let (d, n) = (of(at), of(now));
    let m = d[5..7].parse::<u32>().unwrap_or(1);
    let s = format!("{} {}", d[8..].trim_start_matches('0'), month_name(m));
    if d[..4] == n[..4] {
        s
    } else {
        format!("{s} {}", &d[..4])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_days_are_spoken() {
        let t = 1_796_100_000; // 1 December 2026
        assert_eq!(day(t, t), "1 December");
        assert_eq!(day(1_645_744_078, t), "24 February 2022");
    }
}
