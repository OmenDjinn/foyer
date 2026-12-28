//! Media an extension provides, achievements and panels.

use super::*;

impl ExtHost {
    /// Fetch one MediaRef of a game's metadata (`media` of [`ExtHost::game_metadata`]): download
    /// through the extension's network list or read a local file inside its `fs_read` folders,
    /// check it, store it by hash, and remember it in `cache.db`. Run it on a worker thread: it
    /// decodes images. A failure is remembered as an error and never replaces a good file; nothing
    /// is shown that could not be decoded.
    pub fn fetch_media(
        &self,
        ext_id: &str,
        game_key: &str,
        role: &str,
        ordinal: i64,
        media_ref: &Value,
    ) -> Result<media::MediaFile, String> {
        let e = self.ext(ext_id).ok_or("unknown extension")?;
        let (m, _) = self.gate(&e).map_err(|e| e.to_string())?;
        if !metadata::MEDIA_ROLES.contains(&role) {
            return Err(format!("{role} is not a media role"));
        }
        let (target, local) =
            media::ref_target(media_ref).ok_or("the media reference has no url or path")?;
        let result = if local {
            media::read_local(
                &PathVars::from_env(&self.inner.cfg.known_paths),
                &m.permissions.fs_read,
                target,
                role,
            )
        } else {
            let broker = self.declarative_broker(&e, &m);
            broker
                .download(target, media::max_bytes(role), Duration::from_secs(60))
                .map_err(|(c, msg, _)| format!("{msg} ({c})"))
        };
        let t = now();
        let stored = result.and_then(|bytes| {
            media::store(
                &self.inner.cfg.paths.media_dir(),
                &self.inner.cache,
                role,
                &bytes,
                t,
            )
        });
        match &stored {
            Ok(f) => {
                self.inner.cache.media_ref_put(
                    game_key,
                    role,
                    ordinal,
                    ext_id,
                    target,
                    Some(&f.sha256),
                    "ok",
                    t,
                );
                // one extension may not fill the disk: its least recently used files go first
                self.inner.cache.evict_media_of(
                    ext_id,
                    &self.inner.cfg.paths.media_dir(),
                    self.inner.cfg.media_ext_max_bytes,
                    Some(&f.sha256),
                );
                // and the folder as a whole stays under its cap between two housekeeping runs
                let total_max = self.inner.cfg.media_total_max_bytes;
                if self.inner.cache.media_total_bytes() > total_max {
                    self.inner.cache.prune_media_keeping(
                        &self.inner.cfg.paths.media_dir(),
                        total_max,
                        Some(&f.sha256),
                    );
                }
            }
            Err(_) => self
                .inner
                .cache
                .media_ref_put(game_key, role, ordinal, ext_id, target, None, "error", t),
        }
        stored
    }

    /// Saved media of a game: `(role, ordinal, source, file)` for the ones that were fetched and
    /// decoded; others are simply absent (the theme draws its own placeholder).
    pub fn saved_media(&self, game_key: &str) -> Vec<(String, i64, String, std::path::PathBuf)> {
        let dir = self.inner.cfg.paths.media_dir();
        let refs: Vec<_> = self
            .inner
            .cache
            .media_refs(game_key)
            .into_iter()
            .filter(|(_, _, _, sha, status)| status == "ok" && sha.is_some())
            .collect();
        // one lock hold for the "last used" marks
        let shas: Vec<&str> = refs.iter().filter_map(|r| r.3.as_deref()).collect();
        self.inner.cache.media_touch_many(&shas, now());
        refs.iter()
            .filter_map(|(role, ord, src, sha, _)| {
                let p = crate::cache::find_file(&dir, sha.as_deref()?)?;
                Some((role.clone(), *ord, src.clone(), p))
            })
            .collect()
    }

    // ---- achievements and panels ---------------------------------------------------------------

    /// `achievements.get` with cache and offline behaviour. The bool is "stale".
    pub fn achievements(
        &self,
        ext_id: &str,
        game: &GameRef,
        network: bool,
    ) -> Result<(Value, bool), CallError> {
        let (v, stale) =
            self.cached_call(ext_id, "achievements.get", game, json!({}), network, 3600)?;
        if v.get("state").and_then(|s| s.as_str()) == Some("value")
            && let Some(sum) = v.get("summary")
            && let (Some(u), Some(t)) = (
                sum.get("unlocked").and_then(|x| x.as_i64()),
                sum.get("total").and_then(|x| x.as_i64()),
            )
        {
            // one summary per game: another extension's summary replaces it only when that
            // extension ranks higher in the user's source order (else the first one stays)
            let order = self.source_order();
            let rank = |id: &str| order.iter().position(|s| s == id).unwrap_or(usize::MAX);
            // the summary row needs an identity; ignore when the game is not known to state.db yet
            let _ = self.with_state(|s| {
                let held: Option<String> = s
                    .conn
                    .query_row(
                        "SELECT source FROM achievement_summary WHERE game_key=?1",
                        [&game.key],
                        |r| r.get(0),
                    )
                    .ok();
                if let Some(h) = held
                    && h != ext_id
                    && rank(ext_id) >= rank(&h)
                {
                    tracing::info!(
                        game = %game.key,
                        kept = %h,
                        ignored = ext_id,
                        "two extensions have achievements for this game; the summary of the higher ranked one stays"
                    );
                    return Ok(0);
                }
                s.conn.execute(
                    "INSERT INTO achievement_summary (game_key, unlocked, total, last_unlock_at, source, fetched_at) VALUES (?1,?2,?3,?4,?5,?6)
                     ON CONFLICT(game_key) DO UPDATE SET unlocked=?2, total=?3, last_unlock_at=?4, source=?5, fetched_at=?6",
                    rusqlite::params![game.key, u, t, sum.get("last_unlock_at").and_then(|x| x.as_i64()), ext_id, now()],
                )
            });
        }
        Ok((v, stale))
    }

    /// `panels.get`, rows validated (at most 40, known kinds only).
    pub fn panel(
        &self,
        ext_id: &str,
        panel_id: &str,
        game: &GameRef,
        network: bool,
    ) -> Result<(Value, bool), CallError> {
        let (mut v, stale) = self.cached_call(
            ext_id,
            "panels.get",
            game,
            json!({"panel_id": panel_id}),
            network,
            600,
        )?;
        const KINDS: &[&str] = &[
            "text", "kv", "bar", "image", "chip", "heading", "divider", "link", "button",
        ];
        if let Some(rows) = v.get_mut("rows").and_then(|r| r.as_array_mut()) {
            rows.retain(|r| {
                r.get("kind")
                    .and_then(|k| k.as_str())
                    .is_some_and(|k| KINDS.contains(&k))
            });
            rows.truncate(40);
            // 1.2: the rows reach the screen as they are: plain text only, bounded, a colour only as #rrggbb
            for r in rows.iter_mut() {
                clean_row(r);
            }
        }
        if let Some(t) = v
            .get("title")
            .and_then(|t| t.as_str())
            .map(|t| plain_text(t, 100))
        {
            v["title"] = json!(t);
        }
        Ok((v, stale))
    }

    fn cached_call(
        &self,
        ext_id: &str,
        method: &str,
        game: &GameRef,
        extra: Value,
        network: bool,
        default_ttl: i64,
    ) -> Result<(Value, bool), CallError> {
        let e = self.ext(ext_id).ok_or(CallError::UnknownExtension)?;
        let m = e
            .manifest()
            .ok_or_else(|| CallError::NotEnabled("invalid".into()))?;
        let rh = hash(&[method, &extra.to_string(), &self.inner.cfg.locale]);
        let looked = self
            .inner
            .cache
            .get(ext_id, 1, method, &game.key, &rh, now());
        match (&looked, network) {
            (Lookup::Fresh(v), _) => return Ok((v.clone(), false)),
            (Lookup::Stale(v), false) => return Ok((v.clone(), true)),
            (_, false) => {
                return Err(CallError::Start(
                    "no saved value and the network is off".into(),
                ));
            }
            _ => {}
        }
        let mut params = json!({"game": self.wire_game(&m, game)});
        if let (Some(p), Some(x)) = (params.as_object_mut(), extra.as_object()) {
            p.extend(x.clone());
        }
        match self.call(ext_id, method, params, None, None) {
            Ok(v) => {
                let ttl = v
                    .get("ttl_s")
                    .and_then(|t| t.as_i64())
                    .unwrap_or(default_ttl);
                self.inner
                    .cache
                    .put_ok(ext_id, 1, method, &game.key, &rh, &v, ttl, now());
                Ok((v, false))
            }
            Err(err_) => match looked {
                Lookup::Stale(v) => Ok((v, true)),
                _ => Err(err_),
            },
        }
    }
}

// ---- 1.2: the Mods slot ---------------------------------------------------------------------------

impl ExtHost {
    /// Lets every saved answer of one extension about one game go past its time (`mods.summary`, `panels.get`, the
    /// rest), so the next call asks the extension again: a row was pressed, the manager was opened, or the extension
    /// said the game changed (`host.mods.update`). The old value stays on hand should the extension not answer.
    pub fn forget_game(&self, ext_id: &str, game_key: &str) {
        self.inner.cache.refresh_game(game_key, &[ext_id], now());
    }
}

impl ExtHost {
    /// The enabled extensions of kind "mods", in the list's order (the first to answer fills a game's slot).
    pub fn mods_extensions(&self) -> Vec<ExtInfo> {
        self.list()
            .into_iter()
            .filter(|i| i.enabled && i.kinds.iter().any(|k| k == "mods"))
            .collect()
    }

    /// `mods.summary` (kind mods, protocol 1.2), cached 120 s per game unless the answer says `ttl_s`, and cleaned
    /// ([`mods_summary_clean`]).
    pub fn mods_summary(
        &self,
        ext_id: &str,
        game: &GameRef,
        network: bool,
    ) -> Result<(Value, bool), CallError> {
        let (v, stale) = self.cached_call(ext_id, "mods.summary", game, json!({}), network, 120)?;
        Ok((mods_summary_clean(&v), stale))
    }

    /// `mods.open` (kind mods, protocol 1.2): what the extension wants done, cleaned like an action's result
    /// (toast, dialog, open_url, refresh, job), plus `panel`: the id of its page to open: one of the manifest's
    /// `[[panel]]` entries (an id it did not declare is dropped).
    pub fn mods_open(&self, ext_id: &str, game: &GameRef) -> Result<Value, CallError> {
        let e = self.ext(ext_id).ok_or(CallError::UnknownExtension)?;
        let m = e
            .manifest()
            .ok_or_else(|| CallError::NotEnabled("invalid".into()))?;
        let v = self.call(
            ext_id,
            "mods.open",
            json!({"game": self.wire_game(&m, game)}),
            None,
            None,
        )?;
        let panel = v
            .get("panel")
            .and_then(|p| p.as_str())
            .filter(|p| panel_id_ok(p) && m.panels.iter().any(|d| d.id == *p))
            .map(String::from);
        // 1.3: the list of mods, from the extension that manages this game
        let list = v.get("list").and_then(|l| l.as_bool()) == Some(true)
            && self.mods_manager(game).as_deref() == Some(ext_id);
        let mut out = sanitize_action_result(v);
        if let (Some(o), Some(p)) = (out.as_object_mut(), panel) {
            o.insert("panel".into(), json!(p));
        }
        if let (Some(o), true) = (out.as_object_mut(), list) {
            o.insert("list".into(), json!(true));
        }
        Ok(out)
    }
}

/// One row of a panel as the app may show it: `id` at most 64 characters, `label` 100, `text` 300, `icon` 40, `color`
/// only `#rrggbb`, `num` and `max` finite, `enabled` a bool.
fn clean_row(r: &mut Value) {
    let Some(o) = r.as_object_mut() else {
        return;
    };
    for (k, most) in [("id", 64), ("label", 100), ("text", 300), ("icon", 40)] {
        if let Some(s) = o
            .get(k)
            .and_then(|x| x.as_str())
            .map(|x| plain_text(x, most))
        {
            o.insert(k.into(), json!(s));
        } else {
            o.remove(k);
        }
    }
    let color_ok = o.get("color").and_then(|c| c.as_str()).is_some_and(|c| {
        c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
    });
    if !color_ok {
        o.remove("color");
    }
    for k in ["num", "max"] {
        match o.get(k).and_then(|n| n.as_f64()) {
            Some(n) if n.is_finite() => {}
            _ => {
                o.remove(k);
            }
        }
    }
    if !o.get("enabled").is_some_and(|e| e.is_boolean()) {
        o.remove("enabled");
    }
}

/// A `mods.summary` answer (or a `host.mods.update`) as the slot may show it: `state` one of "none" | "ready" |
/// "count" (anything else is "none"), `text` plain and at most 40 characters, `detail` plain and at most 120,
/// `count` a whole number (0 when missing or odd). Every key is present in the result.
pub fn mods_summary_clean(v: &Value) -> Value {
    let plain = |k: &str, most: usize| -> String {
        plain_text(v.get(k).and_then(|x| x.as_str()).unwrap_or(""), most)
            .trim()
            .to_string()
    };
    let state = match v.get("state").and_then(|s| s.as_str()) {
        Some(s @ ("none" | "ready" | "count")) => s,
        _ => "none",
    };
    let mut text = plain("text", 40);
    if text.is_empty() && state == "ready" {
        // the slot shows a word even when the extension gave none
        text = "Ready".into();
    }
    json!({
        "state": state,
        "text": text,
        "detail": plain("detail", 120),
        "count": v.get("count").and_then(|c| c.as_u64()).unwrap_or(0),
    })
}

/// A panel id as the manifest schema spells it: `^[a-z][a-z0-9-]{0,40}$`.
fn panel_id_ok(p: &str) -> bool {
    (1..=41).contains(&p.len())
        && p.as_bytes()[0].is_ascii_lowercase()
        && p.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
