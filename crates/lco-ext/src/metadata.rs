//! The metadata service: asks every available source (built-in or extension, same trait),
//! validates what comes back, caches it, falls back to the cache when a source is down, and
//! merges. Nothing here knows whether a source is a process.

use crate::cache::{Cache, Lookup, hash};
use crate::merge::{self, Candidate, FieldValue, Merged};
use crate::registry::{
    FieldRegistry, GameRef, MetaAnswer, MetaRequest, MetadataSource, SourceError,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

mod builtin;
pub use builtin::{
    DISK_SCAN_MAX_ENTRIES, DirSize, DiskSizeSource, LutrisFacts, LutrisLookup, LutrisSource,
    dir_size, human_bytes,
};

pub const MEDIA_ROLES: &[&str] = &[
    "cover",
    "logo",
    "hero",
    "banner",
    "icon",
    "screenshot",
    "trailer",
    "snap",
    "manual",
];

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Allow calling sources. False renders from the cache only (offline).
    pub network: bool,
    pub now: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaItem {
    pub source: String,
    pub media: Value,
}

/// Per-source outcome, so the UI can say "ProtonDB: offline, showing saved value".
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SourceStatus {
    pub source: String,
    /// `fresh`, `cached`, `stale`, `not_found`, `skipped`, `needs_setup`, `error`
    pub state: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GameMeta {
    pub fields: BTreeMap<String, Merged>,
    pub media: BTreeMap<String, Vec<MediaItem>>,
    pub ids: BTreeMap<String, String>,
    pub status: Vec<SourceStatus>,
}

fn answer_to_json(a: &MetaAnswer) -> Value {
    json!({"fields": a.fields, "media": a.media, "ids": a.ids})
}

fn answer_from_json(v: &Value) -> MetaAnswer {
    MetaAnswer {
        fields: v
            .get("fields")
            .and_then(|f| serde_json::from_value(f.clone()).ok())
            .unwrap_or_default(),
        media: v
            .get("media")
            .and_then(|f| serde_json::from_value(f.clone()).ok())
            .unwrap_or_default(),
        ids: v
            .get("ids")
            .and_then(|f| serde_json::from_value(f.clone()).ok())
            .unwrap_or_default(),
        ttl_s: None,
        not_found: false,
        from_stale_http: false,
    }
}

/// A valid id name: lower case, digits and `_`, at most 32 characters.
pub fn valid_id_name(n: &str) -> bool {
    n.len() <= 32
        && n.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && n.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !matches!(n, "name" | "slug" | "exe" | "lutris_id")
}

pub const ID_VALUE_MAX: usize = 128;

/// Keep only declared fields whose value fits their kind; log what is dropped. The kind of a
/// field the registry knows is the registry's: a source cannot relabel `playtime` as text.
/// Only a field of the source's own namespace (`x.<id>.*`) may bring its own kind, and the
/// manifest's `[[field]]` already registered it.
fn sanitize(src: &dyn MetadataSource, a: &mut MetaAnswer, reg: &FieldRegistry) {
    let declared: BTreeSet<String> = src.fields().into_iter().collect();
    let roles: BTreeSet<String> = src.media_roles().into_iter().collect();
    a.fields.retain(|id, fv| {
        if !declared.contains(id) {
            tracing::warn!(source = src.id(), field = %id, "dropped a field the source did not declare");
            return false;
        }
        let kind = match reg.get(id) {
            Some(f) => {
                if fv.kind.as_deref().is_some_and(|k| k != f.kind) {
                    tracing::warn!(source = src.id(), field = %id, "ignored a kind that differs from the registry's ({})", f.kind);
                }
                f.kind.clone()
            }
            None => fv.kind.clone().unwrap_or_else(|| merge::infer_kind(&fv.value).into()),
        };
        merge::drop_blank_items(&mut fv.value);
        if merge::is_empty(&fv.value) {
            return false;
        }
        match merge::validate(&kind, fv) {
            // valid, but "no data" for its field (a duration or a size of 0, the standard
            // edition, a tier this app does not know): unknown, never shown as a value (r27-DM-2)
            Ok(()) if crate::typed::value(id, &kind, &fv.value).is_none() => {
                tracing::debug!(source = src.id(), field = %id, "a value that means no data: left unknown");
                false
            }
            Ok(()) => {
                fv.kind = Some(kind);
                true
            }
            Err(e) => {
                tracing::warn!(source = src.id(), field = %id, "dropped a field: {e}");
                false
            }
        }
    });
    let provides: BTreeSet<String> = src.provides_ids().into_iter().collect();
    a.ids.retain(|k, v| {
        let ok = valid_id_name(k)
            && provides.contains(k)
            && !v.is_empty()
            && v.len() <= ID_VALUE_MAX
            && !v.chars().any(|c| c.is_control());
        if !ok {
            tracing::warn!(source = src.id(), id = %k, "dropped an id the source may not publish");
        }
        ok
    });
    a.media.retain(|role, list| {
        if !MEDIA_ROLES.contains(&role.as_str()) || !roles.contains(role) {
            tracing::warn!(source = src.id(), role = %role, "dropped media of a role the source did not declare");
            return false;
        }
        let cap = if role == "screenshot" { 20 } else { 8 };
        list.retain(|m| {
            // `path` entries are local and `url` entries https; nothing else is looked at
            m.get("url").and_then(|u| u.as_str()).is_some_and(|u| u.starts_with("https://") && u.len() < 2000)
                || m.get("path").and_then(|u| u.as_str()).is_some_and(|p| p.starts_with('/'))
        });
        // only the keys protocol.md 8.3 names, with short text values
        for m in list.iter_mut() {
            if let Some(o) = m.as_object_mut() {
                o.retain(|k, v| {
                    MEDIA_REF_KEYS.contains(&k.as_str())
                        && v.as_str().is_none_or(|t| t.chars().count() <= 2000)
                });
            }
        }
        list.truncate(cap);
        !list.is_empty()
    });
}

/// The keys of a MediaRef (protocol.md 8.3); others are dropped.
const MEDIA_REF_KEYS: &[&str] = &[
    "url",
    "path",
    "width",
    "height",
    "mime",
    "license",
    "source_url",
    "credit",
    "kind",
];

/// The kind a value is shown and stored with: the registry's, else the one the value names,
/// else the one its shape suggests.
fn shown_kind(reg: &FieldRegistry, id: &str, v: &FieldValue) -> String {
    reg.get(id)
        .map(|f| f.kind.clone())
        .or_else(|| v.kind.clone())
        .unwrap_or_else(|| merge::infer_kind(&v.value).into())
}

/// Does the answer hold anything the host can show?
fn has_content(a: &MetaAnswer) -> bool {
    !a.fields.is_empty() || !a.media.is_empty() || !a.ids.is_empty()
}

/// The part of the cache key that depends on the ids a source matches on.
fn id_key(src: &dyn MetadataSource, known: &BTreeMap<String, String>) -> String {
    let mut names = src.match_ids();
    names.sort();
    names
        .iter()
        .filter_map(|n| known.get(n).map(|v| format!("{n}={v}")))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How long a stale row is left alone after a refresh failed or came back empty (never less
/// than 30 s, never more than 5 min; a source's own negative ttl in between).
const RETRY_MIN_S: i64 = 30;
const RETRY_MAX_S: i64 = 300;

/// The saved error text when the last refresh of this row (a stale answer, or a failure row
/// kept with no answer) failed less than the retry delay ago and the network is on (so the
/// caller would otherwise call the source again).
fn recent_failure(
    cache: &Cache,
    src: &dyn MetadataSource,
    game: &str,
    req_hash: &str,
    state: &str,
    opts: Options,
) -> Option<String> {
    if !opts.network || !matches!(state, "stale" | "fresh") {
        return None;
    }
    let (error, at) = cache.last_error(src.id(), 1, "metadata.get", game, req_hash)?;
    let (error, at) = (error?, at?);
    let wait = src.negative_ttl_s().clamp(RETRY_MIN_S, RETRY_MAX_S);
    (opts.now >= at && opts.now - at < wait).then_some(error)
}

/// Metadata of one game. `overrides` are the user's own values (`field_value` rows with
/// `override = 1`), which beat every source.
pub fn get_game(
    sources: &[Arc<dyn MetadataSource>],
    cache: &Cache,
    reg: &FieldRegistry,
    game: &GameRef,
    overrides: &[(String, FieldValue)],
    opts: Options,
    cancel: Option<&AtomicBool>,
) -> GameMeta {
    get_game_with(sources, cache, reg, game, overrides, opts, cancel, None)
}

/// How an answer handed to an [`AnswerSink`] reached the lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// The source just gave it.
    Fresh,
    /// Read from the cache and shown (as cached or stale); `fetched_at` is when the source gave
    /// it. Passed only while the network is on (the worker's lookup, never the UI thread's
    /// cache-only one) and only for a source the rule engine counts
    /// ([`MetadataSource::published_priority`]: an extension that is on, even one that needs
    /// setup; not one that is off).
    Cached { fetched_at: i64 },
}

/// Called with `(source id, answer, how it came)` for each usable answer that the lookup shows
/// (validated, each field's `kind` set to the registry's): the host keeps its values in
/// `field_value` (spec 5.4, 8.1), so rules, facets and badges see what the Details page shows.
/// A cached answer is passed too, so a write that failed (no identity row yet, a busy
/// database) or a cache filled before the writer existed (phase 3) catches up.
pub type AnswerSink<'a> = &'a dyn Fn(&str, &MetaAnswer, Came);

/// [`get_game`], telling `on_answer` about every answer it shows.
#[allow(clippy::too_many_arguments)]
pub fn get_game_with(
    sources: &[Arc<dyn MetadataSource>],
    cache: &Cache,
    reg: &FieldRegistry,
    game: &GameRef,
    overrides: &[(String, FieldValue)],
    opts: Options,
    cancel: Option<&AtomicBool>,
    on_answer: Option<AnswerSink<'_>>,
) -> GameMeta {
    let mut ordered: Vec<&Arc<dyn MetadataSource>> = sources.iter().collect();
    ordered.sort_by(|a, b| b.priority().cmp(&a.priority()).then(a.id().cmp(b.id())));
    let mut known: BTreeMap<String, String> = game.ids.clone();
    let mut cands: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    let mut media: Vec<(i64, String, MediaItem)> = vec![];
    let mut status = vec![];
    let locale = "en".to_string();

    // A source that needs an id another source finds (ProtonDB wants steam_appid, a name
    // matcher finds it) may rank above that producer. Sources that "want" nothing yet are
    // asked again after each pass that learned a new id.
    let mut pending: Vec<&Arc<dyn MetadataSource>> = ordered;
    let mut opts = opts;
    loop {
        let ids_before = known.len();
        let mut deferred: Vec<&Arc<dyn MetadataSource>> = vec![];
        for src in pending {
            // the caller moved on (a scroll cancelled the lookup): no more calls to sources,
            // what is saved still shows
            if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst)) {
                opts.network = false;
            }
            if !src.wants(game, &known) {
                deferred.push(src);
                continue;
            }
            let mut want_fields = src.fields();
            want_fields.sort();
            let req_hash = hash(&[
                "metadata.get",
                &want_fields.join(","),
                &locale,
                &id_key(src.as_ref(), &known),
            ]);
            let (lookup, fetched) =
                cache.get_aged(src.id(), 1, "metadata.get", &game.key, &req_hash, opts.now);
            let mut fetched_at = fetched;
            let mut stale = false;
            let mut state = "fresh";
            let mut message = String::new();
            let mut answer: Option<MetaAnswer> = None;
            // the answer shown is the cache's (no fresh one replaced it)
            let mut from_cache = false;
            match lookup {
                Lookup::Fresh(v) => {
                    answer = Some(answer_from_json(&v));
                    from_cache = true;
                    state = "cached";
                }
                Lookup::Absent => {
                    status.push(SourceStatus {
                        source: src.id().into(),
                        state: "not_found",
                        message: String::new(),
                    });
                    continue;
                }
                Lookup::Stale(v) => {
                    answer = Some(answer_from_json(&v));
                    from_cache = true;
                    stale = true;
                    state = "stale";
                }
                Lookup::Miss => {}
            }
            // An extension that is off, not allowed or not set up is not asked, but what it
            // saved earlier is still shown, marked stale.
            if !src.available() {
                match answer {
                    Some(_) => {
                        stale = true;
                        state = "stale";
                        message = "the extension is off; showing the saved value".into();
                    }
                    None => {
                        status.push(SourceStatus {
                            source: src.id().into(),
                            state: "skipped",
                            message: String::new(),
                        });
                        continue;
                    }
                }
            } else if let Some(err) =
                recent_failure(cache, src.as_ref(), &game.key, &req_hash, state, opts)
            {
                // asked a moment ago and it failed (or had nothing): show the saved value, do
                // not call the source on every view
                if answer.is_none() {
                    status.push(SourceStatus {
                        source: src.id().into(),
                        state: "error",
                        message: err,
                    });
                    continue;
                }
                stale = true;
                message = err;
            } else if opts.network && matches!(state, "fresh" | "stale") {
                let req = MetaRequest {
                    game: game.clone(),
                    want_fields: want_fields.clone(),
                    want_media: src.media_roles(),
                    known: known.clone(),
                    locale: locale.clone(),
                };
                match src.fetch(&req, cancel) {
                    Ok(mut a) if a.not_found => {
                        cache.put_absent(
                            src.id(),
                            1,
                            "metadata.get",
                            &game.key,
                            &req_hash,
                            src.negative_ttl_s(),
                            opts.now,
                        );
                        // a refresh that finds nothing does not erase a good older answer; the
                        // try is noted so the source is not asked again on every look
                        if answer.is_none() {
                            status.push(SourceStatus {
                                source: src.id().into(),
                                state: "not_found",
                                message: String::new(),
                            });
                            continue;
                        }
                        cache.note_error(
                            src.id(),
                            1,
                            "metadata.get",
                            &game.key,
                            &req_hash,
                            "the source has nothing for this game now",
                            opts.now,
                        );
                        a.fields.clear();
                    }
                    Ok(mut a) => {
                        sanitize(src.as_ref(), &mut a, reg);
                        if !has_content(&a) {
                            // nothing usable (an empty answer, or every value was invalid): a good
                            // saved value is kept and shown as stale; with none saved this is "not found"
                            if answer.is_some() {
                                let msg = "the source returned nothing usable".to_string();
                                cache.note_error(
                                    src.id(),
                                    1,
                                    "metadata.get",
                                    &game.key,
                                    &req_hash,
                                    &msg,
                                    opts.now,
                                );
                                message = msg;
                                stale = true;
                                state = "stale";
                            } else {
                                cache.put_absent(
                                    src.id(),
                                    1,
                                    "metadata.get",
                                    &game.key,
                                    &req_hash,
                                    src.negative_ttl_s(),
                                    opts.now,
                                );
                                status.push(SourceStatus {
                                    source: src.id().into(),
                                    state: "not_found",
                                    message: "the source returned nothing usable".into(),
                                });
                                continue;
                            }
                        } else {
                            let ttl = a.ttl_s.unwrap_or_else(|| src.ttl_s());
                            cache.put_ok(
                                src.id(),
                                1,
                                "metadata.get",
                                &game.key,
                                &req_hash,
                                &answer_to_json(&a),
                                ttl,
                                opts.now,
                            );
                            fetched_at = Some(opts.now);
                            from_cache = false;
                            if let Some(sink) = on_answer {
                                sink(src.id(), &a, Came::Fresh);
                            }
                            if a.from_stale_http {
                                // built from an old copy of a web page: show it, ask again next time
                                cache.expire_row(
                                    src.id(),
                                    1,
                                    "metadata.get",
                                    &game.key,
                                    &req_hash,
                                    opts.now,
                                );
                                stale = true;
                                state = "stale";
                                message = "built from a saved copy of the web page".into();
                            } else {
                                stale = false;
                                state = "fresh";
                            }
                            answer = Some(a);
                        }
                    }
                    Err(SourceError::NotFound) => {
                        cache.put_absent(
                            src.id(),
                            1,
                            "metadata.get",
                            &game.key,
                            &req_hash,
                            src.negative_ttl_s(),
                            opts.now,
                        );
                        if answer.is_none() {
                            status.push(SourceStatus {
                                source: src.id().into(),
                                state: "not_found",
                                message: String::new(),
                            });
                            continue;
                        }
                        cache.note_error(
                            src.id(),
                            1,
                            "metadata.get",
                            &game.key,
                            &req_hash,
                            "the source has nothing for this game now",
                            opts.now,
                        );
                    }
                    Err(SourceError::Unauthorized(h)) => {
                        // a key that was removed or rejected: what the source saved earlier
                        // still shows, marked stale, and the status says what to do
                        if answer.is_none() {
                            status.push(SourceStatus {
                                source: src.id().into(),
                                state: "needs_setup",
                                message: h,
                            });
                            continue;
                        }
                        stale = true;
                        state = "needs_setup";
                        message = h;
                    }
                    Err(SourceError::Cancelled) => {
                        // not a failure of the source: nothing is noted, and nothing more is
                        // asked for this lookup
                        opts.network = false;
                        if answer.is_none() {
                            status.push(SourceStatus {
                                source: src.id().into(),
                                state: "skipped",
                                message: "cancelled".into(),
                            });
                            continue;
                        }
                        stale = true;
                        state = "stale";
                    }
                    Err(e) => {
                        // down, rate limited, crashed, timed out: keep what we have, mark it stale
                        cache.note_error(
                            src.id(),
                            1,
                            "metadata.get",
                            &game.key,
                            &req_hash,
                            &e.to_string(),
                            opts.now,
                        );
                        message = e.to_string();
                        if answer.is_some() {
                            stale = true;
                            state = "stale";
                        } else {
                            // remembered for the retry delay, so a source that is down or rate
                            // limited is not called again on every look
                            cache.put_failed(
                                src.id(),
                                1,
                                "metadata.get",
                                &game.key,
                                &req_hash,
                                &message,
                                src.negative_ttl_s().clamp(RETRY_MIN_S, RETRY_MAX_S),
                                opts.now,
                            );
                            status.push(SourceStatus {
                                source: src.id().into(),
                                state: "error",
                                message,
                            });
                            continue;
                        }
                    }
                }
            }
            let Some(a) = answer else {
                status.push(SourceStatus {
                    source: src.id().into(),
                    state: "skipped",
                    message: "no saved value and the network is off".into(),
                });
                continue;
            };
            // The rank the rule engine gives this source's stored values: its priority in
            // `t_source_prio`, 0 when it is not listed there (an extension that is off). The
            // Details page ranks by the same number, so both pick the same value (spec 5.4).
            let listed = src.published_priority();
            let rank = listed.unwrap_or(0);
            // a saved answer that is shown is kept in step in `field_value` too, on the worker's
            // lookup only (the network on), with the kinds the candidates below get, for every
            // source whose values the rule engine counts (listed: on, even while it needs setup)
            if let (true, true, true, Some(at), Some(sink)) = (
                from_cache,
                opts.network,
                listed.is_some(),
                fetched_at,
                on_answer,
            ) {
                let mut typed = a.clone();
                for (id, v) in typed.fields.iter_mut() {
                    v.kind = Some(shown_kind(reg, id, v));
                }
                sink(src.id(), &typed, Came::Cached { fetched_at: at });
            }
            for (id, v) in &a.fields {
                let kind = shown_kind(reg, id, v);
                cands.entry(id.clone()).or_default().push(Candidate {
                    source: src.id().to_string(),
                    priority: rank,
                    value: v.clone(),
                    kind,
                    user: false,
                    stale,
                    fetched_at,
                });
            }
            for (role, list) in &a.media {
                for m in list {
                    media.push((
                        rank,
                        role.clone(),
                        MediaItem {
                            source: src.id().to_string(),
                            media: m.clone(),
                        },
                    ));
                }
            }
            // only ids this source may publish got through sanitize (cached answers were
            // sanitized when they were saved); a game's own ids are never replaced
            for (k, v) in &a.ids {
                if valid_id_name(k) && src.provides_ids().contains(k) {
                    known.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            status.push(SourceStatus {
                source: src.id().into(),
                state,
                message,
            });
        }
        if deferred.is_empty() || known.len() == ids_before {
            for src in deferred {
                status.push(SourceStatus {
                    source: src.id().into(),
                    state: "skipped",
                    message: String::new(),
                });
            }
            break;
        }
        pending = deferred;
    }
    for (id, v) in overrides {
        let kind = shown_kind(reg, id, v);
        cands.entry(id.clone()).or_default().push(Candidate {
            source: "user".into(),
            priority: i64::MAX,
            value: v.clone(),
            kind,
            user: true,
            stale: false,
            fetched_at: None,
        });
    }
    let fields = cands
        .iter()
        .filter_map(|(id, c)| merge::merge_field(id, c).map(|m| (id.clone(), m)))
        .collect();
    // media: the highest priority source's first, per role, user overrides come with phase 5
    media.sort_by_key(|(p, _, _)| std::cmp::Reverse(*p));
    let mut by_role: BTreeMap<String, Vec<MediaItem>> = BTreeMap::new();
    for (_, role, item) in media {
        by_role.entry(role).or_default().push(item);
    }
    GameMeta {
        fields,
        media: by_role,
        ids: known,
        status,
    }
}
