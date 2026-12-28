//! Metadata lookups through extensions, and their scheduling.

use super::*;

impl ExtHost {
    pub fn register_builtin_source(&self, s: Arc<dyn MetadataSource>) {
        self.inner.builtin.write().unwrap().push(s);
        // its priority is a row of t_source_prio
        self.rebuild_registries();
    }

    /// Every metadata source, built-in and extension, behind one trait.
    pub fn metadata_sources(&self) -> Vec<Arc<dyn MetadataSource>> {
        let mut v: Vec<Arc<dyn MetadataSource>> = self.inner.builtin.read().unwrap().clone();
        for e in self.inner.exts.read().unwrap().values() {
            if let Some(m) = e.manifest()
                && m.has_kind("metadata")
                && e.found.lock().unwrap().report.ok()
            {
                v.push(Arc::new(ProcessMetadataSource {
                    host: self.clone(),
                    ext_id: e.id.clone(),
                    m,
                }));
            }
        }
        v
    }

    /// Everything the Details view needs for one game. `network = false` renders from the cache only.
    pub fn game_metadata(
        &self,
        game: &GameRef,
        network: bool,
        cancel: Option<&AtomicBool>,
    ) -> GameMeta {
        let sources = self.metadata_sources();
        // a copy of the registry, never the lock: a source call may start the process, and a
        // start that turns the extension off rebuilds the registry (host_turns_off)
        let reg = self.registry_now();
        let rows: Vec<lco_state::store::FieldRow> = self.with_state(|s| {
            s.field_rows(&game.key)
                .unwrap_or_default()
                .into_iter()
                .filter(|r| r.override_)
                .collect()
        });
        // the user's text or number becomes a value of the field's kind (a list is split, a
        // number parsed), so it displays as typed
        let overrides: Vec<(String, FieldValue)> = rows
            .into_iter()
            .filter_map(|r| {
                let kind = reg
                    .get(&r.field)
                    .map(|f| f.kind.clone())
                    .unwrap_or_else(|| "text".into());
                let mut fv = crate::merge::coerce_override(&kind, r.v_text.as_deref(), r.v_num)?;
                fv.as_of = r.as_of;
                Some((r.field, fv))
            })
            .collect();
        let at = now();
        let store = |source: &str, a: &MetaAnswer, came: metadata::Came| {
            self.store_answer(&game.key, source, a, came, at)
        };
        metadata::get_game_with(
            &sources,
            &self.inner.cache,
            &reg,
            game,
            &overrides,
            metadata::Options { network, now: at },
            cancel,
            Some(&store),
        )
    }

    /// Keep a source's answer in `field_value` (`source` = its id), so filters, groups and
    /// badge rules run over it offline and agree with the Details page (spec 8.1, 5.4). A fresh
    /// answer replaces the source's rows for the game (fetched now). A cached answer the
    /// worker's lookup shows (`Came::Cached`) is written only when `field_value` is behind: no
    /// row of the source for the game is from that answer or a newer one. That catches up a
    /// write that failed, a game that had no identity row yet at its first look, and a cache
    /// filled before this writer existed (phase 3), and writes nothing on the looks after.
    /// The write-time kind check ([`crate::typed::field_row`]): each value must have the shape
    /// of its field's registry kind; a value of the wrong shape is not stored and one log line
    /// names the extension and the field. The rows are replaced in one transaction (the user's
    /// own values, source `user`, are never touched). A game without an identity row stores
    /// nothing yet (foreign key; a later look catches up), nor does a read-only state.db. A
    /// write that fails otherwise is logged as a warning.
    fn store_answer(
        &self,
        game_key: &str,
        source: &str,
        a: &MetaAnswer,
        came: metadata::Came,
        now: i64,
    ) {
        let (at, cached) = match came {
            metadata::Came::Fresh => (now, false),
            metadata::Came::Cached { fetched_at } => (fetched_at, true),
        };
        let mut rows = vec![];
        let mut wrong = vec![];
        for (field, fv) in &a.fields {
            let kind = fv.kind.clone().unwrap_or_else(|| "text".into());
            match crate::typed::field_row(field, &kind, source, fv, at) {
                Ok(Some(r)) => rows.push(r),
                Ok(None) => {}
                Err(why) => wrong.push((field, why)),
            }
        }
        self.with_state(|s| {
            if s.is_read_only() {
                return;
            }
            if cached {
                let in_step = s.field_rows(game_key).map(|stored| {
                    stored
                        .iter()
                        .any(|r| !r.override_ && r.source == source && r.fetched_at >= at)
                });
                if !matches!(in_step, Ok(false)) {
                    return;
                }
            }
            if !matches!(lco_state::identity::state_of(&s.conn, game_key), Ok(Some(_))) {
                tracing::debug!(
                    ext = source,
                    game = game_key,
                    "values not stored yet: the game has no identity row"
                );
                return;
            }
            // a fresh value is logged once; a cached one was logged when it came
            for (field, why) in &wrong {
                if cached {
                    tracing::debug!(ext = source, field = %field, "a saved value was not stored: {why}");
                } else {
                    tracing::warn!(ext = source, field = %field, "a value was not stored: {why}");
                }
            }
            let res = (|| -> lco_state::Result<()> {
                let tx = s.conn.unchecked_transaction()?;
                s.delete_source_fields(game_key, source)?;
                for r in &rows {
                    s.put_field(game_key, r)?;
                }
                tx.commit()?;
                Ok(())
            })();
            if let Err(e) = res {
                tracing::warn!(ext = source, game = game_key, "values not stored: {e}");
            }
        });
    }

    // ---- scheduling ------------------------------------------------------------------------

    /// The selection moved to `game`: after the dwell (600 ms) its metadata is fetched and handed
    /// to `done`. Selecting another game cancels this one (a queued job is dropped; a running
    /// request is cancelled with `$/cancel`). The returned handle cancels it too.
    pub fn select_game(
        &self,
        game: GameRef,
        network: bool,
        done: impl FnOnce(GameMeta) + Send + 'static,
    ) -> crate::scheduler::JobHandle {
        self.select_game_ticketed(game, network, move |_, meta| done(meta))
            .1
    }

    /// [`ExtHost::select_game`] with the request's [`Ticket`], taken now, when the request is
    /// issued (spec 3.7, r27-DM-11). The answer travels with it; the app applies an answer only
    /// when [`ExtHost::answer_is_current`] says so, so a late answer for another game, or an
    /// older answer for the same game, is dropped.
    pub fn select_game_ticketed(
        &self,
        game: GameRef,
        network: bool,
        done: impl FnOnce(Ticket, GameMeta) + Send + 'static,
    ) -> (Ticket, crate::scheduler::JobHandle) {
        let ticket = self.inner.answers.issue(&game.key);
        let t2 = ticket.clone();
        let h = self.clone();
        let job = self.inner.scheduler.select(move |cancel| {
            let meta = h.game_metadata(&game, network, Some(cancel));
            if !cancel.load(Ordering::SeqCst) {
                done(t2, meta);
            }
        });
        (ticket, job)
    }

    /// Is the answer of `t` still wanted, now that the app shows the game `shown_key`? Only the
    /// newest selection request, for the game shown now.
    pub fn answer_is_current(&self, t: &Ticket, shown_key: Option<&str>) -> bool {
        self.inner.answers.is_current(t, shown_key)
    }

    /// Visible rows next, background prefetch last (started a few seconds after startup by the app).
    pub fn prefetch(
        &self,
        prio: crate::scheduler::Priority,
        game: GameRef,
        done: impl FnOnce(GameMeta) + Send + 'static,
    ) -> crate::scheduler::JobHandle {
        let h = self.clone();
        self.inner.scheduler.submit(prio, move |cancel| {
            let meta = h.game_metadata(&game, true, Some(cancel));
            if !cancel.load(Ordering::SeqCst) {
                done(meta);
            }
        })
    }
}
