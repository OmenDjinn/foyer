//! Discovery: what is on disk, what changed, and the state each extension is in.

use super::*;

impl ExtHost {
    /// Scan the folders now. Adding, updating and removing take effect without a restart: an
    /// updated extension that is running is stopped (and starts again at its next use).
    pub fn rescan(&self) -> Vec<String> {
        let _one_at_a_time = self
            .inner
            .rescan_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        #[cfg(test)]
        let r = {
            use std::sync::atomic::Ordering::SeqCst;
            let now = self.inner.rescan_now.fetch_add(1, SeqCst) + 1;
            self.inner.rescan_max.fetch_max(now, SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(2)); // widen the window a second scan could use
            let r = self.rescan_locked();
            self.inner.rescan_now.fetch_sub(1, SeqCst);
            r
        };
        #[cfg(not(test))]
        let r = self.rescan_locked();
        r
    }

    fn rescan_locked(&self) -> Vec<String> {
        let d = discover::discover(&self.inner.cfg.paths);
        *self.inner.sig.lock().unwrap() = discover::signature(&self.inner.cfg.paths);
        *self.inner.shadowed.lock().unwrap() = d.shadowed;
        let mut changed = vec![];
        let mut seen: HashSet<String> = HashSet::new();
        for f in d.active {
            seen.insert(f.id.clone());
            // saved answers belong to the origin that made them
            if self
                .inner
                .cache
                .bind_origin(&f.id, consent::origin_tag(f.origin))
            {
                // another origin takes the id over (a user folder shadows a shipped extension, or
                // the other way round): it is a different program, so it starts from zero with
                // no kv, queued events, settings or data of the old one. This also holds at the
                // first scan after a start: the change happened while the app was closed, and the
                // row that remembers the origin is already rewritten, so nothing else would
                // ever clean up. With no running host there is no old manifest, so the old
                // library rows stay until the new extension's first scan replaces them.
                let old = self.ext(&f.id);
                let library_source = old.as_ref().and_then(|o| library_source_of(o));
                if let Some(old) = &old {
                    self.stop_ext(old, true);
                }
                let _ = self.forget_host_data(&f.id, library_source, true, None);
            }
            let snap = discover::dir_snapshot(&f.dir);
            let existing = self.ext(&f.id);
            match existing {
                Some(e) => {
                    let mut change = if e.found.lock().unwrap().dir == f.dir {
                        discover::compare_snapshots(&e.snap.lock().unwrap(), &snap)
                    } else {
                        discover::FolderChange::Modified
                    };
                    let running_now =
                        e.rt.lock()
                            .unwrap()
                            .running
                            .as_ref()
                            .is_some_and(|r| !r.proc.rpc.is_dead());
                    let same_dir = e.found.lock().unwrap().dir == f.dir;
                    let command: Vec<String> = e
                        .manifest()
                        .and_then(|m| m.run.map(|r| r.command))
                        .unwrap_or_default();
                    if same_dir && change != discover::FolderChange::None && running_now {
                        // a running extension that is not sandboxed can write its own folder
                        // (cache, log, sqlite file), new or rewritten: only a change to the
                        // manifest or a source file is an update. The rest is read at the
                        // next start.
                        let program =
                            discover::program_changed(&e.snap.lock().unwrap(), &snap, &command);
                        if !program {
                            *e.snap.lock().unwrap() = snap.clone();
                            change = discover::FolderChange::None;
                        }
                    } else if change == discover::FolderChange::OnlyAdded {
                        // a stopped extension reads new files at its next start; a file that only
                        // appeared is no fix, so a backed-off extension keeps its backoff
                        let program =
                            discover::program_changed(&e.snap.lock().unwrap(), &snap, &command);
                        *e.snap.lock().unwrap() = snap.clone();
                        if !program {
                            change = discover::FolderChange::None;
                        }
                    }
                    if change != discover::FolderChange::None {
                        // a crash-looping extension is not running: a changed file is the
                        // developer's fix, so it gets a new chance at once. A running one that
                        // changes its own folder does not clear its backoff.
                        let was_running =
                            e.rt.lock()
                                .unwrap()
                                .running
                                .as_ref()
                                .is_some_and(|r| !r.proc.rpc.is_dead());
                        self.stop_ext(&e, true);
                        let manifest_changed =
                            e.found.lock().unwrap().report.manifest != f.report.manifest;
                        *e.found.lock().unwrap() = f;
                        *e.snap.lock().unwrap() = snap;
                        e.disabled_caps.lock().unwrap().clear();
                        *e.caps_seen.lock().unwrap() = None;
                        e.warnings.lock().unwrap().clear();
                        // a new manifest or a changed file is a new chance (an extension that
                        // was turned off after five failures stays off until it is enabled)
                        if manifest_changed || !was_running {
                            let mut rt = e.rt.lock().unwrap();
                            rt.next_start_at = None;
                            rt.failures.clear();
                            rt.last_error.clear();
                            drop(rt);
                            let _ = self.db().ext_reset_failures(&e.id);
                        }
                        changed.push(e.id.clone());
                    }
                }
                None => {
                    let id = f.id.clone();
                    self.inner.exts.write().unwrap().insert(
                        id.clone(),
                        Arc::new(Ext {
                            id: id.clone(),
                            found: Mutex::new(f),
                            snap: Mutex::new(snap),
                            rt: Mutex::new(Rt::default()),
                            start_cv: Condvar::new(),
                            disabled_caps: Mutex::new(HashSet::new()),
                            warnings: Mutex::new(vec![]),
                            deliver: Mutex::new(()),
                            meta_serial: Mutex::new(()),
                            caps_seen: Mutex::new(None),
                        }),
                    );
                    changed.push(id);
                }
            }
        }
        let gone: Vec<Arc<Ext>> = {
            let ex = self.inner.exts.read().unwrap();
            ex.iter()
                .filter(|(id, _)| !seen.contains(*id))
                .map(|(_, e)| e.clone())
                .collect()
        };
        for e in gone {
            self.stop_ext(&e, true);
            self.inner.exts.write().unwrap().remove(&e.id);
            changed.push(e.id.clone());
        }
        // a changed permission table withdraws consent
        let mut withdrawn: Vec<Arc<Ext>> = Vec::new();
        for e in self.inner.exts.read().unwrap().values() {
            let found = e.found.lock().unwrap().clone();
            if let Some(m) = &found.report.manifest {
                let st = self
                    .inner
                    .state
                    .lock()
                    .unwrap()
                    .ext_state(&e.id)
                    .unwrap_or_default();
                if st.enabled && !self.consent_ok(m, found.origin, &found.dir, true) {
                    let _ = self
                        .inner
                        .state
                        .lock()
                        .unwrap()
                        .ext_set_enabled(&e.id, false, "consent");
                    changed.push(e.id.clone());
                    // A changed permission table (the manifest part) stops the process now. A
                    // data file added or changed next to an unchanged program (the content
                    // part) turned `enabled` off too, but the process is left to the reaper,
                    // which stops it within 500 ms (`running_must_stop`): rescan does not
                    // stop a running program for a file the program may have written itself.
                    if !self.consent_ok(m, found.origin, &found.dir, false) {
                        withdrawn.push(e.clone());
                    }
                }
            }
        }
        // consent withdrawn: the process must not keep its rights (network, exec, keys)
        for e in withdrawn {
            self.stop_ext(&e, true);
        }
        self.rebuild_registries();
        if !changed.is_empty() {
            self.push_event(HostEvent::ExtensionsChanged);
        }
        changed.sort();
        changed.dedup();
        changed
    }

    /// Cheap check for changes on disk; rescans when something changed. Call about once a second.
    pub fn poll(&self) -> bool {
        let sig = discover::signature(&self.inner.cfg.paths);
        let prev = *self.inner.sig.lock().unwrap();
        if sig != prev {
            self.rescan();
            true
        } else {
            false
        }
    }

    /// Folders that lost against another with the same id (for the extension page).
    pub fn shadowed(&self) -> Vec<(String, PathBuf)> {
        self.inner
            .shadowed
            .lock()
            .unwrap()
            .iter()
            .map(|f| (f.id.clone(), f.dir.clone()))
            .collect()
    }

    pub(super) fn rebuild_registries(&self) {
        let _one_at_a_time = self
            .inner
            .rebuild_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::SeqCst;
            let now = self.inner.rebuild_now.fetch_add(1, SeqCst) + 1;
            self.inner.rebuild_max.fetch_max(now, SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(2)); // widen the window a second build could use
        }
        let mut fr = FieldRegistry::new();
        let mut ar = ActionRegistry::new();
        let mut decls = Decls::default();
        let mut declared = BTreeSet::new();
        for e in self.inner.exts.read().unwrap().values() {
            let Some((m, on)) = self.declared_now(e) else {
                continue;
            };
            fr.register_extension(&m);
            if on {
                ar.register_extension(&m);
                decls.add(&m);
                declared.insert(e.id.clone());
            }
        }
        for b in self.inner.builtin.read().unwrap().iter() {
            decls.add_source(b.id(), b.priority());
        }
        *self.inner.fields.write().unwrap() = Arc::new(fr);
        *self.inner.actions.write().unwrap() = ar;
        *self.inner.declared.lock().unwrap() = declared;
        self.publish_decls(decls);
        #[cfg(test)]
        self.inner
            .rebuild_now
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// The valid manifest of an extension, and whether what it declares counts now: enabled in
    /// state.db and allowed (the consent matches the manifest part). `None` for an invalid one.
    fn declared_now(&self, e: &Arc<Ext>) -> Option<(Manifest, bool)> {
        let found = e.found.lock().unwrap().clone();
        if !found.report.ok() {
            return None;
        }
        let m = found.report.manifest.clone()?;
        let st = self
            .inner
            .state
            .lock()
            .unwrap()
            .ext_state(&e.id)
            .unwrap_or_default();
        let on = st.enabled && self.consent_ok(&m, found.origin, &found.dir, false);
        Some((m, on))
    }

    /// Another process (`lco-ext enable` or `disable`, a second console) wrote to state.db:
    /// when that changed which extensions are on and allowed, build the registries and the
    /// declarations again (fields, `t_source_prio`, badges, actions; `ext_prio_gen` moves when
    /// the declarations differ) and tell the app (`ExtensionsChanged`). Looked at only when
    /// state.db's `data_version` moved, which a commit of another connection does; this host's
    /// own changes rebuild where they are made. `last` is the value seen last time (spec 5.4).
    pub(super) fn follow_state_db(&self, last: &mut Option<i64>) {
        let dv = self
            .inner
            .state
            .lock()
            .unwrap()
            .conn
            .query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
            .ok();
        if dv.is_none() || dv == *last {
            return;
        }
        *last = dv;
        let exts: Vec<Arc<Ext>> = self.inner.exts.read().unwrap().values().cloned().collect();
        let now: BTreeSet<String> = exts
            .iter()
            .filter(|e| self.declared_now(e).is_some_and(|(_, on)| on))
            .map(|e| e.id.clone())
            .collect();
        if now != *self.inner.declared.lock().unwrap() {
            self.rebuild_registries();
            self.push_event(HostEvent::ExtensionsChanged);
        }
    }

    /// Keep the new declarations; `ext_prio_gen` moves only when they differ from the last ones.
    fn publish_decls(&self, d: Decls) {
        let mut cur = self.inner.decls.write().unwrap();
        if cur.1 != d {
            *cur = (cur.0 + 1, d);
        }
    }

    /// The declarative badges of the enabled extensions (protocol.md 2.2, spec 8.2): only a
    /// `[[badge]]` with a rule; key `<ext-id>/<key>`, source the extension id. Needs no process
    /// and no permission: the rule engine evaluates each rule over the stored values. A disabled
    /// or removed extension has none here (that is how the user turns its badges off).
    pub fn ext_badges(&self) -> Vec<ExtBadge> {
        self.inner.decls.read().unwrap().1.badges.clone()
    }

    /// The one state.db writer connection ([`SharedState`], D71) for the app's writer and
    /// library threads. It exists whether or not this host runs extensions.
    pub fn shared_state(&self) -> SharedState {
        self.inner.state.clone()
    }

    /// Read the field registry. `f` gets the registry of this moment; no lock is held while it
    /// runs, so it may call back into the host.
    pub fn field_registry<T>(&self, f: impl FnOnce(&FieldRegistry) -> T) -> T {
        f(&self.registry_now())
    }

    /// The field registry of this moment (the lock is held only to clone the `Arc`).
    pub(super) fn registry_now(&self) -> Arc<FieldRegistry> {
        self.inner.fields.read().unwrap().clone()
    }

    pub(super) fn push_event(&self, ev: HostEvent) {
        if let Some(cb) = self.inner.event_cb.lock().unwrap().as_ref() {
            cb(&ev);
        }
        let mut q = self.inner.events.lock().unwrap();
        if q.len() > 500 {
            q.pop_front();
        }
        q.push_back(ev);
    }
}
