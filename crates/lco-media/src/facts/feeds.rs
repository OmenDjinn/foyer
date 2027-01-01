//! What the press writes about a game Steam has no news of, as far as it is kept. SPDX-License-Identifier: GPL-3.0-only
use super::news::Item;
use super::sources::{Asker, now};
use lco_details::news::News;
use lco_details::papers::slug;
use lco_ext::cache::{Cache, Lookup};
use serde_json::{Value, json};

pub use lco_details::papers::outside;

const NS: &str = "nxe.press";

/// Only what was kept.
pub fn kept(cache: &Cache, name: &str) -> Vec<Item> {
    match cache.get(NS, 1, "get", &slug(name), "", now()) {
        Lookup::Fresh(v) | Lookup::Stale(v) => serde_json::from_value(v).unwrap_or_default(),
        _ => vec![],
    }
}

/// What the papers write of a game, the newest first. `tell` gets what is there before the slow one is asked.
pub fn news(
    asker: &Asker,
    cache: &Cache,
    name: &str,
    stop: &dyn Fn() -> bool,
    tell: &dyn Fn(Vec<Item>),
) -> Vec<Item> {
    let t = now();
    let id = slug(name);
    if id.is_empty() {
        return vec![];
    }
    let of = |v: Value| serde_json::from_value::<Vec<Item>>(v).unwrap_or_default();
    let old = match cache.get(NS, 1, "get", &id, "", t) {
        Lookup::Fresh(v) => return of(v),
        Lookup::Stale(v) => of(v),
        _ => vec![],
    };
    let got = asker.ask_while::<News>("papers", &json!(name), stop, &|v| tell(of(v)));
    let n = got.unwrap_or_default();
    match n.ttl_s {
        Some(ttl) => {
            cache.put_ok(NS, 1, "get", &id, "", &json!(n.items), ttl, t);
            n.items
        }
        None if n.items.is_empty() => old,
        None => n.items,
    }
}
