//! The process lifecycle of an extension: start, stop, restart, backoff, crash isolation.

use super::*;

impl ExtHost {
    pub(super) fn stop_ext(&self, e: &Arc<Ext>, graceful: bool) {
        self.stop_ext_until(e, graceful, None);
    }

    /// Stop an extension. With a `deadline` (app exit) the `shutdown` request and the wait for
    /// the exit share what is left of it instead of each getting the full `shutdown_wait`.
    fn stop_ext_until(&self, e: &Arc<Ext>, graceful: bool, deadline: Option<Instant>) {
        let r = {
            let mut rt = e.rt.lock().unwrap();
            rt.stop_epoch += 1; // a start in progress ends its new process when it finishes
            let r = rt.running.take();
            if r.is_some() {
                // published in the same lock hold that removes the process: nobody can start
                // a second group until this one is dead (ensure_running waits for 0)
                rt.stopping += 1;
            }
            r
        };
        if let Some(r) = r {
            r.stopping.store(true, Ordering::SeqCst);
            r.activity.stopped.store(true, Ordering::SeqCst);
            r.activity.purposeful.store(true, Ordering::SeqCst);
            // requests still waiting are failed with -32800 now (protocol.md section 4); the
            // callers see a stop on purpose and ask again on a fresh process where that is safe
            r.proc
                .rpc
                .fail_pending(codes::CANCELLED, "the extension is being stopped");
            if graceful && !r.proc.rpc.is_dead() {
                let wait = self.inner.cfg.policy.shutdown_wait;
                let left = || {
                    deadline
                        .map(|d| d.saturating_duration_since(Instant::now()).min(wait))
                        .unwrap_or(wait)
                };
                let _ = r.proc.rpc.call("shutdown", json!({}), left());
                r.proc.rpc.notify("exit", json!({}));
                r.proc.wait_exit(left());
            }
            r.broker.kill_children();
            r.proc.kill_group(self.inner.cfg.policy.kill_grace);
            let mut rt = e.rt.lock().unwrap();
            rt.stopping -= 1;
            e.start_cv.notify_all();
        }
    }

    /// Stop every running extension (app exit): `shutdown`, `exit`, then kill what is left.
    pub fn shutdown(&self) {
        self.inner.shutting_down.store(true, Ordering::SeqCst);
        // queued and running jobs end now; nothing can start a process from here on
        self.inner.scheduler.cancel_all();
        let deadline = Instant::now() + self.inner.cfg.policy.shutdown_wait;
        let exts: Vec<Arc<Ext>> = self.inner.exts.read().unwrap().values().cloned().collect();
        let handles: Vec<_> = exts
            .into_iter()
            .map(|e| {
                let h = self.clone();
                std::thread::spawn(move || h.stop_ext_until(&e, true, Some(deadline)))
            })
            .collect();
        for h in handles {
            let _ = h.join();
        }
        // Nothing runs from here on: give the runtime lock back, so the next host in this
        // process (a restart) or another process becomes the owner even while this one's
        // background threads still hold it alive.
        self.inner.host_lock.lock().unwrap().take();
    }

    /// Start the extension now (also used for `start = "app-start"`).
    pub fn start_ext(&self, id: &str) -> Result<(), CallError> {
        let e = self.ext(id).ok_or(CallError::UnknownExtension)?;
        self.ensure_running(&e).map(|_| ())
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.ext(id).is_some_and(|e| {
            e.rt.lock()
                .unwrap()
                .running
                .as_ref()
                .is_some_and(|r| !r.proc.rpc.is_dead())
        })
    }

    /// Does this host run the extensions? False while another process holds the runtime lock (a
    /// running `lco-ext run`, a second console): every call then answers `NotEnabled("not-owner")`
    /// and the app says so (r2b-ext-1-5). The lock is tried again every few seconds.
    pub fn is_owner(&self) -> bool {
        self.inner.owner.load(Ordering::SeqCst)
    }

    /// Take the runtime lock now when the other process has let go. Returns whether this host
    /// owns it. The sweep of process groups left by a killed host runs once the lock is ours.
    pub(super) fn try_take_lock(&self) -> bool {
        if self.is_owner() {
            return true;
        }
        let mut slot = self.inner.host_lock.lock().unwrap();
        if self.inner.shutting_down.load(Ordering::SeqCst) {
            return false;
        }
        let Some(f) = take_host_lock(&self.inner.cfg.paths.runtime_root) else {
            return false;
        };
        *slot = Some(f);
        drop(slot);
        self.inner.owner.store(true, Ordering::SeqCst);
        sweep_stale_logged(&self.inner.cfg.paths);
        self.push_event(HostEvent::ExtensionsChanged);
        true
    }

    /// Start every enabled extension whose manifest says `start = "app-start"`. Returns at once.
    pub fn start_app_start_extensions(&self) {
        for e in self
            .inner
            .exts
            .read()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<_>>()
        {
            if e.manifest()
                .and_then(|m| m.run)
                .is_some_and(|r| r.app_start())
            {
                // each on its own thread: a slow or hung start never delays the caller or
                // the other extensions
                let h = self.clone();
                std::thread::Builder::new()
                    .name("ext-app-start".into())
                    .spawn(move || {
                        let _ = h.ensure_running(&e);
                    })
                    .ok();
            }
        }
    }

    pub(super) fn gate(&self, e: &Arc<Ext>) -> Result<(Manifest, Origin), CallError> {
        let found = e.found.lock().unwrap().clone();
        if found.report.incompatible.is_some() {
            return Err(CallError::NotEnabled("incompatible".into()));
        }
        let Some(m) = found.report.manifest.clone().filter(|_| found.report.ok()) else {
            return Err(CallError::NotEnabled("invalid".into()));
        };
        let st = self
            .inner
            .state
            .lock()
            .unwrap()
            .ext_state(&e.id)
            .unwrap_or_default();
        if !st.enabled {
            let why = if st.disabled_reason.is_empty() {
                "consent".to_string()
            } else {
                st.disabled_reason
            };
            return Err(CallError::NotEnabled(why));
        }
        if !self.consent_ok(&m, found.origin, &found.dir, false) {
            return Err(CallError::NotEnabled("consent".into()));
        }
        let missing = settings::needs_setup(
            &m,
            &settings::load(&self.inner.cfg.paths.settings_file(&e.id)),
            &self.secrets_set(&e.id),
        );
        if !missing.is_empty() {
            return Err(CallError::NotEnabled("needs-setup".into()));
        }
        Ok((m, found.origin))
    }

    /// Must the process that is running stop now? Only when `enabled` is off in state.db (the
    /// CLI, the user in another console, a withdrawn consent) or the consent no longer matches
    /// the manifest (the manifest part only: no folder is read). An invalid or incompatible
    /// manifest report (a half-written file) and a missing required setting do not stop a
    /// process that is running: the next start refuses, as `gate` says (r2a-xd1-8). Reads one
    /// state.db row and no settings file.
    pub(super) fn running_must_stop(&self, e: &Arc<Ext>) -> bool {
        let (m, origin, dir) = {
            let f = e.found.lock().unwrap();
            let Some(m) = f
                .report
                .manifest
                .clone()
                .filter(|_| f.report.ok() && f.report.incompatible.is_none())
            else {
                return false;
            };
            (m, f.origin, f.dir.clone())
        };
        let st = self.db().ext_state(&e.id);
        match st {
            Ok(st) if !st.enabled => true,
            Ok(_) => !self.consent_ok(&m, origin, &dir, false),
            Err(_) => false,
        }
    }

    pub(super) fn ensure_running(&self, e: &Arc<Ext>) -> Result<Arc<Running>, CallError> {
        if self.inner.shutting_down.load(Ordering::SeqCst) {
            return Err(CallError::NotEnabled("shutting-down".into()));
        }
        // Only the host that owns the runtime folder starts extensions: a second host (the
        // lco-ext tool while the console runs, a second console) would start a second copy and
        // deliver queued events twice.
        if !self.is_owner() {
            return Err(CallError::NotEnabled("not-owner".into()));
        }
        let (cached, origin) = self.gate(e)?;
        let found_dir = e.found.lock().unwrap().dir.clone();
        // A process that just died is accounted for by its death handler (which needs the lock):
        // wait for that, so a restart cannot skip the backoff. Another thread's start is waited
        // for on the condvar, with a limit; nobody holds the lock while a process starts.
        let wait_until = Instant::now() + Duration::from_secs(3);
        let start_wait_end = Instant::now() + Duration::from_secs(cached.limits.init() + 10);
        // The cached report may be older than the files: read the manifest again and compare it
        // (and, for a user folder, the folder content) with what the user agreed to, right
        // before the program starts. That reads the disk (a big folder takes a while), so it
        // happens with the lock of the extension released (the UI thread takes it in `info`);
        // the state is checked again after it.
        let mut fresh: Option<(crate::manifest::Report, bool)> = None;
        let mut rt = loop {
            let mut rt = loop {
                let rt = e.rt.lock().unwrap();
                if rt.starting || rt.stopping > 0 {
                    let Some(left) = start_wait_end.checked_duration_since(Instant::now()) else {
                        return Err(CallError::Start("the extension is still starting".into()));
                    };
                    let _ = e
                        .start_cv
                        .wait_timeout(rt, left.min(Duration::from_millis(50)));
                    continue;
                }
                match &rt.running {
                    Some(r) if r.proc.rpc.is_dead() && Instant::now() < wait_until => {
                        drop(rt);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    _ => break rt,
                }
            };
            if let Some(r) = &rt.running {
                if !r.proc.rpc.is_dead() {
                    return Ok(r.clone());
                }
                rt.running = None;
            }
            // the death handler may just have turned it off (crash loop)
            self.gate(e)?;
            if self.inner.shutting_down.load(Ordering::SeqCst) {
                return Err(CallError::NotEnabled("shutting-down".into()));
            }
            if let Some(t) = rt.next_start_at
                && let Some(left) = t.checked_duration_since(Instant::now())
            {
                return Err(CallError::Backoff { retry_in: left });
            }
            if fresh.is_some() {
                break rt;
            }
            drop(rt);
            let report = crate::manifest::check_installed(&found_dir);
            let ok = report.ok() && report.incompatible.is_none();
            let consented = match report.manifest.as_ref().filter(|_| ok) {
                Some(fm) => self.consent_ok(fm, origin, &found_dir, true),
                None => false,
            };
            fresh = Some((report, consented));
        };
        let (fresh, consented) = fresh.unwrap();
        // A folder that cannot be read right now (half-written manifest, typo in a dev folder,
        // a read error) is not a withdrawal of consent: fail this start, keep `enabled`.
        if !(fresh.ok() && fresh.incompatible.is_none() && fresh.manifest.is_some()) {
            drop(rt);
            let why = fresh
                .errors()
                .next()
                .map(|d| crate::consent::clean_display(&d.message))
                .unwrap_or_else(|| "the manifest cannot be read".into());
            return Err(CallError::Start(format!(
                "the manifest cannot be used right now ({why}); fix it and try again"
            )));
        }
        if !consented {
            tracing::warn!(ext = %e.id, "the folder no longer matches what was allowed; not starting it");
            drop(rt);
            self.host_turns_off(&e.id, "consent");
            return Err(CallError::NotEnabled("consent".into()));
        }
        let m = fresh.manifest.clone().unwrap();
        let Some(run) = m.run.clone() else {
            return Err(CallError::NoCapability(
                "this extension has no process".into(),
            ));
        };
        rt.starting = true;
        let epoch = rt.stop_epoch;
        drop(rt);
        let generation = self.inner.generation.fetch_add(1, Ordering::SeqCst);
        let started = self.start_process(e, &m, &run, found_dir, generation);
        let mut rt = e.rt.lock().unwrap();
        rt.starting = false;
        e.start_cv.notify_all();
        let Started {
            proc,
            caps,
            activity,
            broker,
        } = match started {
            Ok(x) => x,
            Err(StartErr::Failed(reason)) => {
                self.fail_start(e, &mut rt, &reason);
                return Err(CallError::Start(reason));
            }
            Err(StartErr::Incompatible(msg)) => {
                rt.last_error = msg.clone();
                return Err(CallError::Start(msg));
            }
        };
        if rt.stop_epoch != epoch || self.inner.shutting_down.load(Ordering::SeqCst) {
            // stopped (disable, update, remove, exit) while it was starting. Counted as a stop
            // in the same lock hold, so nobody starts a second group before this one is dead;
            // its exec children go with it.
            rt.stopping += 1;
            drop(rt);
            broker.kill_children();
            proc.kill_group(self.inner.cfg.policy.kill_grace);
            let mut rt = e.rt.lock().unwrap();
            rt.stopping -= 1;
            e.start_cv.notify_all();
            return Err(CallError::NotEnabled("stopped".into()));
        }
        proc.rpc.notify("initialized", json!({}));
        // remembered after the process stops: a method it does not implement is not asked again
        *e.caps_seen.lock().unwrap() = Some(caps.clone());
        // kinds must be backed by what the extension said it implements
        {
            let mut w = e.warnings.lock().unwrap();
            w.clear();
            for (kind, method) in [
                ("metadata", "metadata.get"),
                ("library", "library.list"),
                ("achievements", "achievements.get"),
                ("panels", "panels.get"),
                ("mods", "mods.summary"),
            ] {
                if m.has_kind(kind) && !caps.contains(method) {
                    w.push(format!(
                        "kind \"{kind}\" is declared but initialize did not list {method}"
                    ));
                }
            }
        }
        let running = Arc::new(Running {
            generation,
            proc,
            caps,
            last_used: Mutex::new(Instant::now()),
            sem: Semaphore::new(run.max_concurrency()),
            sem_fg: Semaphore::new(FOREGROUND_SLOTS),
            sem_ui: Semaphore::new(UI_SLOTS),
            inflight: Mutex::new(0),
            stopping: AtomicBool::new(false),
            started_at: Instant::now(),
            answers: std::sync::atomic::AtomicUsize::new(0),
            suspect_at: Mutex::new(None),
            busy_strikes: Default::default(),
            activity,
            broker: broker.clone(),
        });
        rt.running = Some(running.clone());
        drop(rt);
        // It may have died between `initialize` and now; the death handler skipped it because it
        // was not published yet. Account for it here (fail_running does nothing when the
        // handler got there first), so a crash right after the handshake is never lost.
        if let Some(reason) = running.proc.rpc.dead_reason() {
            self.fail_running(e, &running, &reason);
            return Err(CallError::Crashed(self.inner.redactor.scrub(&reason)));
        }
        // reliable events waiting for this extension
        let h = self.clone();
        let eid = e.id.clone();
        std::thread::spawn(move || h.deliver_queued(&eid));
        Ok(running)
    }

    /// Is `url` (https) on a host this extension has already shown the user on its consent
    /// screen: a `network` entry or the host of one of its `open_url` actions?
    pub fn open_url_is_declared(&self, id: &str, url: &str) -> bool {
        let Some(host) = consent::url_host(url) else {
            return false;
        };
        let Some(m) = self.ext(id).and_then(|e| e.manifest()) else {
            return false;
        };
        m.permissions
            .network
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&host))
            || m.actions
                .iter()
                .filter_map(|a| a.open_url.as_deref())
                .filter_map(consent::url_host)
                .any(|h| h == host)
    }

    /// Does this extension hold a permission to run programs (`spawn`, or `launch`)? Free text it
    /// stores may then name a program, so the console asks before it saves such a value.
    pub fn can_run_programs(&self, id: &str) -> bool {
        self.ext(id)
            .and_then(|e| e.manifest())
            .is_some_and(|m| !m.permissions.spawn.is_empty() || m.permissions.launch)
    }

    /// The folders the host knows (`lutris_data`, `steam_root`, `game_dirs`).
    pub fn known_paths(&self) -> &HashMap<String, Vec<String>> {
        &self.inner.cfg.known_paths
    }

    /// What the sandbox shows this extension: its folder, its data and cache, the folders its
    /// permissions name. A folder that holds or lies inside the host's own data (state.db,
    /// secrets, other extensions) is never shown, whatever the manifest says.
    fn sandbox_plan(
        &self,
        m: &Manifest,
        dir: &Path,
        data_dir: &Path,
        cache_dir: &Path,
        vars: &PathVars,
    ) -> supervisor::SandboxPlan {
        let cfg = &self.inner.cfg;
        let private = [
            &cfg.paths.data_root,
            &cfg.paths.cache_root,
            &cfg.paths.config_root,
            &cfg.paths.state_root,
            &cfg.paths.runtime_root,
        ];
        let denied = sandbox_denied_roots(std::env::var_os("HOME").map(PathBuf::from).as_deref());
        let allowed = |p: &Path| {
            let p = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
            !p.as_os_str().is_empty()
                && p != Path::new("/")
                && !sandbox_special_file(&p)
                && !sandbox_path_is_denied(&p, &denied)
                && !private.iter().any(|r| {
                    let r = r.canonicalize().unwrap_or_else(|_| (*r).clone());
                    p.starts_with(&r) || r.starts_with(&p)
                })
        };
        let expand = |v: &[String]| -> Vec<PathBuf> {
            v.iter()
                .map(|s| PathBuf::from(vars.expand(s)))
                .filter(|p| p.is_absolute() && allowed(p))
                .collect()
        };
        let mut ro = expand(&m.permissions.fs_read);
        if m.permissions.game_paths {
            // the Steam games folder only, never the Steam root or the Lutris data (that goes
            // through host methods)
            if let Some(v) = cfg.known_paths.get("game_dirs") {
                ro.extend(v.iter().map(PathBuf::from).filter(|p| allowed(p)));
            }
        }
        let lutris: Vec<PathBuf> = cfg
            .known_paths
            .get("lutris_data")
            .map(|v| v.iter().map(PathBuf::from).collect())
            .unwrap_or_default();
        let mut rw_extra = without_lutris_data(expand(&m.permissions.fs_write), &lutris);
        // 1.3: the games it may change. The folder all games of the library sit in is one mount (mods are hard links
        // into the game's folder, which cannot cross mounts); the other games in it are hidden.
        let mut hide = Vec::new();
        for g in self.game_folders(m) {
            if !allowed(&g.common) {
                continue;
            }
            hide.extend(g.others());
            if !rw_extra.contains(&g.common) {
                rw_extra.push(g.common.clone());
            }
            rw_extra.extend(g.compat.filter(|c| allowed(c)));
        }
        // two games of one library: each is a neighbour of the other
        let open: Vec<PathBuf> = self
            .game_folders(m)
            .into_iter()
            .flat_map(|g| [g.dir, g.mods_dir])
            .collect();
        hide.retain(|p| !open.contains(p));
        let home_dir = std::env::var_os("HOME").map(PathBuf::from);
        let mask = sandbox_masked_folders(&lutris, home_dir.as_deref())
            .into_iter()
            .filter(|f| {
                let f = f.canonicalize().unwrap_or_else(|_| f.clone());
                ro.iter()
                    .chain(&rw_extra)
                    .any(|b| f.starts_with(b.canonicalize().unwrap_or_else(|_| b.clone())))
            })
            .collect();
        supervisor::SandboxPlan {
            dir: dir.to_path_buf(),
            rw: vec![data_dir.to_path_buf(), cache_dir.to_path_buf()],
            ro,
            rw_extra,
            hide,
            mask,
            home: std::env::var_os("HOME").map(PathBuf::from).filter(|h| {
                h.is_absolute()
                    && h.components().count() > 2
                    && !["/usr", "/tmp", "/proc", "/dev", "/etc", "/var", "/run"]
                        .iter()
                        .any(|r| h.starts_with(r))
            }),
        }
    }

    /// Spawn the process and run `initialize`. Takes no lock of the extension.
    fn start_process(
        &self,
        e: &Arc<Ext>,
        m: &Manifest,
        run: &crate::manifest::Run,
        found_dir: PathBuf,
        generation: u64,
    ) -> Result<Started, StartErr> {
        let policy = self.inner.cfg.policy.clone();
        let paths = &self.inner.cfg.paths;
        let data_dir = paths.ext_data_dir(&e.id);
        let cache_dir = paths.ext_cache_dir(&e.id);
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&cache_dir);

        let mut env = supervisor::base_env(std::env::vars());
        for (k, v) in [
            ("LCO_EXT_ID", e.id.clone()),
            ("LCO_EXT_API", "1".into()),
            ("LCO_EXT_DIR", found_dir.to_string_lossy().into_owned()),
            ("LCO_EXT_DATA_DIR", data_dir.to_string_lossy().into_owned()),
            (
                "LCO_EXT_CACHE_DIR",
                cache_dir.to_string_lossy().into_owned(),
            ),
            ("LCO_LOCALE", self.inner.cfg.locale.clone()),
        ] {
            env.push((k.into(), v));
        }
        for (k, v) in &run.env {
            env.retain(|(ek, _)| ek != k);
            env.push((k.clone(), v.clone()));
        }
        let md = m.metadata.clone().unwrap_or_default();
        let broker = Arc::new(Broker {
            ext_id: e.id.clone(),
            ext_version: m.version.clone(),
            perms: m.permissions.clone(),
            cache: self.inner.cache.clone(),
            transport: self.inner.transport.clone(),
            bucket: crate::broker::TokenBucket::new(md.rate_per_s(), 3.0),
            gate: Default::default(),
            redactor: self.inner.redactor.clone(),
            vars: PathVars::from_env(&self.inner.cfg.known_paths),
            data_dir: data_dir.clone(),
            tuning: BrokerTuning {
                rate_wait: policy.rate_wait,
            },
            app_version: self.inner.cfg.host_version.clone(),
            children: Default::default(),
            stopping: Default::default(),
            pid_dir: Some(self.inner.cfg.paths.pid_dir()),
        });
        let activity = Activity::new();
        let services = Arc::new(Services {
            inner: Arc::downgrade(&self.inner),
            ext_id: e.id.clone(),
            manifest: m.clone(),
            broker: broker.clone(),
            activity: activity.clone(),
            prompt_open: AtomicBool::new(false),
            toast_bucket: Mutex::new(Bucket::new(TOAST_BURST, TOAST_RATE_PER_S)),
            done_bucket: Mutex::new(Bucket::new(10.0, 2.0)),
            invalidate_bucket: Mutex::new(Bucket::new(5.0, 0.5)),
            progress_bucket: Mutex::new(Bucket::new(20.0, 10.0)),
            log_bucket: Mutex::new(Bucket::new(200.0, 100.0)),
            nexus_bucket: Mutex::new(Bucket::new(4.0, 1.0)),
            downloads_bucket: Mutex::new(Bucket::new(3.0, 0.2)),
        });
        let sandbox = if self.sandboxed() {
            Some(self.sandbox_plan(m, &found_dir, &data_dir, &cache_dir, &broker.vars))
        } else {
            None
        };
        let spec = SpawnSpec {
            id: e.id.clone(),
            sandbox,
            dir: found_dir,
            command: run.command.clone(),
            env,
            log_file: paths.log_file(&e.id),
            pid_file: paths.pid_dir().join(format!("{}.pid", e.id)),
            redactor: self.inner.redactor.clone(),
        };
        let weak = Arc::downgrade(&self.inner);
        let ext_id = e.id.clone();
        let svc_dead = services.clone();
        let on_dead: Box<dyn FnOnce(String) + Send> = Box::new(move |reason| {
            svc_dead.activity.stopped.store(true, Ordering::SeqCst);
            if let Some(inner) = weak.upgrade() {
                ExtHost { inner }.handle_death(&ext_id, generation, reason);
            }
        });
        let handler: Arc<dyn Incoming> = services;
        let proc = match self
            .inner
            .spawner
            .run(move || supervisor::spawn(spec, handler, on_dead))
        {
            Ok(p) => p,
            Err(msg) => {
                return Err(StartErr::Failed(self.inner.redactor.scrub(&msg)));
            }
        };
        let secrets_sorted: Vec<String> = {
            let mut v: Vec<String> = self.secrets_set(&e.id).into_iter().collect();
            v.sort();
            v
        };
        let init = json!({
            "protocol": crate::PROTOCOL,
            "host": {"name": "lutris-console", "version": self.inner.cfg.host_version},
            "extension": {"id": e.id, "version": m.version, "dir": e.found.lock().unwrap().dir, "data_dir": data_dir, "cache_dir": cache_dir},
            "locale": self.inner.cfg.locale,
            "settings": settings::effective(m, &settings::load(&paths.settings_file(&e.id))),
            "secrets_set": secrets_sorted,
            "host_methods": HOST_METHODS,
        });
        let res = proc
            .rpc
            .call("initialize", init, Duration::from_secs(m.limits.init()));
        let caps: HashSet<String> = match res {
            Ok(v) => {
                let proto = v.get("protocol").and_then(|p| p.as_str()).unwrap_or("");
                if proto.split('.').next() != crate::PROTOCOL.split('.').next() {
                    proc.kill_group(policy.kill_grace);
                    self.host_turns_off(&e.id, "incompatible");
                    let msg = format!(
                        "incompatible: the extension speaks protocol \"{proto}\", this app speaks {}",
                        crate::PROTOCOL
                    );
                    return Err(StartErr::Incompatible(msg));
                }
                v.get("capabilities")
                    .and_then(|c| c.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default()
            }
            Err(err_) => {
                let reason = match &err_ {
                    RpcError::Remote { message, data, .. } => {
                        // an extension may refuse to start and say why (data.hint)
                        let hint = data
                            .as_ref()
                            .and_then(|d| d.get("hint"))
                            .and_then(|h| cut(h, 300));
                        let msg = cut(&json!(message), 300).unwrap_or_default();
                        match hint {
                            Some(h) if !h.is_empty() => {
                                format!("initialize failed: {msg} (hint: {h})")
                            }
                            _ => format!("initialize failed: {msg}"),
                        }
                    }
                    RpcError::Timeout => "initialize timed out".to_string(),
                    RpcError::Closed(r) => format!("exited during initialize: {r}"),
                    other => format!("initialize failed: {other}"),
                };
                proc.kill_group(policy.kill_grace);
                return Err(StartErr::Failed(reason));
            }
        };
        Ok(Started {
            proc,
            caps,
            activity,
            broker,
        })
    }

    /// The host turns an extension off by itself while starting it (its folder no longer matches
    /// what the user allowed, it speaks another protocol major). Like every disable, its fields,
    /// source priority and badges leave the published declarations at once (`ext_prio_gen`
    /// moves; spec 5.4, 8.2) and the app hears of it. Needs no lock of the extension's runtime.
    fn host_turns_off(&self, id: &str, reason: &str) {
        let _ = self
            .inner
            .state
            .lock()
            .unwrap()
            .ext_set_enabled(id, false, reason);
        self.rebuild_registries();
        self.push_event(HostEvent::ExtensionsChanged);
    }

    /// A start attempt failed (spawn error, init timeout, early exit): count it like a crash.
    fn fail_start(&self, e: &Arc<Ext>, rt: &mut Rt, reason: &str) {
        let _ = self.record_failure(e, rt, reason);
    }

    /// Returns true when this failure turned the extension off.
    pub(super) fn record_failure(&self, e: &Arc<Ext>, rt: &mut Rt, reason: &str) -> bool {
        let p = &self.inner.cfg.policy;
        let t = Instant::now();
        rt.failures.push_back(t);
        while rt
            .failures
            .front()
            .is_some_and(|f| t.duration_since(*f) > p.window)
        {
            rt.failures.pop_front();
        }
        rt.last_error = reason.to_string();
        let _ = self
            .inner
            .state
            .lock()
            .unwrap()
            .ext_record_failure(&e.id, now(), reason);
        if rt.failures.len() >= p.max_failures {
            rt.next_start_at = None;
            let _ = self
                .inner
                .state
                .lock()
                .unwrap()
                .ext_set_enabled(&e.id, false, "crash-loop");
            tracing::warn!(ext = %e.id, "disabled after {} failures in {:?}", rt.failures.len(), p.window);
            self.push_event(HostEvent::Disabled {
                ext: e.id.clone(),
                reason: format!(
                    "{} failed {} times in a row and was turned off",
                    e.id,
                    rt.failures.len()
                ),
            });
            self.rebuild_registries();
            self.push_event(HostEvent::Crashed {
                ext: e.id.clone(),
                reason: reason.to_string(),
            });
            return true;
        }
        let idx = (rt.failures.len() - 1).min(3);
        rt.next_start_at = Some(t + p.backoff[idx]);
        self.push_event(HostEvent::Crashed {
            ext: e.id.clone(),
            reason: reason.to_string(),
        });
        false
    }

    /// The process died on its own (exit, protocol error, flood). Runs on a reader or writer thread.
    fn handle_death(&self, ext_id: &str, generation: u64, reason: String) {
        let Some(e) = self.ext(ext_id) else { return };
        let r = {
            let rt = e.rt.lock().unwrap();
            match &rt.running {
                Some(r) if r.generation == generation => r.clone(),
                _ => return, // already replaced, or a start that its caller accounts for
            }
        };
        if r.stopping.load(Ordering::SeqCst) {
            return;
        }
        self.fail_running(&e, &r, &reason);
    }

    /// End a process that misbehaved: forget it, count the failure (this sets the backoff), then
    /// kill its whole group. The failure is recorded in the same lock section that clears
    /// `running`, so a caller that sees no process also sees the backoff.
    pub(super) fn fail_running(&self, e: &Arc<Ext>, r: &Arc<Running>, reason: &str) {
        // Take it out and account for the failure under one lock hold, so a restart cannot slip
        // in between (no backoff yet) and start a second process. The kill comes after: the
        // backoff or the crash-loop gate keeps the next start away until the group is gone.
        {
            let mut rt = e.rt.lock().unwrap();
            match &rt.running {
                Some(cur) if cur.generation == r.generation => rt.running = None,
                _ => return,
            }
            r.stopping.store(true, Ordering::SeqCst);
            r.activity.stopped.store(true, Ordering::SeqCst);
            rt.stopping += 1;
            let _ = self.record_failure(e, &mut rt, &self.inner.redactor.scrub(reason));
        }
        r.broker.kill_children();
        r.proc.kill_group(self.inner.cfg.policy.kill_grace);
        let mut rt = e.rt.lock().unwrap();
        rt.stopping -= 1;
        e.start_cv.notify_all();
    }
}
