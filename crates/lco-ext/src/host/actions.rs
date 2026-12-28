//! Actions an extension offers, and their answers.

use super::*;

impl ExtHost {
    /// Menu entries of a group for one game: core and extension actions from the one registry,
    /// plus the actions extensions add at run time (`actions.list`) for cached-capable running ones.
    pub fn actions_for(
        &self,
        group: &str,
        game: &GameRef,
        fields: Vec<String>,
    ) -> Vec<ActionEntry> {
        let ctx = ActionCtx::of(game, fields);
        self.inner.actions.read().unwrap().list(group, &ctx)
    }

    /// Actions that depend on the game, asked of extensions that implement `actions.list` (cached 60 s per game).
    pub fn dynamic_actions(&self, game: &GameRef) -> Vec<ActionEntry> {
        self.dynamic_actions_checked(game).0
    }

    /// Does any enabled extension answer `actions.list`? (Then the app asks when a game is
    /// selected, whether or not a metadata source exists.)
    pub fn has_dynamic_actions(&self) -> bool {
        let exts: Vec<Arc<Ext>> = self.inner.exts.read().unwrap().values().cloned().collect();
        exts.iter().any(|e| {
            e.manifest()
                .is_some_and(|m| m.has_kind("actions") && m.run.is_some())
                && !Self::lacks(e, "actions.list")
                && self.gate(e).is_ok()
        })
    }

    /// Did this extension say (at its last start) that it does not implement `method`, or answer
    /// it with "method not found"? Then it is not asked again, and not started to be asked,
    /// until its folder changes (r24-HX-10).
    fn lacks(e: &Ext, method: &str) -> bool {
        e.caps_seen
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|c| !c.contains(method))
            || e.disabled_caps.lock().unwrap().contains(method)
    }

    /// The actions of `actions.list` and whether every asked extension answered (an answer, a
    /// fresh cache entry or a stale one). A failed ask must not be remembered as "no actions".
    pub fn dynamic_actions_checked(&self, game: &GameRef) -> (Vec<ActionEntry>, bool) {
        self.dynamic_actions_cancellable(game, None)
    }

    /// [`ExtHost::dynamic_actions_checked`] with the asking job's cancel token (r24-HX-10): when
    /// the selection moves on, the ask in flight is cancelled (`$/cancel`) and the worker is free
    /// at once instead of waiting for the request timeout; nothing is asked after that. An
    /// extension without `actions.list` counts as answered with no actions (it is not "failed",
    /// and it is not started again to be asked).
    pub fn dynamic_actions_cancellable(
        &self,
        game: &GameRef,
        cancel: Option<&AtomicBool>,
    ) -> (Vec<ActionEntry>, bool) {
        let mut complete = true;
        let mut out = vec![];
        let exts: Vec<Arc<Ext>> = self.inner.exts.read().unwrap().values().cloned().collect();
        for e in exts {
            if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
                return (out, false);
            }
            let Some(m) = e.manifest() else { continue };
            if !m.has_kind("actions")
                || m.run.is_none()
                || Self::lacks(&e, "actions.list")
                || self.gate(&e).is_err()
            {
                continue;
            }
            let rh = hash(&["actions.list", &game.key]);
            let v = match self
                .inner
                .cache
                .get(&e.id, 1, "actions.list", &game.key, &rh, now())
            {
                Lookup::Fresh(v) => v,
                _ => match self.call(
                    &e.id,
                    "actions.list",
                    json!({"scope": "game", "game": self.wire_game(&m, game)}),
                    None,
                    cancel,
                ) {
                    Ok(v) => {
                        self.inner.cache.put_ok(
                            &e.id,
                            1,
                            "actions.list",
                            &game.key,
                            &rh,
                            &v,
                            60,
                            now(),
                        );
                        v
                    }
                    // it does not implement actions.list: no actions, and known from now on
                    Err(CallError::NoCapability(_)) => continue,
                    Err(CallError::Cancelled) => return (out, false),
                    Err(_) => {
                        match self
                            .inner
                            .cache
                            .get(&e.id, 1, "actions.list", &game.key, &rh, now())
                        {
                            Lookup::Stale(v) => v,
                            _ => {
                                complete = false;
                                continue;
                            }
                        }
                    }
                },
            };
            for a in v
                .get("actions")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .take(40)
            {
                let (Some(aid), Some(label)) = (
                    a.get("id").and_then(|x| x.as_str()),
                    a.get("label").and_then(|_| cut(&a["label"], 60)),
                ) else {
                    continue;
                };
                // text from the extension: cleaned and bounded before the app shows it
                let aid: String = aid.chars().take(64).collect();
                out.push(ActionEntry {
                    id: format!("{}:{}", e.id, aid),
                    owner: e.id.clone(),
                    label,
                    icon: cut(&a["icon"], 32).unwrap_or_default(),
                    group: a
                        .get("group")
                        .and_then(|x| x.as_str())
                        .unwrap_or("game")
                        .into(),
                    order: 100,
                    confirm: cut(&a["confirm"], 300),
                    long_running: false,
                    enabled: a.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
                    kind: "rpc",
                });
            }
        }
        (out, complete)
    }

    /// Run an action by its full id (`core.play`, `<ext>:<action>`). Core actions are returned
    /// for the app to perform; declarative ones run in the host; `rpc` ones call the extension.
    pub fn invoke_action(
        &self,
        full_id: &str,
        game: &GameRef,
        input: Option<Value>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, CallError> {
        let found = self
            .inner
            .actions
            .read()
            .unwrap()
            .find(full_id)
            .map(|(o, d, k)| (o.to_string(), d.clone(), k));
        let (owner, def, kind) = match found {
            Some(x) => x,
            None => {
                // a run-time action of an extension: `<ext>:<id>`
                let (ext, aid) = full_id.split_once(':').ok_or(CallError::UnknownExtension)?;
                let e = self.ext(ext).ok_or(CallError::UnknownExtension)?;
                let m = e
                    .manifest()
                    .ok_or_else(|| CallError::NotEnabled("invalid".into()))?;
                return self
                    .call(
                        ext,
                        "actions.invoke",
                        json!({"action_id": aid, "game": self.wire_game(&m, game), "input": input}),
                        None,
                        cancel,
                    )
                    .map(sanitize_action_result);
            }
        };
        match kind {
            "core" => Ok(json!({"core": def.id})),
            "open_url" => {
                let url =
                    expand_url(def.open_url.as_deref().unwrap_or(""), game).ok_or_else(|| {
                        CallError::Remote {
                            code: codes::INVALID_PARAMS,
                            message: "this game does not have what the link needs".into(),
                            data: None,
                        }
                    })?;
                Ok(json!({"open_url": url}))
            }
            "command" => {
                let e = self.ext(&owner).ok_or(CallError::UnknownExtension)?;
                let (m, _) = self.gate(&e)?;
                let argv =
                    expand_command(def.command.as_deref().unwrap_or(&[]), game).map_err(|m| {
                        CallError::Remote {
                            code: codes::INVALID_PARAMS,
                            message: m,
                            data: None,
                        }
                    })?;
                let broker = self.declarative_broker(&e, &m);
                let r = broker
                    .exec(&json!({"argv": argv, "timeout_s": 60}))
                    .map_err(|(c, msg, d)| CallError::Remote {
                        code: c,
                        message: msg,
                        data: d,
                    })?;
                Ok(
                    json!({"toast": {"text": format!("{} finished (exit {})", def.label, r["code"]), "kind": if r["code"] == 0 { "ok" } else { "warn" }}, "exec": r}),
                )
            }
            _ => {
                let e = self.ext(&owner).ok_or(CallError::UnknownExtension)?;
                let m = e
                    .manifest()
                    .ok_or_else(|| CallError::NotEnabled("invalid".into()))?;
                let timeout = if def.long_running {
                    Duration::from_secs(m.limits.job())
                } else {
                    Self::default_timeout(&m, "actions.invoke")
                };
                let params =
                    json!({"action_id": def.id, "game": self.wire_game(&m, game), "input": input});
                if !def.long_running {
                    return self
                        .call(&owner, "actions.invoke", params, Some(timeout), cancel)
                        .map(sanitize_action_result);
                }
                self.call_long(&e, "actions.invoke", params, timeout, cancel)
                    .map(sanitize_action_result)
            }
        }
    }

    /// A long-running action: the job timeout is the ceiling, but a job that is silent (no
    /// progress, no host call) for `policy.long_idle` is cancelled and counts as a timeout.
    pub(super) fn call_long(
        &self,
        e: &Arc<Ext>,
        method: &str,
        params: Value,
        timeout: Duration,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, CallError> {
        let local = AtomicBool::new(false);
        let idle_hit = AtomicBool::new(false);
        let done = AtomicBool::new(false);
        let idle = self.inner.cfg.policy.long_idle;
        let started = Instant::now();
        std::thread::scope(|sc| {
            sc.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(20));
                    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                        local.store(true, Ordering::SeqCst);
                        return;
                    }
                    let act =
                        e.rt.lock()
                            .unwrap()
                            .running
                            .as_ref()
                            .map(|r| r.activity.clone());
                    if let Some(a) = act
                        && started.elapsed() >= idle
                        && a.since_last() >= idle
                        && !a.busy()
                    {
                        idle_hit.store(true, Ordering::SeqCst);
                        local.store(true, Ordering::SeqCst);
                        return;
                    }
                }
            });
            let r = self.call(&e.id, method, params, Some(timeout), Some(&local));
            done.store(true, Ordering::SeqCst);
            match r {
                Err(CallError::Cancelled) if idle_hit.load(Ordering::SeqCst) => {
                    Err(CallError::Timeout)
                }
                other => other,
            }
        })
    }

    pub(super) fn declarative_broker(&self, e: &Arc<Ext>, m: &Manifest) -> Broker {
        let p = &self.inner.cfg.paths;
        Broker {
            ext_id: e.id.clone(),
            ext_version: m.version.clone(),
            perms: m.permissions.clone(),
            cache: self.inner.cache.clone(),
            transport: self.inner.transport.clone(),
            bucket: crate::broker::TokenBucket::new(1.0, 3.0),
            gate: Default::default(),
            redactor: self.inner.redactor.clone(),
            vars: PathVars::from_env(&self.inner.cfg.known_paths),
            data_dir: p.ext_data_dir(&e.id),
            tuning: BrokerTuning {
                rate_wait: self.inner.cfg.policy.rate_wait,
            },
            app_version: self.inner.cfg.host_version.clone(),
            children: Default::default(),
            stopping: Default::default(),
            pid_dir: Some(self.inner.cfg.paths.pid_dir()),
        }
    }
}
