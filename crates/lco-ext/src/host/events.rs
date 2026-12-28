//! Reliable events to extensions, and the events the host sends to the app.

use super::*;

impl ExtHost {
    fn subscribers(&self, event: &str) -> Vec<Arc<Ext>> {
        self.inner
            .exts
            .read()
            .unwrap()
            .values()
            .filter(|e| {
                e.manifest()
                    .is_some_and(|m| m.permissions.events.iter().any(|x| x == event))
                    && e.found.lock().unwrap().report.ok()
            })
            .cloned()
            .collect()
    }

    /// Does any enabled extension subscribe to `event`?
    pub fn has_subscribers(&self, event: &str) -> bool {
        self.subscribers(event).iter().any(|e| self.gate(e).is_ok())
    }

    /// Does any enabled extension with the `launch` permission want to be asked before a launch?
    pub fn has_launch_gate(&self) -> bool {
        self.subscribers("game.starting")
            .iter()
            .any(|e| e.manifest().is_some_and(|m| m.permissions.launch) && self.gate(e).is_ok())
    }

    /// A game ended. Stored in state.db for every subscribed extension first, then delivered
    /// (starting the extension if needed). Unacknowledged events are retried at its next start.
    pub fn emit_game_stopped(&self, game: &GameRef, session: Value) {
        // playtime and last played just changed: no saved "not found" for this game, and the
        // saved values are asked again
        self.inner
            .cache
            .refresh_game(&game.key, &["lutris", "disk-size"], now());
        let payload = json!({"game": game.wire(false), "session": session}).to_string();
        for e in self.subscribers("game.stopped") {
            // An extension without consent, or that does not load, gets no row: it would read
            // this game's history when it is allowed later (r24-RE-5). One that the user only
            // switched off keeps its rows until it is switched on again (section 7).
            if let Err(CallError::NotEnabled(why)) = self.gate(&e)
                && matches!(why.as_str(), "consent" | "invalid" | "incompatible")
            {
                continue;
            }
            let _ = self.with_state(|s| s.queue_event(&e.id, "game.stopped", &payload, now()));
            let h = self.clone();
            let id = e.id.clone();
            std::thread::spawn(move || h.deliver_queued(&id));
        }
    }

    /// Deliver queued reliable events in order. An event is tried at most [`MAX_EVENT_ATTEMPTS`]
    /// times; after that it is skipped (it stays in the table until it expires) and the next
    /// one goes ahead. An answer, even an error answer, counts as handled: the extension got
    /// it. No answer (timeout, crash) stops the run until the next start.
    pub fn deliver_queued(&self, ext_id: &str) {
        let Some(e) = self.ext(ext_id) else { return };
        let _guard = e.deliver.lock().unwrap();
        loop {
            let pending = self
                .with_state(|s| s.pending_events(ext_id, now()))
                .unwrap_or_default();
            let Some(ev) = pending
                .into_iter()
                .find(|ev| ev.attempts < MAX_EVENT_ATTEMPTS)
            else {
                return;
            };
            if self.gate(&e).is_err() {
                return; // stays queued until it is enabled again or expires
            }
            let mut params: Value = serde_json::from_str(&ev.payload).unwrap_or(Value::Null);
            if let Some(o) = params.as_object_mut() {
                o.insert("event_id".into(), json!(ev.id));
            }
            let Some(m) = e.manifest() else { return };
            let timeout = Duration::from_secs(m.limits.event().max(2));
            match self.call(
                ext_id,
                &format!("event.{}", ev.event),
                params,
                Some(timeout),
                None,
            ) {
                Ok(_) | Err(CallError::Remote { .. }) => {
                    let _ = self.with_state(|s| s.event_attempt(ev.id, now()));
                    let _ = self.with_state(|s| s.event_ack(ev.id, now()));
                }
                // not tried at all (backoff, turned off, stopping): no attempt is used up
                Err(
                    CallError::Backoff { .. }
                    | CallError::NotEnabled(_)
                    | CallError::UnknownExtension
                    | CallError::Busy
                    | CallError::Cancelled,
                ) => return,
                Err(_) => {
                    let _ = self.with_state(|s| s.event_attempt(ev.id, now()));
                    return;
                }
            }
        }
    }

    /// 1.2: a download the queue fetched for an extension ended, well or not: `event.downloads.done`
    /// `{download: {url, name, state, path, total, done, error}}` to the extension that added it (`owner`) alone,
    /// when it listed the event (one that is not running is started for it). The others never hear of it.
    pub fn emit_download_done(&self, owner: &str, download: Value) {
        self.emit_to(owner, "downloads.done", json!({ "download": download }));
    }

    /// A non-reliable event to one extension, when it subscribed to it.
    pub fn emit_to(&self, ext_id: &str, event: &str, params: Value) {
        if let Some(e) = self.subscribers(event).into_iter().find(|e| e.id == ext_id) {
            self.emit_one(&e, event, &params, false);
        }
    }

    /// A non-reliable event as a notification. `game.selected` and `library.changed` only reach
    /// extensions that are already running; the others start a subscribed extension.
    pub fn emit(&self, event: &str, params: Value) {
        let lazy_only = matches!(
            event,
            "game.selected" | "library.changed" | "settings.changed" | "app.stopping"
        );
        for e in self.subscribers(event) {
            self.emit_one(&e, event, &params, lazy_only);
        }
    }

    /// One subscriber of `emit`: started for the event unless `lazy_only`; told when its capabilities name the event.
    fn emit_one(&self, e: &Arc<Ext>, event: &str, params: &Value, lazy_only: bool) {
        let running =
            e.rt.lock()
                .unwrap()
                .running
                .clone()
                .filter(|r| !r.proc.rpc.is_dead());
        if running.is_some() && self.gate(e).is_err() {
            return; // turned off (consent, crash loop): nothing reaches it any more
        }
        let r = match running {
            Some(r) => r,
            None if lazy_only || self.gate(e).is_err() => return,
            None => match self.ensure_running(e) {
                Ok(r) => r,
                Err(_) => return,
            },
        };
        if r.caps.contains(&format!("event.{event}")) {
            r.proc.rpc.notify(&format!("event.{event}"), params.clone());
        }
    }

    /// Ask extensions with the `launch` permission whether a launch may go ahead (cap 5 s in
    /// total; a timeout means go ahead). Returns the reason of the first cancel.
    pub fn emit_game_starting(&self, game: &GameRef, action_id: &str) -> Option<String> {
        // One deadline for the whole gate: starting a stopped extension, waiting for a slot and
        // the answer all come out of it. An extension that is not done in time is skipped (its
        // call is cancelled) and the launch goes ahead.
        let deadline = Instant::now() + self.inner.cfg.policy.starting_budget;
        // all of them are asked at once inside that one deadline (a slow one no longer eats the
        // time of the next); the first cancel to arrive wins (r24-HL-7)
        let (tx, rx) = std::sync::mpsc::channel();
        let mut cancels = vec![];
        let mut asked = 0usize;
        for e in self.subscribers("game.starting") {
            let Some(m) = e.manifest() else { continue };
            if !m.permissions.launch {
                continue;
            }
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let t = Duration::from_secs(m.limits.event().min(5)).min(left);
            let cancel = Arc::new(AtomicBool::new(false));
            cancels.push(cancel.clone());
            asked += 1;
            let h = self.clone();
            let tx = tx.clone();
            let params = json!({"game": game.wire(false), "action_id": action_id});
            std::thread::spawn(move || {
                let r = h.call(&e.id, "event.game.starting", params, Some(t), Some(&cancel));
                let _ = tx.send((e, r));
            });
        }
        drop(tx);
        let mut verdict = None;
        for _ in 0..asked {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let Ok((e, answer)) = rx.recv_timeout(left) else {
                break;
            };
            if let Ok(v) = answer
                && v.get("cancel").and_then(|c| c.as_bool()).unwrap_or(false)
            {
                // the text is the extension's: cleaned, one line, cut, and named after it
                let reason = cut(&v["reason"], 200)
                    .map(|r| crate::consent::clean_display(&r))
                    .filter(|r| !r.trim().is_empty())
                    .unwrap_or_else(|| "it cancelled the launch".into());
                let name = e
                    .manifest()
                    .map(|m| crate::consent::clean_display(&m.name))
                    .unwrap_or_else(|| e.id.clone());
                verdict = Some(format!("{name}: {reason}"));
                break;
            }
        }
        // the ones still working are cancelled: the launch goes ahead or is vetoed now
        for c in cancels {
            c.store(true, Ordering::SeqCst);
        }
        verdict
    }
}
