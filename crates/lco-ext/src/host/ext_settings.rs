//! An extension's settings and secrets.

use super::*;

impl ExtHost {
    pub fn secret_store(&self) -> Arc<dyn SecretStore> {
        let file_opt = self
            .inner
            .state
            .lock()
            .unwrap()
            .kv_get("ext.secrets_in_file")
            .ok()
            .flatten()
            .as_deref()
            == Some("1");
        if file_opt {
            Arc::new(FileSecrets::new(
                self.inner.cfg.paths.config_root.join("secrets"),
            ))
        } else {
            self.inner.cfg.secrets_primary.clone()
        }
    }

    /// "Store keys in a private file" (default off): when no Secret Service exists this is the only way to keep a key.
    pub fn set_store_keys_in_file(&self, on: bool) -> Result<(), String> {
        self.inner
            .state
            .lock()
            .unwrap()
            .kv_set("ext.secrets_in_file", if on { "1" } else { "0" })
            .map_err(|e| e.to_string())
    }

    /// Is "Store keys in a private file" on?
    pub fn keys_in_file(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap()
            .kv_get("ext.secrets_in_file")
            .ok()
            .flatten()
            .as_deref()
            == Some("1")
    }

    /// Where keys go right now, in plain words (for the settings page).
    pub fn keys_location(&self) -> String {
        if self.keys_in_file() {
            format!(
                "Keys are kept in a file only you can read ({}), never shown again.",
                self.inner.cfg.paths.config_root.join("secrets").display()
            )
        } else if self.inner.cfg.secrets_primary.available() {
            format!(
                "Keys are kept in the {}, never shown again.",
                self.inner.cfg.secrets_primary.name()
            )
        } else {
            "Keys cannot be saved: no system keyring (Secret Service, for example KWallet) was found. Turn on \"Store keys in a private file\" to keep them in a file only you can read (mode 0600, one per extension).".into()
        }
    }

    pub fn secure_storage_available(&self) -> bool {
        self.secret_store().available()
    }

    pub fn settings_form(&self, id: &str) -> Option<Vec<FormRow>> {
        let m = self.ext(id)?.manifest()?;
        Some(settings::form(
            &m,
            &settings::load(&self.inner.cfg.paths.settings_file(id)),
            &self.secrets_set(id),
        ))
    }

    /// Set one setting. A secret goes to the secret store only (never a file in the repo, a log or a cache).
    pub fn set_setting(&self, id: &str, key: &str, value: Value) -> Result<(), String> {
        let e = self.ext(id).ok_or("unknown extension")?;
        let m = e.manifest().ok_or("the extension has errors")?;
        let v = settings::validate(&m, key, &value).map_err(|e| match e {
            SettingError::Unknown(k) => format!("unknown setting {k}"),
            SettingError::Invalid(s) => s,
        })?;
        let is_secret = m.setting(key).is_some_and(|s| s.ty == "secret");
        if is_secret {
            let s = v.as_str().unwrap_or_default().to_string();
            self.inner.redactor.add(&s);
            self.secret_store().set(&self.secret_ns(id), key, &s).map_err(|e| match e {
                SecretError::Unavailable => "Keys cannot be saved: no system keyring (Secret Service, for example KWallet) was found. Turn on \"Store keys in a private file\" on this extension's settings page to keep keys in a file only you can read.".to_string(),
                e => e.to_string(),
            })?;
        } else {
            let _one_writer = self.inner.settings_lock.lock().unwrap();
            let path = self.inner.cfg.paths.settings_file(id);
            let mut stored = settings::load(&path);
            stored.insert(key.to_string(), v.clone());
            settings::save(&path, &stored).map_err(|e| e.to_string())?;
        }
        // answers may depend on the setting (a greeting, a region, a key): ask again, but keep
        // the old ones to show if that fails (offline) instead of deleting them
        self.inner.cache.expire_answers(id, now());
        self.notify_settings_changed(
            &e,
            &m,
            key,
            if is_secret {
                json!({"secret": true})
            } else {
                v
            },
        );
        Ok(())
    }

    /// Remove a stored secret.
    pub fn clear_secret(&self, id: &str, key: &str) -> Result<(), String> {
        let e = self.ext(id).ok_or("unknown extension")?;
        let m = e.manifest().ok_or("the extension has errors")?;
        if !m.setting(key).is_some_and(|s| s.ty == "secret") {
            return Err(format!("{key} is not a secret setting"));
        }
        self.secret_store()
            .delete(&self.secret_ns(id), key)
            .map_err(|e| e.to_string())?;
        self.notify_settings_changed(&e, &m, key, json!({"secret": true}));
        Ok(())
    }

    fn notify_settings_changed(&self, e: &Arc<Ext>, m: &Manifest, key: &str, v: Value) {
        let running =
            e.rt.lock()
                .unwrap()
                .running
                .clone()
                .filter(|r| !r.proc.rpc.is_dead());
        if let Some(r) = running {
            let changed = json!({"changed": { key: v }});
            r.proc.rpc.notify("settings.changed", changed.clone());
            if m.permissions.events.iter().any(|x| x == "settings.changed") {
                r.proc.rpc.notify("event.settings.changed", changed);
            }
            if m.setting(key).is_some_and(|s| s.restart) {
                self.stop_ext(e, true);
            }
        }
    }

    /// A `button` setting was pressed.
    pub fn press_button(&self, id: &str, key: &str) -> Result<Value, CallError> {
        self.call(id, "settings.invoke", json!({"key": key}), None, None)
            .map(sanitize_action_result)
    }
}
