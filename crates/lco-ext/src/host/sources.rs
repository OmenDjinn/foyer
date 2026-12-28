//! Library sources: the extensions that bring games in.

use super::*;

impl ExtHost {
    /// Ask a library source for its games. Complete scans update `library_record` and the game
    /// identities; a failed or partial scan changes nothing (the saved records stay). An empty
    /// complete list while records are saved counts as a failed scan: a source that could not
    /// read its data must say so with an error, and an empty answer never marks every game missing.
    pub fn library_refresh(&self, ext_id: &str, refresh: &str) -> Result<usize, CallError> {
        let e = self.ext(ext_id).ok_or(CallError::UnknownExtension)?;
        let m = e
            .manifest()
            .ok_or_else(|| CallError::NotEnabled("invalid".into()))?;
        let source = m
            .library
            .as_ref()
            .map(|l| l.source_id.clone())
            .ok_or_else(|| CallError::NoCapability("library.list".into()))?;
        if RESERVED_SOURCES.contains(&source.as_str()) {
            return Err(CallError::Remote {
                code: codes::INVALID_PARAMS,
                message: format!("library source id \"{source}\" is reserved for the app"),
                data: None,
            });
        }
        let remote = |message: String| CallError::Remote {
            code: codes::INTERNAL,
            message,
            data: None,
        };
        let mut cursor: Option<String> = None;
        let mut records: Vec<Value> = vec![];
        let mut bytes = 0usize;
        let mut seen_ids: HashSet<String> = HashSet::new();
        for _ in 0..LIBRARY_MAX_PAGES {
            let v = self.call(
                ext_id,
                "library.list",
                json!({"cursor": cursor, "refresh": refresh}),
                None,
                None,
            )?;
            // "could not read my source" is an error, not an empty list
            if let Some(msg) = v.get("error").and_then(|x| x.as_str()) {
                return Err(remote(format!(
                    "the source could not be read: {}",
                    self.inner
                        .redactor
                        .scrub(msg)
                        .chars()
                        .take(200)
                        .collect::<String>()
                )));
            }
            let games = v
                .get("games")
                .and_then(|g| g.as_array())
                .cloned()
                .unwrap_or_default();
            for g in games.into_iter().take(LIBRARY_PAGE_RECORDS) {
                let id = g.get("id").and_then(|x| x.as_str()).unwrap_or("");
                let title = g.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let size = g.to_string().len();
                if id.is_empty() || id.len() > 200 || title.is_empty() || size > 64 * 1024 {
                    tracing::warn!(
                        ext = ext_id,
                        "dropped a library record without id or title, or over 64 KiB"
                    );
                    continue;
                }
                if seen_ids.insert(id.to_string()) {
                    bytes += size;
                    if records.len() >= LIBRARY_MAX_RECORDS || bytes > LIBRARY_MAX_BYTES {
                        return Err(remote(format!(
                            "the library is larger than {LIBRARY_MAX_RECORDS} games or {} MiB; nothing was saved",
                            LIBRARY_MAX_BYTES >> 20
                        )));
                    }
                    records.push(g);
                }
            }
            let next = v
                .get("next_cursor")
                .and_then(|c| c.as_str())
                .map(String::from);
            // complete is what the extension says, or follows from there being no next page
            let complete = v
                .get("complete")
                .and_then(|c| c.as_bool())
                .unwrap_or(next.is_none());
            if complete && next.is_some() {
                return Err(remote(
                    "library.list said complete = true and also gave next_cursor".into(),
                ));
            }
            if complete {
                // an empty list while games are saved is taken for a failed read, unless the
                // extension says it looked and the source really has none (`verified_empty`)
                let verified_empty = v
                    .get("verified_empty")
                    .and_then(|c| c.as_bool())
                    .unwrap_or(false);
                if records.is_empty() && !verified_empty && self.library_saved_count(&source) > 0 {
                    return Err(remote(
                        "library.list returned no games although games are saved; treated as a failed scan, nothing changed (an extension that knows the source is empty answers verified_empty = true)".into(),
                    ));
                }
                self.store_library(&source, &records)
                    .map_err(|m| remote(format!("the games could not be saved: {m}")))?;
                return Ok(records.len());
            }
            cursor = next;
            if cursor.is_none() {
                return Err(remote("library.list ended without complete = true".into()));
            }
        }
        Err(remote("library.list returned too many pages".into()))
    }

    /// The user's order of library sources (the Settings "reorder" screen), saved in `state.db`.
    /// Source ids not in the list come after it.
    pub fn source_order(&self) -> Vec<String> {
        self.with_state(|s| s.kv_get("ext.source_order").ok().flatten())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn set_source_order(&self, order: &[String]) -> Result<(), String> {
        if order.len() > 64 || order.iter().any(|s| s.is_empty() || s.len() > 64) {
            return Err("the source list is too long or has an empty or long name".into());
        }
        let text = serde_json::to_string(order).map_err(|e| e.to_string())?;
        self.with_state(|s| s.kv_set("ext.source_order", &text))
            .map_err(|e| e.to_string())
    }

    fn library_saved_count(&self, source: &str) -> i64 {
        self.with_state(|s| s.library_record_count(source).unwrap_or(0))
    }

    /// Write a complete scan. The state lock is taken one step at a time: the identity
    /// plan (a read), the identity changes and the records in chunks of 500 rows (one short
    /// transaction each), then the missing marks. So the UI thread waits for one short step.
    #[doc(hidden)]
    pub fn store_library(&self, source: &str, records: &[Value]) -> Result<(), String> {
        let t = now();
        let rows: Vec<lco_state::identity::SourceRow> = records
            .iter()
            .map(|g| lco_state::identity::SourceRow {
                source_id: g["id"].as_str().unwrap_or("").to_string(),
                fingerprint: lco_state::identity::record_fingerprint(
                    g["id"].as_str().unwrap_or(""),
                ),
                slug: String::new(),
                name: g["title"].as_str().unwrap_or("").to_string(),
                detail: String::new(),
                uninstalled: false,
            })
            .collect();
        let mut failed: Option<String> = None;
        // read and plan under the lock (a read), then write the identity changes in chunks
        let plan = {
            let st = self.db();
            lco_state::identity::scan_plan(&st, source, &rows, true)
        };
        let keys = match plan {
            Ok(p) if !p.skipped => {
                // ids that move are parked first, for the whole plan, so a swap that straddles
                // two chunks cannot hit the unique index
                let mut ok = lco_state::identity::park_moving(&self.db(), &p.ops)
                    .map_err(|e| failed = Some(e.to_string()))
                    .is_ok();
                for ops in p.ops.chunks(STORE_CHUNK) {
                    if !ok {
                        break;
                    }
                    if let Err(e) = lco_state::identity::apply_ops(&self.db(), source, ops, t) {
                        failed = Some(e.to_string());
                        ok = false;
                    }
                    store_pause();
                }
                // keys of a plan that was not written would point at identities that do not exist
                if ok { p.keys } else { Default::default() }
            }
            Ok(p) => p.keys,
            Err(e) => {
                failed = Some(e.to_string());
                Default::default()
            }
        };
        for chunk in records.chunks(STORE_CHUNK) {
            let rows: Vec<(String, Option<String>, String)> = chunk
                .iter()
                .map(|g| {
                    let id = g["id"].as_str().unwrap_or("");
                    (id.to_string(), keys.get(id).cloned(), g.to_string())
                })
                .collect();
            if let Err(e) = self
                .inner
                .state
                .lock()
                .unwrap()
                .upsert_library_records(source, &rows, t)
            {
                return Err(e.to_string());
            }
            store_pause();
        }
        let ids: Vec<String> = records
            .iter()
            .filter_map(|g| g["id"].as_str().map(String::from))
            .collect();
        let st = self.db();
        st.library_records_scan_done(source, &ids)
            .map_err(|e| e.to_string())?;
        // saved records of games that stay missing do not pile up without limit
        let _ = st.library_records_trim(source, (LIBRARY_MAX_RECORDS * 2) as i64);
        match failed {
            Some(e) => Err(format!("the game identities could not be saved: {e}")),
            None => Ok(()),
        }
    }

    /// The saved games of a library source (offline-safe). `missing` after two scans without it.
    pub fn library_games(&self, source: &str) -> Vec<(String, Value, bool)> {
        self.with_state(|s| {
            s.library_records(source)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|r| {
                    Some((
                        r.game_key.unwrap_or_default(),
                        serde_json::from_str(&r.record).ok()?,
                        r.missing_scans >= 2,
                    ))
                })
                .collect()
        })
    }
}
