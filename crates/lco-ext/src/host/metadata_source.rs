//! The process adapter for the `MetadataSource` trait.

use super::*;

pub(super) struct ProcessMetadataSource {
    pub(super) host: ExtHost,
    pub(super) ext_id: String,
    pub(super) m: Manifest,
}

fn json_to_id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

impl MetadataSource for ProcessMetadataSource {
    fn id(&self) -> &str {
        &self.ext_id
    }
    fn priority(&self) -> i64 {
        self.m.metadata.as_ref().map(|m| m.priority()).unwrap_or(50)
    }
    fn ttl_s(&self) -> i64 {
        self.m
            .metadata
            .as_ref()
            .map(|m| (m.ttl_s().min(i64::MAX as u64)) as i64)
            .unwrap_or(604_800)
    }
    fn negative_ttl_s(&self) -> i64 {
        self.m
            .metadata
            .as_ref()
            .map(|m| (m.negative_ttl_s().min(i64::MAX as u64)) as i64)
            .unwrap_or(86_400)
    }
    fn fields(&self) -> Vec<String> {
        self.m
            .metadata
            .as_ref()
            .map(|m| m.fields.clone())
            .unwrap_or_default()
    }
    fn media_roles(&self) -> Vec<String> {
        self.m
            .metadata
            .as_ref()
            .map(|m| m.media.clone())
            .unwrap_or_default()
    }
    fn provides_ids(&self) -> Vec<String> {
        self.m
            .metadata
            .as_ref()
            .map(|m| m.ids.clone())
            .unwrap_or_default()
    }
    fn match_ids(&self) -> Vec<String> {
        self.m
            .metadata
            .as_ref()
            .map(|m| m.match_ids.clone())
            .unwrap_or_default()
    }
    fn wants(&self, g: &GameRef, known: &BTreeMap<String, String>) -> bool {
        let Some(md) = &self.m.metadata else {
            return true;
        };
        md.match_ids.is_empty()
            || md.match_ids.iter().any(|k| match k.as_str() {
                "name" => !g.name.is_empty(),
                "slug" => !g.slug.is_empty(),
                "exe" => g.exe.as_deref().is_some_and(|e| !e.is_empty()),
                other => known.get(other).is_some_and(|v| !v.is_empty()),
            })
    }
    fn available(&self) -> bool {
        self.host
            .ext(&self.ext_id)
            .is_some_and(|e| self.host.gate(&e).is_ok())
    }
    /// Its row in the published `t_source_prio` ([`lco_base::ExtFieldSource::source_priorities`]):
    /// there while the extension is on and allowed, even while it needs setup; not when it is
    /// off, its consent was withdrawn or it was removed. The same snapshot the rule engine reads.
    fn published_priority(&self) -> Option<i64> {
        self.host
            .inner
            .decls
            .read()
            .unwrap()
            .1
            .priorities
            .iter()
            .find(|p| p.source == self.ext_id)
            .map(|p| p.priority)
    }
    fn fetch(
        &self,
        req: &MetaRequest,
        cancel: Option<&AtomicBool>,
    ) -> Result<MetaAnswer, SourceError> {
        let params = json!({
            "game": self.host.wire_game(&self.m, &req.game),
            "want": {"fields": req.want_fields, "media": req.want_media},
            "known": req.known,
            "locale": req.locale,
        });
        // one metadata.get at a time per extension, and only its http calls count for the
        // stale mark (a stale copy handed out in another call of the extension does not)
        let ext = self
            .host
            .ext(&self.ext_id)
            .ok_or(SourceError::Unavailable("the extension is gone".into()))?;
        let _serial = ext.meta_serial.lock().unwrap_or_else(|p| p.into_inner());
        let cache = &self.host.inner.cache;
        cache.begin_stale_watch(&self.ext_id);
        let res = self
            .host
            .call(&self.ext_id, "metadata.get", params, None, cancel);
        let used_stale_http = cache.end_stale_watch(&self.ext_id);
        let v = res.map_err(SourceError::from)?;
        if v.get("not_found")
            .and_then(|b| b.as_bool())
            .unwrap_or(false)
        {
            return Ok(MetaAnswer {
                not_found: true,
                ..Default::default()
            });
        }
        let mut a = MetaAnswer {
            ttl_s: v
                .get("ttl_s")
                .and_then(|t| t.as_i64())
                .map(crate::cache::clamp_ttl),
            from_stale_http: used_stale_http,
            ..Default::default()
        };
        if let Some(f) = v.get("fields").and_then(|f| f.as_object()) {
            for (k, fv) in f {
                // short names of the extension's own [[field]] ids are accepted
                let own = format!("x.{}.{}", self.ext_id, k);
                let key =
                    if k.starts_with("x.") || crate::manifest::CORE_FIELDS.contains(&k.as_str()) {
                        k.clone()
                    } else if self.m.fields.iter().any(|d| &d.id == k) {
                        own
                    } else {
                        k.clone()
                    };
                match serde_json::from_value::<FieldValue>(fv.clone()) {
                    Ok(x) => {
                        a.fields.insert(key, x);
                    }
                    Err(e) => {
                        tracing::warn!(ext = %self.ext_id, field = %k, "dropped a field with an unreadable value: {e}")
                    }
                }
            }
        }
        if let Some(mm) = v.get("media").and_then(|m| m.as_object()) {
            for (role, list) in mm {
                if let Some(l) = list.as_array() {
                    a.media.insert(role.clone(), l.clone());
                }
            }
        }
        if let Some(ids) = v.get("ids").and_then(|i| i.as_object()) {
            for (k, x) in ids {
                if let Some(s) = json_to_id(x) {
                    a.ids.insert(k.clone(), s);
                }
            }
        }
        Ok(a)
    }
}
