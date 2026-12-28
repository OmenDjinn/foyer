//! Installing and removing extensions.

use super::*;

impl ExtHost {
    /// Unpack and validate a `.lcox` (or a folder) into the user folder's staging area. Nothing
    /// runs. Show the consent screen from `staged.report.manifest`, then call [`ExtHost::finish_install`].
    pub fn stage_install(&self, src: &std::path::Path) -> Result<discover::Staged, String> {
        let user = &self.inner.cfg.paths.user;
        let r = if src.is_dir() {
            discover::stage_folder(src, user)
        } else {
            discover::stage_package(src, user)
        };
        r.map_err(|e| e.to_string())
    }

    /// Move a staged extension into place and rescan. The extension stays disabled until consent.
    pub fn finish_install(&self, staged: discover::Staged) -> Result<String, String> {
        let id = staged
            .id()
            .ok_or("the package has no valid manifest")?
            .to_string();
        // a running older version is stopped before its folder is replaced
        if let Some(e) = self.ext(&id) {
            self.stop_ext(&e, true);
        }
        staged.commit().map_err(|e| e.to_string())?;
        self.rescan();
        Ok(id)
    }

    /// Remove an installed extension: stop it, delete its folder, settings, secrets, cache and
    /// state rows. `purge_data` also deletes its data folder. Shipped extensions cannot be removed.
    pub fn remove(&self, id: &str, purge_data: bool) -> Result<(), String> {
        let e = self.ext(id).ok_or("unknown extension")?;
        let found = e.found.lock().unwrap().clone();
        if found.origin == Origin::Bundled {
            return Err("shipped extensions cannot be removed, only turned off".into());
        }
        self.consent_cancelled(id);
        self.stop_ext(&e, true);
        // the keys of the origin that goes; a shipped extension with the same id (shadowed by this
        // folder) keeps its own. When nothing with this id is left, every namespace is cleared.
        let ns = self.secret_ns(id);
        let left_behind = self
            .inner
            .shadowed
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.id == id && s.dir != found.dir);
        let key_ns = if left_behind {
            vec![ns]
        } else {
            all_secret_ns(id)
        };
        // an extra folder is the developer's own source: forget the host's data, keep the folder
        if found.origin != Origin::Extra {
            std::fs::remove_dir_all(&found.dir).map_err(|e| e.to_string())?;
        }
        let has_secret = e
            .manifest()
            .is_some_and(|m| m.settings.iter().any(|s| s.ty == "secret"));
        let forgot = self.forget_host_data(
            id,
            library_source_of(&e),
            purge_data,
            Some((key_ns, has_secret)),
        );
        self.rescan();
        forgot
    }

    /// Does another extension own the library `source` this one names? (The owner is the one
    /// without an error about it.)
    fn other_owner_of_source(&self, id: &str, source: &str) -> bool {
        self.inner.exts.read().unwrap().values().any(|o| {
            o.id != id
                && o.found.lock().unwrap().report.ok()
                && o.manifest()
                    .and_then(|m| m.library.as_ref().map(|l| l.source_id == source))
                    .unwrap_or(false)
        })
    }

    /// Delete every key of an extension id from both stores (the keyring and the private file)
    /// and every origin namespace (`id`, `id@user`, `id@dev`), so a later package with the same
    /// id starts without keys whatever the "private file" switch says now.
    pub fn forget_secrets(&self, id: &str) {
        let has_secret = self
            .ext(id)
            .and_then(|e| e.manifest())
            .is_none_or(|m| m.settings.iter().any(|s| s.ty == "secret"));
        self.forget_secrets_in(id, &all_secret_ns(id), has_secret);
    }

    /// Delete the keys of the given namespaces from both stores. A keyring that is not reached
    /// gets one more try (the names are only known once it answered); when it still does not,
    /// keys of an extension that has secret settings may be left in it, and the user is told
    /// (a warning in the log and a toast).
    fn forget_secrets_in(&self, id: &str, namespaces: &[String], may_have_keys: bool) {
        let file: Arc<dyn SecretStore> = Arc::new(FileSecrets::new(
            self.inner.cfg.paths.config_root.join("secrets"),
        ));
        let keyring = self.inner.cfg.secrets_primary.clone();
        let mut left = false;
        for (is_ring, store) in [(false, file), (true, keyring)] {
            if is_ring && !store.available() && !store.reconnect() {
                // an unavailable store counts too: the keys may be in a keyring this host cannot reach (the CLI)
                left = may_have_keys;
            }
            for ns in namespaces {
                for k in store.keys(ns).unwrap_or_default() {
                    if let Err(e) = store.delete(ns, &k) {
                        tracing::warn!("a saved key of {id} could not be deleted: {e}");
                        left |= is_ring;
                    }
                }
            }
        }
        if left {
            let text = format!(
                "Saved keys of {id} may still be in the system keyring: it could not be reached. \
                 Delete them there (items of lutris-console) if you want them gone."
            );
            tracing::warn!("{text}");
            self.push_event(HostEvent::Toast {
                ext: id.to_string(),
                text,
                level: "warn".into(),
            });
        }
    }

    /// Forget what the host keeps for an extension id: settings file, cache folder, cache rows
    /// and media references, the answers it gave as stored in `field_value` (source = its id;
    /// the user's own values, source `user`, stay), the state rows (kv, queued events,
    /// consent) and the library rows of its source (`library_source`), unless another
    /// extension owns that source id. `keys`
    /// (namespaces, and whether the extension may have saved keys) also deletes those saved keys
    /// (removal; a change of origin passes `None` because each origin has its own key
    /// namespace). `purge_data` also deletes the data folder.
    pub(super) fn forget_host_data(
        &self,
        id: &str,
        library_source: Option<String>,
        purge_data: bool,
        keys: Option<(Vec<String>, bool)>,
    ) -> Result<(), String> {
        let library_source = library_source.filter(|sid| !self.other_owner_of_source(id, sid));
        let p = &self.inner.cfg.paths;
        let _ = std::fs::remove_file(p.settings_file(id));
        if let Some((namespaces, may_have_keys)) = keys {
            self.forget_secrets_in(id, &namespaces, may_have_keys);
        }
        let _ = std::fs::remove_dir_all(p.ext_cache_dir(id));
        if purge_data {
            let _ = std::fs::remove_dir_all(p.ext_data_dir(id));
        }
        self.inner.cache.forget_extension(id);
        let st = self.db();
        // its answers go with the cache's: a package installed later under the same id must
        // not bring them back into rules while the Details page shows nothing (spec 5.4)
        let answers = st.conn.execute(
            "DELETE FROM field_value WHERE source=?1 AND override=0",
            [id],
        );
        if let Err(first) = st.ext_forget_all(id, library_source.as_deref(), false) {
            // fall back to the single deletes so a failed transaction still clears the basics
            let a = st.ext_forget(id);
            let b = st.consent_revoke(id);
            if a.is_err() || b.is_err() {
                return Err(format!(
                    "the extension was removed but its saved data could not be cleared ({first})"
                ));
            }
        }
        if let Err(e) = answers {
            return Err(format!(
                "the extension was removed but its saved answers could not be cleared ({e})"
            ));
        }
        Ok(())
    }
}
