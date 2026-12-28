//! Consent and the enable switch of an extension.

use super::*;

impl ExtHost {
    pub(super) fn consent_ok(
        &self,
        m: &Manifest,
        origin: Origin,
        dir: &Path,
        check_content: bool,
    ) -> bool {
        if origin == Origin::Bundled && consent::bundled_needs_no_consent(m) {
            return true;
        }
        let stored = self
            .inner
            .state
            .lock()
            .unwrap()
            .consent_hash(&m.id)
            .ok()
            .flatten();
        let boxed = self.sandboxed();
        stored.is_some_and(|s| {
            consent::consent_matches_with(&s, m, origin, Some(dir), check_content, boxed, &|d| {
                self.content_hash_cached(d)
            })
        })
    }

    /// The content hash of a folder, read again only when its files' names, sizes, times or modes
    /// changed since the hash was made: the check runs before every start of an extension, and a
    /// folder with a bundled runtime would cost seconds each time after an idle stop.
    fn content_hash_cached(&self, dir: &Path) -> Result<String, String> {
        let sig = discover::dir_signature(dir);
        if let Some((s, h)) = self.inner.content_cache.lock().unwrap().get(dir)
            && *s == sig
        {
            return Ok(h.clone());
        }
        self.inner.content_reads.fetch_add(1, Ordering::SeqCst);
        let h = consent::content_hash(dir)?;
        // the signature taken BEFORE the read: a file changed during the read is seen next time
        self.inner
            .content_cache
            .lock()
            .unwrap()
            .insert(dir.to_path_buf(), (sig, h.clone()));
        Ok(h)
    }

    /// How many times a folder was really read to make a content hash (tests).
    pub fn content_hash_reads(&self) -> usize {
        self.inner.content_reads.load(Ordering::SeqCst)
    }

    /// Does a user-folder extension carry the id of a bundled one that it replaces?
    fn replaces_bundled(&self, id: &str, origin: Origin) -> bool {
        origin != Origin::Bundled
            && self
                .inner
                .shadowed
                .lock()
                .unwrap()
                .iter()
                .any(|f| f.id == id && f.origin == Origin::Bundled)
    }

    /// What the consent screen shows for this extension.
    pub fn consent_screen(&self, id: &str) -> Option<consent::ConsentScreen> {
        let e = self.ext(id)?;
        let found = e.found.lock().unwrap().clone();
        let m = found.report.manifest?;
        let replaces = self.replaces_bundled(id, found.origin);
        Some(consent::screen_for(
            &m,
            found.origin,
            replaces,
            self.sandboxed(),
        ))
    }

    /// True when extensions really run in the sandbox here: the switch is on and `bwrap` works.
    pub fn sandboxed(&self) -> bool {
        self.inner.cfg.sandbox && supervisor::sandbox_available()
    }

    /// The consent screen for a manifest that is not (yet) a found extension, with this host's
    /// own sandbox state (X-SANDBOX: off means the plain "not sandboxed" text).
    pub fn consent_screen_for(&self, m: &Manifest) -> consent::ConsentScreen {
        // a staged package that takes the id of a shipped extension replaces it: say so before
        // the install, not only after it (the host's scan has not seen the staged folder)
        let replaces = self
            .ext(&m.id)
            .is_some_and(|e| e.found.lock().unwrap().origin == Origin::Bundled)
            || self
                .inner
                .shadowed
                .lock()
                .unwrap()
                .iter()
                .any(|f| f.id == m.id && f.origin == Origin::Bundled);
        consent::screen_for(m, Origin::User, replaces, self.sandboxed())
    }

    /// The consent screen for an extension, with the hash of exactly what it shows (this reads
    /// the whole folder of a user extension, so it is for the dialog, not for list rows). The
    /// hash is remembered: the next [`ExtHost::grant_consent`] for this id refuses when the
    /// manifest or a file has changed since.
    pub fn consent_prompt(&self, id: &str) -> Option<consent::ConsentScreen> {
        let e = self.ext(id)?;
        let found = e.found.lock().unwrap().clone();
        // a refused manifest (permissions that do not fit the screen, spec 4.4; any error; a
        // newer app needed) is never asked about: it cannot be enabled anyway
        if !found.report.ok() {
            return None;
        }
        let mut screen = self.consent_screen(id)?;
        let m = found.report.manifest?;
        // a folder too big to hash cannot be consented to: no hash, and grant refuses
        if let Ok(h) = consent::consent_hash(&m, found.origin, Some(&found.dir), self.sandboxed()) {
            self.inner
                .shown_consent
                .lock()
                .unwrap()
                .insert(id.to_string(), h.clone());
            screen.hash = h;
        }
        Some(screen)
    }

    /// The user closed the consent screen without allowing: forget the hash it showed, so a
    /// later [`ExtHost::grant_consent`] that did not come from a new screen is not compared with
    /// a screen nobody is looking at any more.
    pub fn consent_cancelled(&self, id: &str) {
        self.inner.shown_consent.lock().unwrap().remove(id);
    }

    /// The user pressed Allow: store consent for the current permission table. When the
    /// consent screen was built with [`ExtHost::consent_prompt`], what is on disk now must still
    /// be what that screen showed.
    pub fn grant_consent(&self, id: &str) -> Result<(), String> {
        let shown = self.inner.shown_consent.lock().unwrap().remove(id);
        self.grant_consent_shown(id, shown.as_deref())
    }

    /// [`ExtHost::grant_consent`] for a screen whose hash the caller kept: refused when the
    /// manifest or the folder is not what that screen showed.
    pub fn grant_consent_shown(&self, id: &str, shown: Option<&str>) -> Result<(), String> {
        let e = self.ext(id).ok_or("unknown extension")?;
        let found = e.found.lock().unwrap().clone();
        if !found.report.ok() {
            return Err("the extension has errors and cannot be enabled".into());
        }
        let m = found.report.manifest.clone().unwrap();
        let hash = consent::consent_hash(&m, found.origin, Some(&found.dir), self.sandboxed())?;
        if let Some(shown) = shown
            && shown != hash
        {
            return Err(
                "the extension changed after the consent screen was shown: look at it again".into(),
            );
        }
        self.inner
            .state
            .lock()
            .unwrap()
            .consent_grant(&m.id, &m.version, &hash, now())
            .map_err(|e| e.to_string())
    }

    /// Enable. Refused without consent for the current permissions, with errors, or when incompatible.
    pub fn enable(&self, id: &str) -> Result<(), String> {
        let e = self.ext(id).ok_or("unknown extension")?;
        let found = e.found.lock().unwrap().clone();
        if let Some(why) = &found.report.incompatible {
            return Err(format!("incompatible: {why}"));
        }
        if !found.report.ok() {
            return Err("the extension has errors and cannot be enabled".into());
        }
        let m = found.report.manifest.clone().unwrap();
        if !self.consent_ok(&m, found.origin, &found.dir, true) {
            return Err("consent is needed: show the consent screen and call grant_consent".into());
        }
        {
            let st = self.db();
            st.ext_set_enabled(id, true, "")
                .map_err(|e| e.to_string())?;
        }
        {
            let mut rt = e.rt.lock().unwrap();
            rt.failures.clear();
            rt.next_start_at = None;
            rt.last_error.clear();
        }
        self.rebuild_registries();
        self.push_event(HostEvent::ExtensionsChanged);
        if m.run.as_ref().is_some_and(|r| r.app_start()) {
            let h = self.clone();
            let id = id.to_string();
            std::thread::spawn(move || {
                let _ = h.start_ext(&id);
            });
        }
        // queued events (a stop that happened while it was off) are delivered at the next start
        Ok(())
    }

    /// The user turns it off: the process is stopped, nothing is asked of it.
    pub fn disable(&self, id: &str) -> Result<(), String> {
        let e = self.ext(id).ok_or("unknown extension")?;
        self.inner
            .state
            .lock()
            .unwrap()
            .ext_set_enabled(id, false, "user")
            .map_err(|e| e.to_string())?;
        self.stop_ext(&e, true);
        self.rebuild_registries();
        self.push_event(HostEvent::ExtensionsChanged);
        Ok(())
    }
}
