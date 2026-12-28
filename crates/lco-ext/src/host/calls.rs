//! Calling an extension, and the calls an extension makes into the host.

use super::*;

impl ExtHost {
    pub(super) fn default_timeout(m: &Manifest, method: &str) -> Duration {
        let l = &m.limits;
        Duration::from_secs(if method == "library.list" {
            l.library()
        } else if method.starts_with("event.") {
            l.event()
        } else {
            l.request()
        })
    }

    /// Call a method the extension implements. Starts it if needed. Timeouts, crashes and the
    /// backoff are handled here, so callers only see a result or a [`CallError`].
    pub fn call(
        &self,
        id: &str,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, CallError> {
        let mut purposeful = false;
        let r = self.call_inner(id, method, params.clone(), timeout, cancel, &mut purposeful);
        // The process was stopped on purpose (idle stop, disable and enable) between choosing it
        // and sending: that is not a crash. Ask once more on a fresh process, except for calls
        // that do something (a second `actions.invoke` could run an action twice).
        if purposeful
            && matches!(r, Err(CallError::Crashed(_)))
            && !matches!(
                method,
                "actions.invoke" | "settings.invoke" | "mods.open" | "mods.act" | "mods.install"
            )
        {
            let mut again = false;
            return self.call_inner(id, method, params, timeout, cancel, &mut again);
        }
        r
    }

    fn call_inner(
        &self,
        id: &str,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
        cancel: Option<&AtomicBool>,
        purposeful: &mut bool,
    ) -> Result<Value, CallError> {
        let e = self.ext(id).ok_or(CallError::UnknownExtension)?;
        let r = self.ensure_running(&e)?;
        let m = e
            .manifest()
            .ok_or_else(|| CallError::NotEnabled("invalid".into()))?;
        let lifecycle = matches!(method, "shutdown");
        if !lifecycle
            && (!r.caps.contains(method) || e.disabled_caps.lock().unwrap().contains(method))
        {
            return Err(CallError::NoCapability(method.to_string()));
        }
        let timeout = timeout.unwrap_or_else(|| Self::default_timeout(&m, method));
        // waiting for a slot is not the extension's fault: no failure is counted for it, and a
        // cancelled request never takes a slot or reaches the process
        let sem = if method.starts_with("event.") {
            &r.sem_fg
        } else if method.starts_with("actions.")
            || method.starts_with("settings.")
            || matches!(method, "mods.open" | "mods.list" | "mods.act" | "mods.install")
        {
            &r.sem_ui
        } else {
            &r.sem
        };
        let rpc = &r.proc.rpc;
        match sem.acquire_cancellable(timeout, cancel, &|id| rpc.is_owed(id)) {
            Ok(()) => {}
            Err(true) => return Err(CallError::Cancelled),
            Err(false) => return Err(CallError::Busy),
        }
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            sem.release();
            return Err(CallError::Cancelled);
        }
        *r.inflight.lock().unwrap() += 1;
        // the request timer starts here, at the send
        let sent = Instant::now();
        r.activity.touch();
        let mut rid = 0;
        let res = rpc.call_with_id(method, params, timeout, cancel, &mut rid);
        *r.inflight.lock().unwrap() -= 1;
        if matches!(res, Err(RpcError::Timeout | RpcError::Cancelled)) && rpc.is_owed(rid) {
            // the extension may still be working on it: keep the slot until it answers
            sem.park(rid, Instant::now() + self.inner.cfg.policy.cancel_grace);
        } else {
            sem.release();
        }
        *r.last_used.lock().unwrap() = Instant::now();
        match res {
            Ok(v) => {
                *r.suspect_at.lock().unwrap() = None;
                r.busy_strikes.store(0, Ordering::SeqCst);
                let n = r.answers.fetch_add(1, Ordering::SeqCst) + 1;
                let up = r.started_at.elapsed();
                let stable_policy = &self.inner.cfg.policy;
                let stable = up >= stable_policy.stable_up
                    || (n >= STABLE_ANSWERS && up >= stable_policy.stable_min_up);
                let mut rt = e.rt.lock().unwrap();
                if stable && !rt.failures.is_empty() {
                    rt.failures.clear();
                    rt.next_start_at = None;
                    rt.last_error.clear();
                    let _ = self.db().ext_reset_failures(&e.id);
                }
                Ok(v)
            }
            Err(RpcError::Remote { code, .. })
                if code == codes::CANCELLED && r.stopping.load(Ordering::SeqCst) =>
            {
                // failed by the host's own stop: not an answer, not a crash
                *purposeful = true;
                Err(CallError::Crashed(
                    "the extension was stopped while the request was waiting".into(),
                ))
            }
            Err(RpcError::Remote {
                code,
                message,
                data,
            }) => {
                if code == codes::METHOD_NOT_FOUND && !lifecycle {
                    e.disabled_caps.lock().unwrap().insert(method.to_string());
                    e.warnings.lock().unwrap().push(format!("{method} was listed in initialize but answered \"method not found\"; it is turned off"));
                }
                // an error answer is an answer: the process is fine
                *r.suspect_at.lock().unwrap() = None;
                Err(CallError::Remote {
                    code,
                    message,
                    data,
                })
            }
            Err(RpcError::Cancelled) => Err(CallError::Cancelled),
            Err(RpcError::Timeout) => {
                // The first timeout of a stall counts as one failure. A request that was sent
                // after it and also times out is the second in a row: the process is killed.
                // Requests that were in flight together with the first one are the same stall.
                // A timeout caused by the host's own waits (-32003/-32004) never gets here:
                // those come back as answers.
                // The extension was inside a host call (exec, http, a wait for the rate limiter):
                // that time is the host's. The request is cancelled, but it is no failure.
                if r.activity.busy()
                    && r.busy_strikes.fetch_add(1, Ordering::SeqCst) + 1 < MAX_BUSY_EXCUSES
                {
                    return Err(CallError::Timeout);
                }
                r.busy_strikes.store(0, Ordering::SeqCst);
                let first = {
                    let mut s = r.suspect_at.lock().unwrap();
                    match *s {
                        Some(t) if sent > t => None,
                        Some(_) => return Err(CallError::Timeout),
                        None => {
                            *s = Some(Instant::now());
                            Some(())
                        }
                    }
                };
                if first.is_none() {
                    self.fail_running(&e, &r, "did not answer two requests in a row");
                    return Err(CallError::Crashed(
                        "did not answer two requests in a row".into(),
                    ));
                }
                let disabled = {
                    let mut rt = e.rt.lock().unwrap();
                    self.record_failure(&e, &mut rt, &format!("{method} timed out"))
                };
                if disabled {
                    // turned off: the process must not keep running
                    self.stop_ext(&e, false);
                }
                Err(CallError::Timeout)
            }
            Err(RpcError::Closed(reason)) => {
                *purposeful = r.activity.purposeful.load(Ordering::SeqCst);
                // the death handler counts it; wait briefly so the caller sees a consistent state
                Err(CallError::Crashed(self.inner.redactor.scrub(&reason)))
            }
        }
    }
}
