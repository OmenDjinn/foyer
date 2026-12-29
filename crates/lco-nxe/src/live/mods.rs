//! The Mods slot of a game's page and a mod manager's page (Theme API 1.33 `GamePage.mods-*`, `Panels.page`; extension
//! protocol 1.2). When a game's page opens, the enabled extensions of kind "mods" are asked `mods.summary` off the UI
//! thread, in the host's order; the first whose state is not "none" fills the slot, and the game's Options gain a
//! "Mods" row (`ext.mods`). Opening asks `mods.open`: a notice, a web page in the console's browser, or the
//! extension's own page, fetched with `panels.get` and shown as `Panels.page` on the route "panel" (params
//! "<extension>/<panel>"); a pressed row is `actions.invoke` with the id `panel:<panel>:<row>`, after which the page is
//! fetched afresh. `host.mods.update` from an extension (a download ended) refreshes the slot of the game in front, or
//! waits for the next opening of that game's page. SPDX-License-Identifier: GPL-3.0-only
use super::ext::Job;
use super::*;
use lco_api::mirror::{Panel, PanelRow};
use lco_ext::host::{CallError, WorkError, mods_summary_clean};
use lco_ext::registry::GameRef;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub(super) struct Mods {
    /// the round of the last question (a late answer of an older round is dropped)
    round: Cell<u64>,
    /// the slot as shown
    slot: RefCell<Option<Slot>>,
    /// `host.mods.update` for games not in front: shown when their page opens next, until `mods.summary` answers
    updates: RefCell<HashMap<String, (String, Value)>>,
    /// the page fetched last: the extension, its panel and the game
    panel: RefCell<Option<(String, String, String)>>,
    /// a `mods.open` or a pressed row under way
    busy: Cell<bool>,
    /// the game whose page asked for the host to stand (`mods_host_stood` asks its summary once it does)
    waiting: RefCell<Option<String>>,
    /// the host was asked to stand once in this run already (a host that would not stand is not asked again)
    host_asked: Cell<bool>,
    /// the Options (the layer's params) that opened while no host stood, and when (`mods_options_again`)
    options_of: RefCell<String>,
    options: Cell<Option<Instant>>,
    /// the installed mod managers of the last list of extensions, and which are on; None before the first
    managers: RefCell<Option<Vec<(String, bool)>>>,
}

/// So long after they opened, a game's Options may still get their "Mods" row.
const OPTIONS_FRESH: Duration = Duration::from_millis(500);

/// What the slot shows: the game, the extension and its cleaned summary.
#[derive(Clone, Debug)]
struct Slot {
    key: String,
    ext: String,
    v: Value,
}

impl Slot {
    fn word(&self, k: &str) -> String {
        self.v[k].as_str().unwrap_or("").to_string()
    }
    fn filled(&self) -> bool {
        self.word("state") != "none"
    }
}

/// What went wrong, for a toast.
pub(super) fn trouble(e: &CallError) -> String {
    match e {
        CallError::UnknownExtension => "The mod manager is gone.".into(),
        CallError::NotEnabled(why) => format!("The mod manager is off ({why})."),
        CallError::Timeout | CallError::Busy => "The mod manager did not answer in time.".into(),
        CallError::Remote { message, .. } => {
            let m = lco_ext::host::plain_text(message, 160);
            if m.trim().is_empty() {
                "The mod manager could not do it.".into()
            } else {
                m
            }
        }
        e => format!("The mod manager could not do it ({e})."),
    }
}

/// A panel row's colour as the extension wrote it ("#rrggbb").
fn color_of(s: &str) -> Option<slint::Color> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some(slint::Color::from_rgb_u8(
        (n >> 16) as u8,
        (n >> 8) as u8,
        n as u8,
    ))
}

/// The host's panel (already cleaned: known row kinds, plain bounded text) as the typed `Panel` a theme draws, worded
/// like the Hub's panels.
fn panel_typed(ext: &str, source: &str, panel_id: &str, v: &Value) -> Panel {
    use lco_core::ui_words as w;
    let text = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let rows: Vec<PanelRow> = v
        .get("rows")
        .and_then(|r| r.as_array())
        .map(|rs| {
            rs.iter()
                .enumerate()
                .map(|(i, r)| {
                    let kind = text(r, "kind");
                    let num = r.get("num").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
                    let max = r.get("max").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
                    let enabled = r.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
                    let color = color_of(&text(r, "color"));
                    let id = {
                        let id = text(r, "id");
                        if id.is_empty() { format!("row{i}") } else { id }
                    };
                    let t = text(r, "text");
                    PanelRow {
                        id,
                        label: text(r, "label"),
                        num,
                        max,
                        icon: text(r, "icon"),
                        has_color: color.is_some(),
                        color: color.unwrap_or_default(),
                        enabled,
                        shown: w::panel_row_shown(&kind, &t, num, max),
                        pressable: w::panel_row_pressable(&kind, enabled),
                        text: t,
                        kind,
                        image: Default::default(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let title = {
        let t = text(v, "title");
        if t.is_empty() { source.to_string() } else { t }
    };
    Panel {
        id: panel_id.to_string(),
        title,
        source: ext.to_string(),
        rows,
        byline: w::panel_byline(source),
    }
}

impl Live {
    /// The game as an extension sees it, from the library row (the folder is known; a prefix or executable is not).
    pub(super) fn mods_game(&self, key: &str) -> Option<GameRef> {
        let rows = self.rows.borrow();
        let r = rows.iter().find(|r| r.key == key)?;
        let mut ids = BTreeMap::new();
        if !r.appid.is_empty() && !r.service.is_empty() {
            ids.insert(format!("{}_appid", r.service), r.appid.clone());
        }
        Some(GameRef {
            key: r.key.clone(),
            name: r.name.clone(),
            slug: r.slug.clone(),
            runner: r.runner.clone(),
            platform: r.platform.clone(),
            store: if r.service.is_empty() {
                r.source.clone()
            } else {
                r.service.clone()
            },
            installed: true,
            running: self.keys_there().contains(&r.key),
            ids,
            year: None,
            dir: (!r.dir.is_empty()).then(|| r.dir.clone()),
            prefix: None,
            exe: None,
        })
    }

    /// An extension that is switched on is made for the game's mods: its page has the Mods button and its Options the "Mods"
    /// row. A game without one has neither, nor one whose extension is off (its switch is on the Extensions page): nothing
    /// could put a mod into it.
    pub(super) fn mods_on(&self, key: &str) -> bool {
        if self.mods_has(key) || (self.modman.fake.get() && self.modman_ready(key)) {
            return true;
        }
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(key)) else {
            return false;
        };
        host.mods_manager(&game).is_some()
    }

    /// The slot into `GamePage`.
    pub(super) fn mods_put(&self) {
        let slot = self.mods.slot.borrow().clone().filter(Slot::filled);
        let on = self.mods_on(&self.page_key());
        self.put("GamePage", "mods-button", b(on));
        let (state, text, detail, id) = match &slot {
            // looked after, but the extension has not said anything (yet): the menu can be browsed all the same
            None if on => (
                "none".to_string(),
                "Browse mods".to_string(),
                "on Nexus Mods".to_string(),
                String::new(),
            ),
            Some(sl) => (
                sl.word("state"),
                sl.word("text"),
                sl.word("detail"),
                sl.ext.clone(),
            ),
            None => (
                "none".to_string(),
                String::new(),
                String::new(),
                String::new(),
            ),
        };
        self.put("GamePage", "mods-state", s(&state));
        self.put("GamePage", "mods-text", s(&text));
        self.put("GamePage", "mods-detail", s(&detail));
        self.put("GamePage", "mods-id", s(&id));
    }

    /// A game's page opened: the mod managers are asked (an update that came while the page was away stands in meanwhile).
    pub(super) fn mods_ask(self: &Rc<Live>, key: &str) {
        self.mods_ask_keep(key, false);
    }

    /// `keep`: the slot as shown stays until the answer comes (a refresh), else the slot empties first.
    pub(super) fn mods_ask_keep(self: &Rc<Live>, key: &str, keep: bool) {
        let round = self.mods.round.get() + 1;
        self.mods.round.set(round);
        let kept = self.mods.updates.borrow_mut().remove(key);
        let same = self
            .mods
            .slot
            .borrow()
            .as_ref()
            .is_some_and(|sl| sl.key == key);
        if let Some((ext, v)) = kept {
            *self.mods.slot.borrow_mut() = Some(Slot {
                key: key.into(),
                ext,
                v,
            });
        } else if !(keep && same) {
            *self.mods.slot.borrow_mut() = None;
        }
        self.mods_put();
        let Some(host) = self.ext_host() else {
            // the host stands lazily (the Extensions page opens it); a game's page is a mod manager's front door,
            // so it stands from here too, once per run and only when an extension is installed, and this page's
            // question is asked again when it does (`mods_host_stood`)
            if self.ext_installed_any() {
                *self.mods.waiting.borrow_mut() = Some(key.to_string());
                self.mods_host_wake();
            }
            return;
        };
        if host.mods_extensions().is_empty() {
            return;
        }
        let Some(game) = self.mods_game(key) else {
            return;
        };
        let key = key.to_string();
        let spawned = std::thread::Builder::new()
            .name("mods-ask".into())
            .spawn(move || {
                let mut found: Option<(String, Value)> = None;
                for e in host.mods_extensions() {
                    match host.mods_summary(&e.id, &game, true) {
                        Ok((v, _)) if v["state"] != "none" => {
                            found = Some((e.id, v));
                            break;
                        }
                        Ok(_) => {}
                        Err(err) => tracing::debug!("mods: {} gave no summary: {err}", e.id),
                    }
                }
                post(move |l| l.mods_said(round, &key, found));
            });
        if let Err(e) = spawned {
            tracing::warn!("mods: no worker: {e}");
        }
    }

    fn mods_said(&self, round: u64, key: &str, found: Option<(String, Value)>) {
        if round != self.mods.round.get() || self.page_key() != key {
            return;
        }
        *self.mods.slot.borrow_mut() = found.map(|(ext, v)| Slot {
            key: key.into(),
            ext,
            v,
        });
        self.mods_put();
    }

    /// The host is asked to stand, once per run and only when an extension is installed.
    pub(super) fn mods_host_wake(self: &Rc<Live>) {
        if self.ext_host().is_none()
            && self.ext_installed_any()
            && !self.mods.host_asked.replace(true)
        {
            self.ext_job(Job::Refresh);
        }
    }

    /// A game's Options open: the host has to stand for its "Mods" row, and in this run nothing may have asked for it yet
    /// (`mods_host_stood` adds the row then).
    pub(super) fn mods_options(self: &Rc<Live>, params: &str) {
        if self.ext_host().is_none() {
            self.mods.options.set(Some(Instant::now()));
            *self.mods.options_of.borrow_mut() = params.to_string();
            self.mods_host_wake();
        }
    }

    /// The Options that opened just before the host stood get their "Mods" row, unless they have been open for long enough
    /// to be used: no row moves under the cursor.
    fn mods_options_again(&self) {
        let of = std::mem::take(&mut *self.mods.options_of.borrow_mut());
        let fresh = (self.mods.options.take()).is_some_and(|at| at.elapsed() < OPTIONS_FRESH);
        let open = {
            let l = self.layers.borrow();
            l.len() == 1 && l[0].0 == "context-menu" && l[0].1 == of
        };
        if fresh && open {
            self.context_menu(&of);
        }
    }

    /// The extensions were read again. One that was switched off (or went) takes what it said about the games with it, and
    /// the game's page asks again when the mod managers are others than before: the page may lie under the Extensions page
    /// and comes back as it is.
    pub(super) fn mods_managers_now(self: &Rc<Live>, managers: Vec<(String, bool)>) {
        let was = self.mods.managers.replace(Some(managers.clone()));
        // the first list: the page that waited for the host has asked already
        if was.is_none_or(|w| w == managers) {
            return;
        }
        let on = |ext: &str| managers.iter().any(|(id, on)| *on && id == ext);
        (self.mods.updates.borrow_mut()).retain(|_, (ext, _)| on(ext));
        let gone = (self.mods.slot.borrow().as_ref()).is_some_and(|sl| !on(&sl.ext));
        if gone {
            *self.mods.slot.borrow_mut() = None;
        }
        let key = self.page_key();
        if !key.is_empty() {
            self.mods_ask_keep(&key, true);
        }
    }

    /// 1.33: the host stands after a game's page asked for it (`mods_ask_keep`): that page's slot is asked for
    /// now, if the page is still in front.
    pub(super) fn mods_host_stood(self: &Rc<Live>) {
        self.mods_options_again();
        let waiting = self.mods.waiting.borrow_mut().take();
        if let Some(key) = waiting
            && self.page_key() == key
        {
            self.mods_ask_keep(&key, true);
        }
    }

    /// 1.33: the host would not stand (`ext_started` with an error): no page waits for it any more, and a game's
    /// page does not ask again in this run (the Extensions page still can).
    pub(super) fn mods_host_failed(&self) {
        self.mods.waiting.borrow_mut().take();
    }

    /// `host.mods.update` from an extension: the slot of the game in front, or kept for that game's next opening.
    pub(super) fn mods_updated(&self, ext: &str, params: &Value) -> Result<Value, WorkError> {
        let key = params
            .get("game_key")
            .and_then(|k| k.as_str())
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .ok_or_else(|| WorkError::Invalid("game_key: a library game's key".into()))?;
        if !self.rows.borrow().iter().any(|r| r.key == key) {
            return Err(WorkError::Invalid(
                "game_key: no such game in the library".into(),
            ));
        }
        let v = mods_summary_clean(params);
        // what the host saved about this game from this extension (its summary, its page) is old now: the next
        // `mods.summary` or `panels.get` asks the extension again
        if let Some(host) = self.ext_host() {
            host.forget_game(ext, key);
        }
        let in_front = self.page_key() == key;
        let theirs = self
            .mods
            .slot
            .borrow()
            .as_ref()
            .is_none_or(|sl| sl.key != key || sl.ext == ext || !sl.filled());
        if in_front && theirs {
            // a question under way is older than this: its answer is dropped
            self.mods.round.set(self.mods.round.get() + 1);
            *self.mods.slot.borrow_mut() = Some(Slot {
                key: key.into(),
                ext: ext.into(),
                v,
            });
            self.mods_put();
        } else if !in_front {
            self.mods
                .updates
                .borrow_mut()
                .insert(key.to_string(), (ext.to_string(), v));
        }
        Ok(serde_json::json!({}))
    }

    /// The slot is filled for the game.
    pub(super) fn mods_has(&self, key: &str) -> bool {
        self.mods
            .slot
            .borrow()
            .as_ref()
            .is_some_and(|sl| sl.key == key && sl.filled())
    }

    /// The row's hint: the slot's words.
    pub(super) fn mods_hint(&self, key: &str) -> String {
        self.mods
            .slot
            .borrow()
            .as_ref()
            .filter(|sl| sl.key == key)
            .map(|sl| sl.word("text"))
            .unwrap_or_default()
    }

    /// `GamePage.open-mods()`: the game in front.
    pub(super) fn mods_open_front(self: &Rc<Live>) {
        let key = self.page_key();
        self.mods_open(&key);
    }

    /// Is the place that asked still in front: the game's page (`panel` None) or the extension's page?
    fn mods_still_there(&self, key: &str, ext: &str, panel: Option<&str>) -> bool {
        let top = self.top();
        match panel {
            None => self.page_seen(key) && self.page_key() == key,
            Some(p) => top.route == "panel" && top.params == format!("{ext}/{p}"),
        }
    }

    /// The mod manager for a game: what the extension asks for.
    pub(super) fn mods_open(self: &Rc<Live>, key: &str) {
        if self.mods.busy.get() {
            // the last press is still with the extension: the menu stays open
            self.toast("The mod manager is still working...");
            return;
        }
        self.accept();
        self.close_layers();
        // 1.40: the menu, unless an extension fills the slot with a page of its own
        if !self.mods_menu_is_flat() {
            let managed = || {
                let (host, game) = (self.ext_host()?, self.mods_game(key)?);
                host.mods_manager(&game)
            };
            let own = self
                .mods
                .slot
                .borrow()
                .as_ref()
                .is_some_and(|sl| sl.key == key && sl.filled());
            if !own || managed().is_some() {
                self.mods_menu_open(key);
                return;
            }
        }
        let Some(sl) = self
            .mods
            .slot
            .borrow()
            .clone()
            .filter(|sl| sl.key == key && sl.filled())
        else {
            self.toast("No mod manager has anything for this game.");
            return;
        };
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(key)) else {
            self.toast("Extensions are not running.");
            return;
        };
        if self.mods.busy.replace(true) {
            return;
        }
        let key = key.to_string();
        let spawned = std::thread::Builder::new()
            .name("mods-open".into())
            .spawn(move || {
                // its page is fetched afresh when it opens: what was saved may be old
                host.forget_game(&sl.ext, &game.key);
                let r = host.mods_open(&sl.ext, &game);
                post(move |l| l.mods_answered(&key, &sl.ext, None, r));
            });
        if let Err(e) = spawned {
            self.mods.busy.set(false);
            tracing::warn!("mods: no worker: {e}");
        }
    }

    /// What `mods.open` or a pressed row answered: a toast, a notice, a web page, a refresh of the slot, a page. When the
    /// user has left the place that asked (a slow extension), only the words are shown: no page opens over where they
    /// went, no web page either.
    fn mods_answered(
        self: &Rc<Live>,
        key: &str,
        ext: &str,
        pressed: Option<String>,
        r: Result<Value, CallError>,
    ) {
        self.mods.busy.set(false);
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                self.toast(&trouble(&e));
                return;
            }
        };
        if let Some(t) = v
            .get("toast")
            .and_then(|t| t.get("text"))
            .and_then(|t| t.as_str())
            && !t.trim().is_empty()
        {
            self.toast(t);
        }
        if let Some(d) = v.get("dialog") {
            // a dialog is shown as a notice: its buttons are not offered (protocol.md 5)
            let title = d.get("title").and_then(|t| t.as_str()).unwrap_or("");
            let body = d.get("body").and_then(|t| t.as_str()).unwrap_or("");
            let said = [title, body]
                .iter()
                .filter(|s| !s.trim().is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(": ");
            let said: String = said.chars().take(160).collect();
            if !said.is_empty() {
                self.toast(&said);
            }
        }
        let there = self.mods_still_there(key, ext, pressed.as_deref());
        if let Some(u) = v.get("open_url").and_then(|u| u.as_str())
            && u.starts_with("https://")
            && there
        {
            self.nexus_open_site(u.to_string());
        }
        if v.get("refresh").is_some() && self.page_key() == key {
            if let Some(host) = self.ext_host() {
                host.forget_game(ext, key);
            }
            self.mods_ask_keep(key, true);
        }
        if !there {
            return;
        }
        // 1.38: the extension looks after the game's mods as a list: Foyer's own page shows it
        if v.get("list").and_then(|x| x.as_bool()) == Some(true) && pressed.is_none() {
            self.modman_open(ext, key);
            return;
        }
        match (v.get("panel").and_then(|p| p.as_str()), pressed) {
            (Some(p), _) => self.mods_panel_open(ext, p, key),
            // a row was pressed on a page: the page is fetched afresh
            (None, Some(panel)) => self.mods_panel_open(ext, &panel, key),
            (None, None) => {}
        }
    }

    /// The extension's page: fetched off the UI thread, then shown.
    fn mods_panel_open(self: &Rc<Live>, ext: &str, panel: &str, key: &str) {
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(key)) else {
            return;
        };
        if self.mods.busy.replace(true) {
            return;
        }
        let (ext, panel, key) = (ext.to_string(), panel.to_string(), key.to_string());
        let spawned = std::thread::Builder::new()
            .name("mods-panel".into())
            .spawn(move || {
                let r = host.panel(&ext, &panel, &game, true).map(|(v, _)| v);
                post(move |l| l.mods_panel_came(&ext, &panel, &key, r));
            });
        if let Err(e) = spawned {
            self.mods.busy.set(false);
            tracing::warn!("mods: no worker: {e}");
        }
    }

    fn mods_panel_came(
        self: &Rc<Live>,
        ext: &str,
        panel: &str,
        key: &str,
        r: Result<Value, CallError>,
    ) {
        self.mods.busy.set(false);
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                self.toast(&trouble(&e));
                return;
            }
        };
        // the user left meanwhile (a slow extension): the page is not pushed over where they went
        if !(self.mods_still_there(key, ext, None) || self.mods_still_there(key, ext, Some(panel)))
        {
            return;
        }
        let source = self.ext_name(ext);
        let typed = panel_typed(ext, &source, panel, &v);
        *self.mods.panel.borrow_mut() = Some((ext.to_string(), panel.to_string(), key.to_string()));
        self.spike.panels_page(vec![typed]);
        let params = format!("{ext}/{panel}");
        let top = self.top();
        if !(top.route == "panel" && top.params == params) {
            self.go("panel", &params, "");
        }
    }

    /// The route "panel" opens only for a page the host fetched.
    pub(super) fn mods_panel_ready(&self, params: &str) -> bool {
        self.mods
            .panel
            .borrow()
            .as_ref()
            .is_some_and(|(e, p, _)| format!("{e}/{p}") == params)
    }

    /// `Panels.activate`: a link or button row of the page in front, as the extension's action `panel:<panel>:<row>`.
    pub(super) fn panels_activate(self: &Rc<Live>, panel_id: &str, row_id: &str) {
        let Some((ext, panel, key)) = self.mods.panel.borrow().clone() else {
            return;
        };
        if panel != panel_id || row_id.is_empty() {
            return;
        }
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(&key)) else {
            return;
        };
        if self.mods.busy.replace(true) {
            self.toast("The mod manager is still working...");
            return;
        }
        let full = format!("{ext}:panel:{panel}:{row_id}");
        let spawned = std::thread::Builder::new()
            .name("mods-row".into())
            .spawn(move || {
                let r = host.invoke_action(&full, &game, None, None);
                // the page may have changed: its saved answer goes, the next fetch asks the extension
                host.forget_game(&ext, &game.key);
                post(move |l| l.mods_answered(&key, &ext, Some(panel), r));
            });
        if let Err(e) = spawned {
            self.mods.busy.set(false);
            tracing::warn!("mods: no worker: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::captures::tests::rig_on;
    use super::*;
    use serde_json::json;

    #[test]
    fn an_extension_that_is_switched_off_takes_what_it_said_with_it() {
        let live = rig_on("_golden-api140").live;
        let is = |on| vec![("x.keeper".to_string(), on)];
        live.mods_managers_now(is(true));
        *live.mods.slot.borrow_mut() = Some(Slot {
            key: "g:1".into(),
            ext: "x.keeper".into(),
            v: json!({"state": "count", "text": "3 mods"}),
        });
        live.mods_managers_now(is(true));
        assert!(live.mods_on("g:1"));
        assert!(!live.mods_on("g:2"));
        live.mods_managers_now(is(false));
        assert!(live.mods.slot.borrow().is_none());
    }

    #[test]
    fn a_panel_is_typed_and_worded() {
        let v = json!({"title": "Mods of Cyberpunk", "rows": [
            {"kind": "heading", "text": "Installed"},
            {"id": "cet", "kind": "link", "label": "Cyber Engine Tweaks", "text": "1.35", "color": "#8cc63a"},
            {"kind": "bar", "label": "Space", "num": 3, "max": 4},
            {"id": "off", "kind": "button", "label": "Remove all", "enabled": false},
        ]});
        let p = panel_typed("dev.x.mods", "Mod Keeper", "mods", &v);
        assert_eq!(
            (p.id.as_str(), p.title.as_str(), p.source.as_str()),
            ("mods", "Mods of Cyberpunk", "dev.x.mods")
        );
        assert_eq!(p.rows.len(), 4);
        assert_eq!(p.rows[0].id, "row0");
        assert!(!p.rows[0].pressable);
        assert_eq!(
            (
                p.rows[1].id.as_str(),
                p.rows[1].pressable,
                p.rows[1].has_color
            ),
            ("cet", true, true)
        );
        assert_eq!(
            p.rows[2].shown,
            lco_core::ui_words::panel_row_shown("bar", "", 3.0, 4.0)
        );
        assert!(!p.rows[3].pressable);
        // no title: the extension's name stands
        assert_eq!(
            panel_typed("dev.x.mods", "Mod Keeper", "p", &json!({})).title,
            "Mod Keeper"
        );
        assert!(color_of("#12345").is_none());
        assert!(color_of("#zz0000").is_none());
    }

    #[test]
    fn a_trouble_is_worded_without_control_characters() {
        let e = CallError::Remote {
            code: -32000,
            message: "no\u{1b}[2Jdice".into(),
            data: None,
        };
        assert_eq!(trouble(&e), "no[2Jdice");
        assert_eq!(
            trouble(&CallError::Timeout),
            "The mod manager did not answer in time."
        );
    }
}
