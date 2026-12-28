//! What an extension may call: the host methods served to one running process.

use super::*;

pub(super) struct Services {
    pub(super) inner: Weak<Inner>,
    pub(super) ext_id: String,
    pub(super) manifest: Manifest,
    pub(super) broker: Arc<Broker>,
    pub(super) activity: Arc<Activity>,
    /// This extension has a prompt open or waiting (one at a time per extension).
    pub(super) prompt_open: AtomicBool,
    /// 5 toasts, then one per 2 s
    pub(super) toast_bucket: Mutex<Bucket>,
    /// the closing "done" progress notices have a bucket of their own (they used to bypass
    /// every limit)
    pub(super) done_bucket: Mutex<Bucket>,
    pub(super) invalidate_bucket: Mutex<Bucket>,
    pub(super) progress_bucket: Mutex<Bucket>,
    pub(super) log_bucket: Mutex<Bucket>,
    /// 1.2: `host.nexus.*`, one call a second with a burst of 4 (the console's key and the site's budget are shared)
    pub(super) nexus_bucket: Mutex<Bucket>,
    /// 1.2: `host.downloads.add`, one every five seconds with a burst of 3 (each is a file on the user's disk and a toast)
    pub(super) downloads_bucket: Mutex<Bucket>,
}

/// Toasts one extension may show: a burst of 5, then one every 2 s.
pub const TOAST_BURST: f64 = 5.0;
pub const TOAST_RATE_PER_S: f64 = 0.5;

impl Services {
    /// `host.ui.prompt`: one open or waiting prompt per extension, at most `MAX_PROMPTS_WAITING`
    /// in all, one dialog at a time. A prompt whose extension stops while it waits is dropped
    /// without being shown; one that is open is cancelled through the bridge.
    fn prompt(&self, host: &ExtHost, params: &Value) -> Value {
        let cancelled = || json!({"cancelled": true});
        let Some(ui) = host.inner.cfg.ui.clone() else {
            return cancelled();
        };
        if self.prompt_open.swap(true, Ordering::SeqCst) {
            return cancelled(); // this extension already has one
        }
        struct Release<'a>(&'a Services, &'a AtomicUsize);
        impl Drop for Release<'_> {
            fn drop(&mut self) {
                self.0.prompt_open.store(false, Ordering::SeqCst);
                self.1.fetch_sub(1, Ordering::SeqCst);
            }
        }
        if host.inner.prompts_waiting.fetch_add(1, Ordering::SeqCst) >= MAX_PROMPTS_WAITING {
            host.inner.prompts_waiting.fetch_sub(1, Ordering::SeqCst);
            self.prompt_open.store(false, Ordering::SeqCst);
            return cancelled();
        }
        let _release = Release(self, &host.inner.prompts_waiting);
        let limit = host.inner.cfg.policy.prompt_timeout;
        let start = Instant::now();
        // wait for our turn
        let _turn = loop {
            if self.activity.stopped.load(Ordering::SeqCst)
                || host.inner.shutting_down.load(Ordering::SeqCst)
            {
                return cancelled();
            }
            if let Ok(g) = host.inner.prompt_lock.try_lock() {
                break g;
            }
            if start.elapsed() >= limit {
                return cancelled();
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let Some(p) = sanitize_prompt(params, &self.manifest.name) else {
            return cancelled();
        };
        let id = self.ext_id.clone();
        let ui2 = ui.clone();
        std::thread::spawn(move || {
            let _ = tx.send(ui2.prompt(&id, &p));
        });
        let end = start.max(Instant::now()) + limit;
        loop {
            match rx.recv_timeout(Duration::from_millis(25)) {
                Ok(v) => return v.unwrap_or_else(cancelled),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return cancelled(),
                Err(_) => {}
            }
            if self.activity.stopped.load(Ordering::SeqCst) || Instant::now() >= end {
                ui.cancel(&self.ext_id);
                return cancelled();
            }
        }
    }

    fn host(&self) -> Option<ExtHost> {
        self.inner.upgrade().map(|inner| ExtHost { inner })
    }

    /// 1.2: the console's bridge, or the error every such call answers without one.
    fn work(&self, host: &ExtHost) -> Result<Arc<dyn WorkBridge>, RpcErr> {
        host.inner.cfg.work.clone().ok_or_else(|| {
            err(
                codes::UNAVAILABLE,
                "this console has no download queue, Nexus Mods or Mods slot for extensions",
            )
        })
    }
}

/// 1.2: a bridge's refusal as the extension is told.
fn work_err(e: WorkError) -> RpcErr {
    match e {
        WorkError::Invalid(m) => err(codes::INVALID_PARAMS, m),
        WorkError::Unavailable(m) => err(codes::UNAVAILABLE, m),
        WorkError::Denied(m) => err(codes::PERMISSION_DENIED, m),
        WorkError::RateLimited(after, m) => (
            codes::RATE_LIMITED,
            m,
            after.map(|s| json!({"retry_after_s": s})),
        ),
    }
}

/// A host name that is the machine itself or a private network: the console's download engine never fetches those for
/// an extension (its RPC and the home network are behind them).
fn private_host(host: &str) -> bool {
    let host = host.trim_matches(|c| c == '[' || c == ']');
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host == "0.0.0.0"
    {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(a)) => {
            a.is_loopback()
                || a.is_private()
                || a.is_link_local()
                || a.is_unspecified()
                || a.is_broadcast()
                || a.octets()[0] == 100 && (64..128).contains(&a.octets()[1])
        }
        Ok(std::net::IpAddr::V6(a)) => {
            a.is_loopback()
                || a.is_unspecified()
                || (a.segments()[0] & 0xfe00) == 0xfc00
                || (a.segments()[0] & 0xffc0) == 0xfe80
                || a.to_ipv4_mapped().is_some_and(|v4| {
                    v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
                })
        }
        Err(_) => false,
    }
}

fn str_param<'a>(p: &'a Value, k: &str) -> Result<&'a str, RpcErr> {
    p.get(k)
        .and_then(|v| v.as_str())
        .ok_or_else(|| err(codes::INVALID_PARAMS, format!("{k} is required")))
}

impl Incoming for Services {
    fn request(&self, method: &str, params: Value) -> Result<Value, RpcErr> {
        self.handle(method, params, &|| false)
    }
    fn request_cx(
        &self,
        method: &str,
        params: Value,
        cx: &crate::rpc::CancelView,
    ) -> Result<Value, RpcErr> {
        // `ctx`: the id of the host's request this call works for (protocol.md section 4)
        let ctx = params.get("ctx").and_then(|c| c.as_i64());
        self.handle(method, params, &|| {
            ctx.is_some_and(|id| cx.is_cancelled(id))
        })
    }
    fn notification(&self, method: &str, params: Value) {
        self.notify(method, params)
    }
}

impl Services {
    fn handle(
        &self,
        method: &str,
        params: Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Value, RpcErr> {
        let _busy = ActivityGuard::new(&self.activity);
        let host = self
            .host()
            .ok_or_else(|| err(codes::INTERNAL, "the host is shutting down"))?;
        match method {
            "host.http" => self.broker.http_cx(&params, cancelled),
            "host.exec" => self.broker.exec_cx(&params, cancelled),
            "host.paths" => {
                // folder names of the user's installs are only for extensions that say they read files
                if self.manifest.permissions.fs_read.is_empty() {
                    return Err(err(
                        codes::PERMISSION_DENIED,
                        "host.paths needs at least one fs_read entry in the manifest",
                    ));
                }
                let names: Vec<String> = params
                    .get("names")
                    .and_then(|n| n.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(paths_result(&host.inner.cfg.known_paths, &names))
            }
            "host.secret.get" => {
                let name = str_param(&params, "name")?;
                if !self
                    .manifest
                    .settings
                    .iter()
                    .any(|s| s.key == name && s.ty == "secret")
                {
                    return Err(err(
                        codes::PERMISSION_DENIED,
                        format!("{name} is not a secret setting of this extension"),
                    ));
                }
                let v = host
                    .secret_store()
                    .get_unless(&host.secret_ns(&self.ext_id), name, cancelled)
                    .map_err(|e| err(codes::UNAVAILABLE, e.to_string()))?;
                if let Some(v) = &v {
                    host.inner.redactor.add(v);
                }
                Ok(json!({"value": v}))
            }
            "host.cache.get" => {
                let key = str_param(&params, "key")?;
                Ok(
                    json!({"value": host.inner.cache.private_get(&self.ext_id, key, now()).and_then(|s| serde_json::from_str::<Value>(&s).ok())}),
                )
            }
            "host.cache.set" => {
                let key = str_param(&params, "key")?;
                let value = params.get("value").cloned().unwrap_or(Value::Null);
                let text = host.inner.redactor.scrub(&value.to_string());
                host.inner
                    .cache
                    .private_set(
                        &self.ext_id,
                        key,
                        &text,
                        params.get("ttl_s").and_then(|t| t.as_i64()),
                        now(),
                    )
                    .map_err(|m| err(codes::INVALID_PARAMS, m))?;
                Ok(json!({}))
            }
            "host.cache.delete" => {
                host.inner
                    .cache
                    .private_delete(&self.ext_id, str_param(&params, "key")?);
                Ok(json!({}))
            }
            "host.state.get" => {
                let key = str_param(&params, "key")?;
                let v = host
                    .with_state(|s| s.ext_kv_get(&self.ext_id, key))
                    .map_err(|e| err(codes::INTERNAL, e.to_string()))?;
                Ok(json!({"value": v.and_then(|s| serde_json::from_str::<Value>(&s).ok())}))
            }
            "host.state.set" => {
                let key = str_param(&params, "key")?;
                let value = params.get("value").cloned().unwrap_or(Value::Null);
                let text = host.inner.redactor.scrub(&value.to_string());
                host.with_state(|s| s.ext_kv_set(&self.ext_id, key, &text))
                    .map_err(|e| err(codes::INVALID_PARAMS, e.to_string()))?;
                Ok(json!({}))
            }
            // 1.2: the console's own work, through its bridge (protocol.md 6)
            "host.downloads.add" | "host.downloads.list" | "host.downloads.cancel" => {
                if !self.manifest.permissions.downloads {
                    return Err(err(
                        codes::PERMISSION_DENIED,
                        "host.downloads.* needs `downloads = true` under [permissions]",
                    ));
                }
                if method == "host.downloads.add" {
                    if !self.downloads_bucket.lock().unwrap().take() {
                        return Err(err(
                            codes::RATE_LIMITED,
                            "host.downloads.add: a burst of 3, then one every 5 s",
                        ));
                    }
                    // the address: https, a host of the extension's own network list (the rule of host.http), no user
                    // name, never the machine itself or a private network (the console's engine would fetch it)
                    let url = str_param(&params, "url")?;
                    let parsed = url::Url::parse(url)
                        .map_err(|_| err(codes::INVALID_PARAMS, "url: not an address"))?;
                    let host_name = parsed.host_str().unwrap_or("").to_ascii_lowercase();
                    if parsed.scheme() != "https" || host_name.is_empty() {
                        return Err(err(codes::INVALID_PARAMS, "url: an https address"));
                    }
                    if !parsed.username().is_empty() || parsed.password().is_some() {
                        return Err(err(
                            codes::INVALID_PARAMS,
                            "url: no user name in the address",
                        ));
                    }
                    if private_host(&host_name) {
                        return Err(err(
                            codes::PERMISSION_DENIED,
                            "url: not this machine or a private network",
                        ));
                    }
                    if !crate::broker::host_allowed(&self.manifest.permissions.network, &host_name)
                    {
                        return Err(err(
                            codes::PERMISSION_DENIED,
                            format!("url: {host_name} is not in this extension's network list"),
                        ));
                    }
                }
                let work = self.work(&host)?;
                let r = match method {
                    "host.downloads.add" => work.downloads_add(&self.ext_id, &params),
                    "host.downloads.list" => work.downloads_list(&self.ext_id),
                    _ => work.downloads_cancel(&self.ext_id, str_param(&params, "url")?),
                };
                r.map_err(work_err)
            }
            m if m.starts_with("host.nexus.") => {
                let what = &m["host.nexus.".len()..];
                if !matches!(what, "search" | "mod" | "files" | "link" | "game_of") {
                    return Err(err(
                        codes::METHOD_NOT_FOUND,
                        format!("method not found: {method}"),
                    ));
                }
                if !self.manifest.permissions.nexus {
                    return Err(err(
                        codes::PERMISSION_DENIED,
                        "host.nexus.* needs `nexus = true` under [permissions]",
                    ));
                }
                if !self.nexus_bucket.lock().unwrap().take() {
                    return Err(err(
                        codes::RATE_LIMITED,
                        "host.nexus.*: one call a second (a burst of 4)",
                    ));
                }
                let work = self.work(&host)?;
                work.nexus(&self.ext_id, what, &params).map_err(work_err)
            }
            "host.mods.update" => {
                if !self.manifest.has_kind("mods") {
                    return Err(err(
                        codes::PERMISSION_DENIED,
                        "host.mods.update is for an extension of kind \"mods\"",
                    ));
                }
                let work = self.work(&host)?;
                work.mods_update(&self.ext_id, &params).map_err(work_err)
            }
            "host.ui.prompt" => {
                // no dialog to show it in: say so (not `cancelled`, which means the user said no)
                if host.inner.cfg.ui.is_none() {
                    return Err(err(
                        codes::UNAVAILABLE,
                        "the console has no prompt dialog yet",
                    ));
                }
                Ok(self.prompt(&host, &params))
            }
            _ => Err(err(
                codes::METHOD_NOT_FOUND,
                format!("method not found: {method}"),
            )),
        }
    }

    fn notify(&self, method: &str, params: Value) {
        let Some(host) = self.host() else { return };
        let red = &host.inner.redactor;
        self.activity.touch();
        let allowed = match method {
            "host.toast" => self.toast_bucket.lock().unwrap().take(),
            "host.progress" => {
                // a "done" notice may use its own bucket when the progress one is empty, so
                // that the end of a job is rarely lost but cannot be sent without limit
                self.progress_bucket.lock().unwrap().take()
                    || (params.get("done").and_then(|d| d.as_bool()) == Some(true)
                        && self.done_bucket.lock().unwrap().take())
            }
            "host.library.invalidate" => self.invalidate_bucket.lock().unwrap().take(),
            "host.log" => self.log_bucket.lock().unwrap().take(),
            _ => true,
        };
        if !allowed {
            return;
        }
        match method {
            "host.toast" => {
                let level = params
                    .get("kind")
                    .and_then(|k| k.as_str())
                    .filter(|k| ["info", "ok", "warn", "error"].contains(k))
                    .unwrap_or("info");
                host.push_event(HostEvent::Toast {
                    ext: self.ext_id.clone(),
                    text: red.scrub(
                        &cut(params.get("text").unwrap_or(&Value::Null), 300).unwrap_or_default(),
                    ),
                    level: level.into(),
                });
            }
            "host.log" => {
                let level = params
                    .get("level")
                    .and_then(|l| l.as_str())
                    .unwrap_or("info");
                let mut text = red.scrub(params.get("text").and_then(|t| t.as_str()).unwrap_or(""));
                if text.len() > 64 * 1024 {
                    let mut cut = 64 * 1024;
                    while !text.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    text.truncate(cut);
                }
                tracing::info!(ext = %self.ext_id, level, "{text}");
                if let Some(d) = host.inner.cfg.paths.log_file(&self.ext_id).parent() {
                    crate::supervisor::private_dir(d);
                }
                let logp = host.inner.cfg.paths.log_file(&self.ext_id);
                crate::supervisor::rotate_if_big(&logp);
                use std::os::unix::fs::OpenOptionsExt;
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .mode(0o600)
                    .open(&logp)
                {
                    use std::io::Write;
                    let _ = writeln!(f, "[{level}] {text}");
                }
            }
            "host.progress" => {
                if let Some(work) = &host.inner.cfg.work {
                    let text = params.get("text").and_then(|t| t.as_str()).unwrap_or("");
                    work.progress(
                        &self.ext_id,
                        params
                            .get("fraction")
                            .and_then(|f| f.as_f64())
                            .filter(|f| f.is_finite())
                            .map(|f| f.clamp(0.0, 1.0)),
                        &red.scrub(&plain_text(text, 200)),
                        params.get("done").and_then(|d| d.as_bool()) == Some(true),
                    );
                }
                host.push_event(HostEvent::Progress {
                    ext: self.ext_id.clone(),
                    job: params
                        .get("job")
                        .and_then(|j| j.as_str())
                        .unwrap_or("")
                        .chars()
                        .take(80)
                        .collect(),
                    fraction: params.get("fraction").and_then(|f| f.as_f64()),
                    text: params
                        .get("text")
                        .and_then(|t| t.as_str())
                        .map(|t| red.scrub(&t.chars().take(300).collect::<String>())),
                    done: params
                        .get("done")
                        .and_then(|d| d.as_bool())
                        .unwrap_or(false),
                });
            }
            "host.library.invalidate" if self.manifest.has_kind("library") => {
                host.push_event(HostEvent::LibraryInvalidated {
                    ext: self.ext_id.clone(),
                    reason: params
                        .get("reason")
                        .and_then(|r| r.as_str())
                        .unwrap_or("")
                        .chars()
                        .take(300)
                        .collect(),
                });
            }
            _ => {} // unknown notifications are ignored (protocol.md 13)
        }
    }
}
