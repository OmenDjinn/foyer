//! The engine glue (phase 4 spec 5.4, 5.7, 5.8): what the view asks the `lco-query` thread, and
//! what is kept of its answers.
//!
//! **Two paths for one list.** With nothing organizing the view (no filter, no group-by, a sort of
//! the phase 3 cycle, not a playlist tab) the Library is the phase 3 list made in memory. As soon
//! as one of them is set, the list comes from the `lco-query` thread, one SQL query with the list
//! predicate of `lco-rules` (5.7), and the host shows the keys it answers in their order. Demo
//! data and `--fake` have no state.db file, so no engine: the phase 3 list stays.

use crate::host::{OrgHost, World};
use crate::org::{BADGE_WINDOW, Org, badge_row, org_sig};
use crate::org_rule;
use crate::query::{self, ListReq, Out, Req, ScopeReq};
use lco_api::mirror::Badge;
use lco_core::sort::SortMode;
use lco_rules::{FilterState, Sort};
use std::sync::Arc;

/// Can this run ask the query engine (a state.db file and a pga.db)?
pub fn engine_ok(h: &dyn OrgHost) -> bool {
    !h.org_ref().failed && h.can_query()
}

/// The current state as one filter state (what a preset saves, 5.8).
pub fn state(h: &dyn OrgHost) -> FilterState {
    let o = h.org_ref();
    FilterState {
        rules: org_rule::to_text(&o.filter),
        group_by: (!o.group.is_empty()).then(|| o.group.clone()),
        sort: sort(h),
    }
}

/// The sort in use, as a registry sort (the phase 3 keys map to their fields, 5.7).
pub fn sort(h: &dyn OrgHost) -> Sort {
    if let Some(s) = &h.org_ref().sort {
        return s.clone();
    }
    let p = h.plain();
    let mut s = Sort::from_key(SortMode::from_key(&p.library_sort).key())
        .unwrap_or_else(|| Sort::parse(""));
    if p.desc {
        s.desc = !s.desc;
    }
    s
}

/// Does the current view need the engine's list (6.7, 6.8, 6.10)?
pub fn active(h: &dyn OrgHost) -> bool {
    if !engine_ok(h) || !matches!(h.place().route.as_str(), "library" | "collection") {
        return false;
    }
    let o = h.org_ref();
    !org_rule::is_empty(&o.filter)
        || !o.group.is_empty()
        || o.sort.is_some()
        || playlist_of_view(h).is_some()
}

/// The smart playlist the view shows, if it is one.
pub fn playlist_of_view(h: &dyn OrgHost) -> Option<&lco_state::organize::Playlist> {
    let id = h.place().playlist_tab?;
    h.org_ref()
        .playlists
        .iter()
        .map(|(p, _)| p)
        .find(|p| p.id == id)
}

/// The list request of the view (`None` when the view is not organized).
fn list_req(h: &dyn OrgHost) -> Option<ListReq> {
    if !active(h) {
        return None;
    }
    let o = h.org_ref();
    let filter = &o.filter;
    if let Some(p) = playlist_of_view(h) {
        return Some(ListReq {
            rule: org_rule::and(&p.rules, filter),
            scope: ScopeReq::All,
            sort: o.sort.clone().unwrap_or_else(|| Sort::parse(&p.sort)),
            group: (!o.group.is_empty()).then(|| o.group.clone()),
            limit: p.limit_n,
        });
    }
    Some(ListReq {
        rule: org_rule::to_text(filter),
        scope: h.view_scope().scope,
        sort: sort(h),
        group: (!o.group.is_empty()).then(|| o.group.clone()),
        limit: None,
    })
}

/// The game keys the badges are asked for: the listed games up to [`BADGE_WINDOW`], the
/// Recently played shelf and the selected one (5.8: the visible window). A list the engine
/// orders itself is not named here: its head is `Req.badges_head` (the engine takes it from
/// the list it answers, so a new list needs no second request for its badges).
fn window(h: &dyn OrgHost, selected: Option<String>) -> Vec<String> {
    // keys read by position: no row is built for this (phase perf)
    let l = h.library_ref();
    let mut w: Vec<String> = if badges_head(h) > 0 {
        Vec::new()
    } else {
        let g = &l.games;
        (0..BADGE_WINDOW.min(g.len()))
            .filter_map(|i| g.key_at(i).map(str::to_string))
            .collect()
    };
    let r = &l.recent;
    for i in 0..r.len().min(30) {
        if let Some(k) = r.key_at(i)
            && !w.iter().any(|x| x == k)
        {
            w.push(k.to_string());
        }
    }
    if let Some(k) = selected
        && !w.contains(&k)
    {
        w.push(k);
    }
    w
}

/// `Req.badges_head`: [`BADGE_WINDOW`] when the view lists the engine's list in its order
/// (the Recently played tab keeps its own order: its window is named), else 0.
fn badges_head(h: &dyn OrgHost) -> usize {
    if !active(h) || recent_view(h) {
        return 0;
    }
    BADGE_WINDOW
}

/// The request of this moment.
pub fn make_req(h: &dyn OrgHost) -> Req {
    make_req_in(h, &h.world())
}

/// [`make_req`] with the world already made: the clock and the running keys are built once per request.
fn make_req_in(h: &dyn OrgHost, w: &World) -> Req {
    let place = h.place();
    let list = list_req(h);
    let o = h.org_ref();
    let facets = place.filter_open.then(|| match &list {
        Some(l) => (l.rule.clone(), l.scope.clone()),
        None => (org_rule::to_text(&o.filter), ScopeReq::All),
    });
    let x = h.extras();
    Req {
        seq: 0,
        data_gen: o.data_gen,
        identity_gen: w.ident_gen,
        now: w.now,
        show_hidden: h.plain().show_hidden,
        list,
        facets,
        facet_search: if place.filter_open {
            o.facet_search.clone()
        } else {
            None
        },
        fields: true,
        badges: window(h, w.selected.clone()),
        badges_head: badges_head(h),
        running: w.running.clone(),
        presets: place.filter_open,
        playlists: true,
        manage: place.route == "categories" && place.params.starts_with("organizer:"),
        rules: x.rules,
        values_of: x.values_of,
        ext: w.ext.clone(),
    }
}

/// Ask the engine for what the screen needs now, unless that was asked last. A test run
/// answers at once; the app's `lco-query` thread answers in the inbox ([`drain`]).
pub fn request(h: &mut dyn OrgHost) {
    if !engine_ok(h) {
        return;
    }
    let w = h.world();
    let req = make_req_in(h, &w);
    let sig = org_sig(&req);
    if sig == h.org().sent {
        return;
    }
    let seq = {
        let o = h.org();
        o.sent = sig;
        o.seq += 1;
        o.seq
    };
    let req = Req { seq, ..req };
    if let Some(r) = &req.rules {
        let o = h.org();
        o.rules_asked.push((seq, r.clone()));
        if o.rules_asked.len() > 8 {
            o.rules_asked.remove(0);
        }
    }
    let list_sig = req
        .list
        .as_ref()
        .map(|l| format!("{l:?}"))
        .unwrap_or_default();
    if w.inline {
        if h.org().engine.is_none() {
            let (Some(sp), Some(lp), Some(st)) =
                (w.state_path.clone(), w.pga_path.clone(), w.state.clone())
            else {
                return;
            };
            match query::Engine::open(&sp, &lp, st) {
                Ok(e) => h.org().engine = Some(e.without_budget()),
                Err(e) => {
                    engine_failed(h, &e);
                    return;
                }
            }
        }
        let out = h.org().engine.as_mut().map(|e| e.answer(&req));
        if let Some(out) = out {
            apply(h, out, list_sig);
        }
        return;
    }
    if h.org().worker.is_none() {
        let (Some(sp), Some(lp), Some(st)) = (w.state_path, w.pga_path, w.state) else {
            return;
        };
        let wake = h.wake_fn();
        let inbox = h.org().inbox.clone();
        let started = query::Worker::start(sp, lp, st, move |out: Out| {
            inbox
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push_back(out);
            wake();
        });
        match started {
            Ok(wk) => h.org().worker = Some(wk),
            Err(e) => {
                engine_failed(h, &e.to_string());
                return;
            }
        }
    }
    let o = h.org();
    o.list_sig_pending = list_sig;
    if let Some(wk) = &o.worker
        && !wk.send(req)
    {
        o.worker = None;
        o.sent.clear();
    }
}

pub fn engine_failed(h: &mut dyn OrgHost, e: &str) {
    tracing::warn!("the organizing queries are off: {e}");
    h.event(format!("query engine failed: {e}"));
    h.org().failed = true;
}

/// Take every answer of the `lco-query` thread that waits in the inbox (UI thread). A host that
/// polls calls this on its timer; one that gets a message per answer calls [`drain_one`].
pub fn drain(h: &mut dyn OrgHost) {
    while drain_one(h) {}
}

/// Take the oldest waiting answer, if there is one (UI thread). False when the inbox was empty.
pub fn drain_one(h: &mut dyn OrgHost) -> bool {
    let inbox = h.org().inbox.clone();
    let out = inbox.lock().unwrap_or_else(|p| p.into_inner()).pop_front();
    match out {
        Some(out) => {
            answered(h, out);
            true
        }
        None => false,
    }
}

/// An answer of the `lco-query` thread (UI thread): taken when it is the newest.
pub fn answered(h: &mut dyn OrgHost, out: Out) {
    if out.seq == 0 && !out.errors.is_empty() {
        // the connection could not be opened
        let e = out.errors.join("; ");
        h.org().worker = None;
        engine_failed(h, &e);
        h.rebuild();
        h.refresh_due();
        return;
    }
    if out.seq != h.org().seq {
        h.event(format!("query {} dropped: stale", out.seq));
        return;
    }
    // the second answer of a split request (the counts alone, `Req::split_counts`): kept with
    // no rebuild when no screen shows them now (p4-rv1-code-2)
    let out = match counts_quiet(h, out) {
        Some(out) => out,
        None => return,
    };
    let sig = std::mem::take(&mut h.org().list_sig_pending);
    apply(h, out, sig);
    h.rebuild();
    h.refresh_due();
}

/// An answer that holds only counts of presets or playlists (the second answer of a split
/// request) is kept here, with no rebuild, when the rows are the ones the host has (a playlist on
/// the tab strip is a row, its count is not) and no screen shows the counts now: the playlist
/// counts are on the Categories page, the preset counts in the open filter panel. `None` when it
/// was kept; else the answer goes on as any other.
fn counts_quiet(h: &mut dyn OrgHost, out: Out) -> Option<Out> {
    let only_counts = out.list.is_none()
        && out.fields.is_none()
        && out.facets.is_none()
        && out.badges.is_none()
        && out.manage.is_none()
        && out.rules.is_none()
        && out.values.is_none()
        && out.errors.is_empty()
        && (out.presets.is_some() || out.playlists.is_some());
    if !only_counts {
        return Some(out);
    }
    let place = h.place();
    let o: &Org = h.org_ref();
    let rows = |a: &[(lco_state::organize::Playlist, Option<u64>)],
                b: &[(lco_state::organize::Playlist, Option<u64>)]| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.0 == y.0)
    };
    let same_rows = out.presets.as_ref().is_none_or(|p| {
        p.len() == o.presets.len() && p.iter().zip(&o.presets).all(|(x, y)| x.0 == y.0)
    }) && out.playlists.as_ref().is_none_or(|p| {
        rows(p, &o.playlists)
            && out.playlists_missing.len() == o.playlists_missing.len()
            && out
                .playlists_missing
                .iter()
                .all(|id| o.playlists_missing.contains(id))
    });
    let unchanged = out.presets.as_ref().is_none_or(|p| *p == o.presets)
        && out.playlists.as_ref().is_none_or(|p| *p == o.playlists);
    let shown = (out.playlists.is_some() && !unchanged && place.route == "categories")
        || (out.presets.is_some() && !unchanged && place.filter_open);
    if !same_rows || shown {
        return Some(out);
    }
    let o = h.org();
    if let Some(p) = out.presets {
        o.presets = p;
    }
    if let Some(p) = out.playlists {
        o.playlists = p;
        o.playlists_read = true;
    }
    None
}

/// Keep what the engine answered.
fn apply(h: &mut dyn OrgHost, out: Out, list_sig: String) {
    for e in &out.errors {
        tracing::warn!("organizing query: {e}");
    }
    h.event(format!("query {} answered", out.seq));
    if let Some(l) = out.list {
        match l {
            Ok(l) => {
                let o = h.org();
                o.list = Some(Arc::new(l));
                o.list_error = None;
                o.list_sig = list_sig;
            }
            Err(e) => {
                // keep the previous result (5.4 step 5) and say why once
                if h.org().list_error.as_deref() != Some(&e) {
                    h.failed_toast(e.clone());
                }
                h.org().list_error = Some(e);
            }
        }
    }
    if let Some(f) = out.fields {
        h.org().fields = Some(f);
    }
    if let Some(f) = out.facets {
        h.org().facets = f;
    }
    if let Some(b) = out.badges {
        h.org().badges = Arc::new(b);
        patch_badges(h);
    }
    if let Some(p) = out.presets {
        h.org().presets = p;
    }
    if let Some(p) = out.playlists {
        let o = h.org();
        o.playlists = p;
        o.playlists_missing = out.playlists_missing.into_iter().collect();
        o.playlists_read = true;
    }
    if let Some(m) = out.manage {
        h.org().manage = m;
    }
    if out.rules.is_some() {
        let o = h.org();
        o.rules_out_for = o
            .rules_asked
            .iter()
            .find(|(s, _)| *s == out.seq)
            .map(|(_, r)| r.clone());
        o.rules_out = out.rules;
    }
    if out.values.is_some() {
        h.org().values = out.values;
        h.values_arrived();
    }
    h.org().names = out.names;
}

/// Something the engine reads changed (an organize write, a reload): ask again.
pub fn changed(h: &mut dyn OrgHost) {
    let o = h.org();
    o.data_gen += 1;
    o.sent.clear();
}

/// The Recently played tab: it keeps its own order and takes the engine's set.
pub fn recent_view(h: &dyn OrgHost) -> bool {
    if h.place().route != "library" {
        return false;
    }
    h.view_scope().recent && playlist_of_view(h).is_none()
}

/// New badges arrived: the selected game's detail takes them now; the lists take them with
/// the view the answer asks for (`answered` rebuilds), as changed rows of their diff.
fn patch_badges(h: &mut dyn OrgHost) {
    if !engine_ok(h) {
        return;
    }
    let key = h.library_ref().selected.game.key.clone();
    let b: Option<Vec<Badge>> = h
        .org_ref()
        .badges
        .get(&key)
        .map(|b| b.iter().map(badge_row).collect());
    if let Some(b) = b {
        h.library().selected.game.badges = b;
    }
}
