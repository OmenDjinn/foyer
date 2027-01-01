//! Launch options: what Lutris keeps in a game's file, or (key `global`) Lutris' options for every game, which
//! are `system.yml` and the Wine runner's own file. Lutris' own helper reads and writes them; here are the pages
//! and their rows. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::lutris_helper::{ApplyRequest, GlobalApplyRequest, HelperError, OptionInfo, Schema};
use lco_core::mask::{is_secret_name, mask_text};
pub(super) use lco_services::launch::*;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::sync::Arc;

mod pm;

/// the last row of a list one can also type into: it opens the keyboard
pub(super) const OTHER: &str = "(other)";

impl Live {
    /// state.db of the console (E3-5e.3: the filter brain opens its own connection to it)
    pub(super) fn state_db_path(&self) -> Option<PathBuf> {
        self.launching_with
            .setup
            .get()
            .and_then(|x| x.state_db.clone())
    }

    /// the console's identity scan (E3-5e.3b), when the host gave one
    pub(super) fn identity_scan(&self) -> Option<crate::IdentityScan> {
        self.launching_with
            .setup
            .get()
            .and_then(|x| x.identity_scan.clone())
    }
}

#[derive(Default)]
pub(super) struct Launch {
    setup: OnceCell<Arc<crate::LaunchSetup>>,
    open: RefCell<Option<Open>>,
    /// which reading the answer belongs to
    seq: Cell<u32>,
    reading: Cell<bool>,
    saving: Cell<bool>,
    /// the global ones are shown in Settings itself, without a page of their own
    inline: Cell<bool>,
    /// opened straight from elsewhere (a Welcome tip): B leaves Settings too
    pub(super) direct: Cell<bool>,
    /// the global options as last read, so that their page opens at once; read again behind it
    global: RefCell<Option<(i64, String, Schema)>>,
    refreshing: Cell<bool>,
    /// what the write in flight holds
    sent: RefCell<Sent>,
    /// counts the edits, so that a pending write waits for the last one
    auto: Cell<u32>,
    /// the last write failed: no new one starts until the user edits again
    failed: Cell<bool>,
    /// the one retry after a retryable failure (changed outside, timeout) was spent
    retried: Cell<bool>,
}

impl Live {
    pub(super) fn launch_set(self: &Rc<Live>, x: Option<Arc<crate::LaunchSetup>>) {
        if let Some(x) = x {
            let _ = self.launching_with.setup.set(x);
            // read once the start has settled, so the page never waits for Lutris
            self.launch_refresh_global(std::time::Duration::from_secs(4));
        }
    }
    /// Reads the global options behind the screen and keeps them. When their page is open and nothing on it is
    /// changed yet, it shows what was read, if that differs (a change made in Lutris, a new Wine version).
    fn launch_refresh_global(self: &Rc<Live>, after: std::time::Duration) {
        let Some(x) = self.launching_with.setup.get().cloned() else {
            return;
        };
        if self.launching_with.refreshing.replace(true) {
            return;
        }
        std::thread::spawn(move || {
            std::thread::sleep(after);
            let r = x.cmd.global_schema(&x.root, "wine");
            post(move |h| {
                h.launching_with.refreshing.set(false);
                let schema = match r {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::warn!("the global launch options were not read ahead: {e}");
                        h.helper_failed(&e);
                        return;
                    }
                };
                // a save is running: what it leaves is read after it
                if h.launching_with.saving.get() {
                    return;
                }
                let same = matches!(h.launching_with.global.borrow().as_ref(), Some((_, _, s)) if *s == schema);
                if same {
                    return;
                }
                *h.launching_with.global.borrow_mut() =
                    Some((0, GLOBAL.to_string(), schema.clone()));
                let page = match h.launching_with.open.borrow().as_ref() {
                    Some(o) if o.key == GLOBAL && o.asked().0.is_empty() => Some(o.page.clone()),
                    _ => None,
                };
                if let Some(page) = page {
                    if h.on_launch() {
                        *h.launching_with.open.borrow_mut() =
                            Some(Open::new(GLOBAL, 0, GLOBAL.to_string(), schema, &page));
                        h.launch_show();
                    }
                }
            });
        });
    }
    /// The helper comes with Lutris (docs/components.md): a new version whose helper fails goes back.
    fn helper_failed(self: &Rc<Live>, e: &HelperError) {
        if e.is_fault() {
            self.parts_failed(lco_parts::parts::LUTRIS, &e.cause());
        }
    }
    /// the global options as last read
    fn launch_kept_global(&self) -> Option<Open> {
        let g = self.launching_with.global.borrow();
        let (id, game, schema) = g.as_ref()?;
        Some(Open::new(GLOBAL, *id, game.clone(), schema.clone(), ""))
    }
    pub(super) fn launch_there(&self, key: &str) -> bool {
        self.launching_with.setup.get().is_some() && (key == GLOBAL || key.parse::<i64>().is_ok())
    }
    fn launch_schema(
        self: &Rc<Live>,
        key: &str,
        done: impl FnOnce(&Rc<Live>, Result<(i64, String, Schema), String>) + Send + 'static,
    ) {
        let Some(x) = self.launching_with.setup.get().cloned() else {
            return;
        };
        let id = match key {
            GLOBAL => 0,
            k => match k.parse::<i64>() {
                Ok(id) => id,
                Err(_) => return,
            },
        };
        let global = key == GLOBAL;
        let seq = self.launching_with.seq.get() + 1;
        self.launching_with.seq.set(seq);
        self.launching_with.reading.set(true);
        std::thread::spawn(move || {
            let (r, game) = match global {
                true => (x.cmd.global_schema(&x.root, "wine"), GLOBAL.to_string()),
                false => (x.cmd.schema(&x.root, id), (x.key_of)(id)),
            };
            post(move |h| {
                if h.launching_with.seq.get() != seq {
                    return;
                }
                h.launching_with.reading.set(false);
                if let Err(e) = &r {
                    h.helper_failed(e);
                }
                if let (true, Ok(s)) = (global, &r) {
                    *h.launching_with.global.borrow_mut() = Some((id, game.clone(), s.clone()));
                }
                let r = r.map(|s| (id, game, s)).map_err(|e| {
                    tracing::warn!("the launch options were not read: {e}");
                    error_text(&e, &|k| k.into())
                });
                done(h, r);
            });
        });
    }
    /// The menu of a game asks for them: they are read, then the page opens.
    pub(super) fn launch_open(self: &Rc<Live>, key: &str) {
        if self.launching_with.saving.get() {
            self.refuse("The last change is still being saved.");
            return;
        }
        if self.running_keys().iter().any(|k| k == key) {
            self.refuse("Close the game to change its launch options.");
            return;
        }
        self.accept();
        self.close_layers();
        if self.launching_with.reading.get() {
            return;
        }
        let (at, key) = (self.stack.borrow().len(), key.to_string());
        // (what is chosen now that the menu is gone: opened from the guide, the menu may have been of another game)
        let (k, front) = (key.clone(), self.selected.borrow().clone());
        self.launch_schema(&key, move |h, r| match r {
            Err(why) => h.refuse(&why),
            Ok((id, game, schema)) => {
                // the user went on to something else
                let here = h.stack.borrow().len() == at
                    && h.layers.borrow().is_empty()
                    && *h.selected.borrow() == front;
                if !here {
                    return;
                }
                *h.launching_with.open.borrow_mut() = Some(Open::new(&k, id, game, schema, ""));
                h.go("properties", &k, "");
            }
        });
    }
    /// Settings asks for the options of every game.
    /// The global options from outside Settings (a Welcome tip): read first, then Settings opens already showing
    /// them, so its own entry never flashes by; B goes back to where it was opened from.
    pub(super) fn launch_open_global_direct(self: &Rc<Live>) {
        if self.launching_with.setup.get().is_none() {
            self.refuse("Lutris' helper is not set up.");
            return;
        }
        if self.launching_with.saving.get() || self.launching_with.reading.get() {
            self.refuse("The last change is still being saved.");
            return;
        }
        self.accept();
        if let Some(o) = self.launch_kept_global() {
            self.go("settings", "launch", "");
            *self.launching_with.open.borrow_mut() = Some(o);
            self.launching_with.inline.set(true);
            self.launching_with.direct.set(true);
            self.launch_show();
            self.launch_refresh_global(std::time::Duration::ZERO);
            return;
        }
        let at = self.stack.borrow().len();
        let from = self.top().route;
        self.launch_schema(GLOBAL, move |h, r| match r {
            Err(why) => h.refuse(&why),
            Ok((id, game, schema)) => {
                if h.stack.borrow().len() != at
                    || h.top().route != from
                    || !h.layers.borrow().is_empty()
                {
                    return;
                }
                h.go("settings", "launch", "");
                *h.launching_with.open.borrow_mut() = Some(Open::new(GLOBAL, id, game, schema, ""));
                h.launching_with.inline.set(true);
                h.launching_with.direct.set(true);
                h.launch_show();
            }
        });
    }
    pub(super) fn launch_open_global(self: &Rc<Live>) {
        if self.launching_with.setup.get().is_none() {
            self.refuse("Lutris' helper is not set up.");
            return;
        }
        if self.launching_with.saving.get() {
            self.refuse("The last change is still being saved.");
            return;
        }
        self.accept();
        if let Some(o) = self.launch_kept_global() {
            *self.launching_with.open.borrow_mut() = Some(o);
            self.launching_with.inline.set(true);
            self.sound("page-in");
            self.launch_show();
            self.launch_refresh_global(std::time::Duration::ZERO);
            return;
        }
        if self.launching_with.reading.get() {
            return;
        }
        let at = self.stack.borrow().len();
        self.launch_schema(GLOBAL, move |h, r| match r {
            Err(why) => h.refuse(&why),
            Ok((id, game, schema)) => {
                let here = h.stack.borrow().len() == at
                    && h.layers.borrow().is_empty()
                    && h.top().route == "settings";
                if !here {
                    return;
                }
                *h.launching_with.open.borrow_mut() = Some(Open::new(GLOBAL, id, game, schema, ""));
                h.launching_with.inline.set(true);
                h.sound("page-in");
                h.launch_show();
            }
        });
    }
    pub(super) fn launch_ready(&self, key: &str) -> bool {
        let o = self.launching_with.open.borrow();
        o.as_ref().is_some_and(|o| o.key == key)
    }
    pub(super) fn on_launch(&self) -> bool {
        let route = self.top().route;
        self.launching_with.open.borrow().is_some()
            && (route == "properties" || (route == "settings" && self.launching_with.inline.get()))
    }
    /// The global options shown in Settings itself.
    pub(super) fn launch_inline(&self) -> bool {
        self.launching_with.inline.get() && self.on_launch()
    }
    /// The route changed: what was shown in Settings is gone. The global options write what is still unwritten
    /// first (B is not the only way out).
    pub(super) fn launch_inline_off(self: &Rc<Live>) {
        self.launch_flush();
        if self.launching_with.inline.replace(false) {
            *self.launching_with.open.borrow_mut() = None;
        }
        self.launching_with.direct.set(false);
    }
    /// Out of the options: back to the Settings entry, or the page before.
    pub(super) fn launch_close(self: &Rc<Live>) {
        if self.launch_inline() {
            let direct = self.launching_with.direct.get();
            self.launch_inline_off();
            if direct {
                self.back();
            } else {
                self.show_form();
            }
        } else {
            self.back();
        }
    }
    /// Leaving the page: nothing is asked, what is left to write is written. False only while a write runs that
    /// does not hold the last edits yet (B works again as soon as it is done).
    pub(super) fn launch_may_leave(self: &Rc<Live>) -> bool {
        // the page of an extension's settings has nothing to flush
        if self.on_ext() || !self.on_launch() {
            return true;
        }
        self.launch_leave()
    }
    pub(super) fn launch_show(&self) {
        let form = {
            let open = self.launching_with.open.borrow();
            let Some(o) = open.as_ref() else { return };
            let pages = o.pages();
            if pages.is_empty() {
                return;
            }
            let at = pages.iter().position(|p| p.0 == o.page).unwrap_or(0);
            let rows_now = match pages[at].0.as_str() {
                "dlss" => self.launch_dlss(o),
                "env" => self.launch_env(o),
                "presentmon" => self.launch_presentmon(o),
                "misc" => {
                    let mut l = vec![];
                    for (i, (label, opts)) in o.misc().into_iter().enumerate() {
                        l.push(self.row(&format!("misc-{i}"), "section", &label, &[]));
                        l.extend(opts.into_iter().map(|x| self.launch_row(o, x)));
                    }
                    l
                }
                p => o
                    .page_options(p)
                    .into_iter()
                    .map(|x| self.launch_row(o, x))
                    .collect(),
            };
            // Lutris hands such a game to Steam, and only the add-on gives it these there
            let rows_now = match self.launch_needs_addon(&o.key) {
                false => rows_now,
                true => {
                    let off = rows_now.iter().map(|r| with(r, &[("enabled", b(false))]));
                    std::iter::once(self.needs_addon_row(
                        "Needs the Steam add-on",
                        "Steam starts this game, and only its add-on can hand these options on. It is an official extension that is not installed. What is set here is kept.",
                    ))
                    .chain(off)
                    .collect()
                }
            };
            let marks = pages.iter().map(|p| {
                let d = match p.0.as_str() {
                    "dlss" => dlss_changed(&o.vars, &[DLSS_UP, DLSS_OVERRIDE, DLSS_MODEL]),
                    "env" => o.vars.iter().any(Var::changed),
                    "presentmon" => dlss_changed(&o.vars, &pm::PM_VARS),
                    p => o
                        .page_options(p)
                        .iter()
                        .any(|x| o.edits.contains_key(&(x.section.clone(), x.key.clone()))),
                };
                s(if d { "dirty" } else { "" })
            });
            let (title, subtitle) = match o.global() {
                true => ("Global launch options", "All games".to_string()),
                false => ("Launch options", self.name_of(&o.key)),
            };
            self.made(
                "form",
                &[
                    ("id", s(&format!("properties:{}", o.key))),
                    ("title", s(title)),
                    ("subtitle", s(&subtitle)),
                    ("footer", s("")),
                    ("page-icons", rows(marks.collect())),
                    ("pages", rows(pages.iter().map(|p| s(&p.1)).collect())),
                    ("page", n(at as f64)),
                    ("page-ids", rows(pages.iter().map(|p| s(&p.0)).collect())),
                    ("rows", rows(rows_now)),
                    ("dirty", b(o.dirty())),
                    ("save-label", s("")),
                    ("can-save", b(false)),
                ],
            )
        };
        self.form_current(form);
    }
    fn launch_row(&self, o: &Open, x: &OptionInfo) -> Value {
        let id = format!("lo:{}.{}", x.section, x.key);
        let now = o.value(x);
        let edit = o.edits.get(&(x.section.clone(), x.key.clone()));
        let above = match edit {
            Some(v) => v.is_none(),
            None => x.raw.is_none(),
        };
        let back = now.is_none();
        let t = now.as_ref().map(text_of).unwrap_or_default();
        let mut help = plain(&x.help);
        let wine_wins = match o.global() && x.section == "system" {
            true => o.runner_system(&x.key).map(text_of),
            false => None,
        };
        if let Some(w) = &wine_wins {
            let w = if w.is_empty() { "empty" } else { w };
            help = format!("{help}\nFor Wine games, Wine's own settings set it: {w}");
        }
        let mut f = vec![
            ("dirty", b(edit.is_some())),
            ("inherited", b(above)),
            (
                "inherited-from",
                s(x.inherited_from.as_deref().unwrap_or("")),
            ),
            ("unset", b(back)),
            ("enabled", b(x.enabled != Json::Bool(false))),
            (
                "error",
                s(o.errors.get(&id).map(String::as_str).unwrap_or("")),
            ),
        ];
        if back {
            f.push(("badge", s("The usual one, once it is saved")));
        } else if wine_wins.is_some() {
            f.push(("badge", s("Wine's own setting wins for Wine games")));
        }
        let kind = match x.kind.as_deref() {
            Some("bool") => {
                f.push(("flag", b(now == Some(Json::Bool(true)))));
                "toggle"
            }
            Some(k) if k.starts_with("choice") => {
                let mut l = choices_of(x);
                let at = l.iter().position(|c| c.0 == t);
                if takes_text(x) {
                    l.push((OTHER.into(), "Other...".into()));
                }
                f.push(("choices", self.choices(&l)));
                f.push(("selected", n(at.map_or(-1.0, |i| i as f64))));
                f.push(("text", s(&t)));
                "choice"
            }
            _ => {
                f.push(("text", s(&mask_text(&t))));
                "text"
            }
        };
        f.push(("help", s(&help)));
        self.row(&id, kind, &x.label, &f)
    }
    fn launch_dlss(&self, o: &Open) -> Vec<Value> {
        let mut up = vec![
            ("flag", b(dlss_up(&o.vars))),
            (
                "help",
                s(&format!(
                    "Proton downloads the newest DLSS files for the game when it starts. Sets {DLSS_UP}."
                )),
            ),
            ("dirty", b(dlss_changed(&o.vars, &[DLSS_UP]))),
        ];
        if o.proton() == Some(false) {
            up.push((
                "badge",
                s("Only a Proton build reads it: pick one under Wine"),
            ));
        }
        let names: Vec<(String, String)> = DLSS_MODELS
            .iter()
            .map(|m| (m.0.to_string(), m.1.to_string()))
            .collect();
        let (at, text) = match dlss_model(&o.vars) {
            Ok(i) => (i as f64, DLSS_MODELS[i].1.to_string()),
            Err(typed) => (-1.0, typed),
        };
        let model = [
            ("choices", self.choices(&names)),
            ("selected", n(at)),
            ("text", s(&text)),
            (
                "help",
                s(
                    "The model DLSS upscales with, whatever the game asks for. Older games need the upgrade above for the newer models. Sets the DXVK_NVAPI_DRS_NGX_DLSS_SR_OVERRIDE variables.",
                ),
            ),
            (
                "dirty",
                b(dlss_changed(&o.vars, &[DLSS_OVERRIDE, DLSS_MODEL])),
            ),
        ];
        vec![
            self.row("dlss-up", "toggle", "Upgrade DLSS", &up),
            self.row("dlss-model", "choice", "DLSS model", &model),
        ]
    }
    /// The variables: one that is 0 or 1 is a switch, the others are typed.
    fn launch_env(&self, o: &Open) -> Vec<Value> {
        let mut l: Vec<Value> = o
            .vars
            .iter()
            .map(|v| {
                let mut help = format!("{}={}", v.name, v.shown());
                if v.from_above() {
                    help = format!("{help}\n{}", at_text(&v.source));
                }
                if let Some(w) = v.over.as_ref().filter(|w| **w != v.value) {
                    let w = if w.is_empty() { "empty" } else { w };
                    help = format!("{help}\nFor Wine games, Wine's own settings set it: {w}");
                }
                let badge = if v.goes() {
                    match v.inherited {
                        Some(_) => "The usual one, once it is saved",
                        None => "Removed once it is saved",
                    }
                } else if v.over.is_some() {
                    "Wine's own value wins for Wine games"
                } else {
                    ""
                };
                let mut f = vec![
                    ("help", s(&help)),
                    ("dirty", b(v.changed())),
                    ("inherited", b(v.from_above())),
                    ("inherited-from", s(&v.source)),
                    ("badge", s(badge)),
                ];
                let kind = match v.switch {
                    true => {
                        f.push(("flag", b(v.on())));
                        "toggle"
                    }
                    false => {
                        f.push(("text", s(&v.shown())));
                        "text"
                    }
                };
                self.row(&format!("env:{}", v.name), kind, &v.name, &f)
            })
            .collect();
        l.push(self.row(
            "env-add",
            "button",
            "Add a variable",
            &[(
                "help",
                s("NAME=value, or NAME alone to switch it on (1). For example DXVK_HUD=fps."),
            )],
        ));
        l
    }
    fn launch_change(self: &Rc<Live>, f: impl FnOnce(&mut Open)) {
        if self.launch_locked() {
            return;
        }
        if let Some(o) = self.launching_with.open.borrow_mut().as_mut() {
            f(o);
        }
        self.launch_show();
        self.launch_autosave();
    }
    /// A game that runs keeps its file: an edit is refused at once.
    fn launch_locked(self: &Rc<Live>) -> bool {
        let key = match self.launching_with.open.borrow().as_ref() {
            Some(o) if !o.global() => o.key.clone(),
            _ => return false,
        };
        if self.launch_needs_addon(&key) {
            self.refuse("It needs the Steam add-on.");
            return true;
        }
        let running = self.running_keys().contains(&key);
        if running {
            self.refuse("Close the game to change its launch options.");
        }
        running
    }
    /// The options of this game never reach it: Steam starts it, and its add-on is not there.
    pub(super) fn launch_needs_addon(&self, key: &str) -> bool {
        key != GLOBAL && self.steam_game_of(key).through_steam && !self.has_addon()
    }
    /// The options were edited: they are written once the edits pause. Each edit starts the wait anew.
    fn launch_autosave(self: &Rc<Live>) {
        let n = self.launching_with.auto.get().wrapping_add(1);
        self.launching_with.auto.set(n);
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
            let Some(h) = me.upgrade() else { return };
            if h.launching_with.auto.get() == n {
                h.launch_flush();
            }
        });
    }
    /// Writes the options if they differ from the file and no write is running (the one that is
    /// running writes again when it is done).
    fn launch_flush(self: &Rc<Live>) {
        if self.launching_with.saving.get() {
            return;
        }
        let dirty = self
            .launching_with
            .open
            .borrow()
            .as_ref()
            .is_some_and(Open::dirty);
        if dirty && !self.launch_running() {
            self.launch_write();
        }
    }
    /// The open game runs: its options cannot be written (the edit itself was refused already).
    fn launch_running(&self) -> bool {
        match self.launching_with.open.borrow().as_ref() {
            Some(o) if !o.global() => self.running_keys().contains(&o.key),
            _ => false,
        }
    }
    /// Leaving the options: nothing is asked, what is left to write is written. False only while a write
    /// runs that does not hold the last edits yet (B works again as soon as it is done).
    fn launch_leave(self: &Rc<Live>) -> bool {
        if self.launching_with.saving.get() {
            let sent = self.launching_with.sent.borrow();
            let open = self.launching_with.open.borrow();
            let (a, b) = open.as_ref().map(|o| o.since(&sent)).unwrap_or_default();
            let done = a.is_empty() && b.is_empty();
            if !done {
                drop(open);
                drop(sent);
                self.toast("Saving...");
            }
            return done;
        }
        self.launching_with
            .auto
            .set(self.launching_with.auto.get().wrapping_add(1));
        self.launch_flush();
        true
    }
    pub(super) fn launch_page(&self, id: &str) {
        if let Some(o) = self.launching_with.open.borrow_mut().as_mut()
            && o.pages().iter().any(|p| p.0 == id)
        {
            o.page = id.into();
        }
        self.launch_show();
    }
    pub(super) fn launch_flag(self: &Rc<Live>, id: &str, on: bool) {
        self.launch_change(|o| match id.strip_prefix("env:") {
            _ if id == "dlss-up" => dlss_up_set(&mut o.vars, on),
            _ if id == "pm-on" => pm::on_set(&mut o.vars, on),
            _ if id == "pm-reflex" => pm::reflex_set(&mut o.vars, on),
            _ if id == "pm-overlay" => pm::overlay_set(&mut o.vars, on),
            _ if id == "pm-record" => pm::record_set(&mut o.vars, on),
            Some(name) => {
                if let Some(v) = o.vars.iter_mut().find(|v| v.name == name) {
                    v.flip(on);
                }
            }
            None => o.set(id, Some(Json::Bool(on))),
        });
    }
    pub(super) fn launch_choose(self: &Rc<Live>, id: &str, i: usize) {
        let other = (self.launching_with.open.borrow().as_ref())
            .and_then(|o| o.find(id))
            .is_some_and(|x| takes_text(x) && i == choices_of(x).len());
        if other {
            self.launch_press(id);
            return;
        }
        self.launch_change(|o| {
            if id == "dlss-model" {
                dlss_model_set(&mut o.vars, i);
            } else if id == "pm-cap" {
                let start = pm::start_fps(&o.vars);
                pm::cap_set(&mut o.vars, i, start);
            } else if id == "pm-sync" {
                pm::sync_set(&mut o.vars, i);
            } else if id == "pm-fg" {
                pm::fg_set(&mut o.vars, i);
            } else if id == "pm-fg-layer" {
                pm::fg_layer_set(&mut o.vars, i);
            } else if id == "pm-corner" {
                pm::corner_set(&mut o.vars, i);
            } else if let Some(v) = o.find(id).and_then(|x| choice_value(x, i)) {
                o.set(id, Some(v));
            }
        });
    }
    pub(super) fn launch_reset(self: &Rc<Live>, id: &str) {
        self.sound("list-click");
        self.launch_change(|o| match id.strip_prefix("env:") {
            _ if id == "dlss-up" => var_back(&mut o.vars, DLSS_UP),
            _ if id.starts_with("pm-") => {
                for name in pm::vars_of(id) {
                    var_back(&mut o.vars, name);
                }
            }
            _ if id == "dlss-model" => {
                var_back(&mut o.vars, DLSS_OVERRIDE);
                var_back(&mut o.vars, DLSS_MODEL);
            }
            // a changed one becomes what it was; one as it was goes back to what is set above
            Some(name) => {
                let Some(v) = o.vars.iter_mut().find(|v| v.name == name) else {
                    return;
                };
                if v.changed() {
                    var_back(&mut o.vars, name);
                } else {
                    v.value = v.inherited.clone().unwrap_or_default();
                }
            }
            None => {
                let edited = o
                    .find(id)
                    .is_some_and(|x| o.edits.contains_key(&(x.section.clone(), x.key.clone())));
                if edited {
                    let was = o.find(id).map(|x| x.value.clone());
                    o.set(id, was);
                } else {
                    o.set(id, None);
                }
            }
        });
    }
    pub(super) fn launch_press(self: &Rc<Live>, id: &str) {
        if id == super::parts::NEEDS_ADDON {
            self.parts_point_to(lco_parts::parts::STEAM_ADDON);
            return;
        }
        if self.launch_locked() {
            return;
        }
        if self.launch_pm_press(id) {
            return;
        }
        let (title, hint, value) = {
            let open = self.launching_with.open.borrow();
            let Some(o) = open.as_ref() else { return };
            if id == "env-add" {
                (
                    "Add a variable".to_string(),
                    "NAME=value".to_string(),
                    String::new(),
                )
            } else if let Some(name) = id.strip_prefix("env:") {
                let Some(v) = o.vars.iter().find(|v| v.name == name) else {
                    return;
                };
                let secret = is_secret_name(name);
                let hint = match (secret, &v.inherited) {
                    (true, _) => "Empty: it stays as it is.",
                    (_, Some(_)) => "Empty: as it is set above.",
                    _ => "Empty: it is removed.",
                };
                (
                    name.into(),
                    hint.into(),
                    if secret {
                        String::new()
                    } else {
                        v.value.clone()
                    },
                )
            } else {
                let Some(x) = o.find(id) else { return };
                let hint = match x.kind.as_deref() {
                    Some("range") => format!(
                        "A whole number from {} to {}",
                        x.min.as_ref().map(text_of).unwrap_or_default(),
                        x.max.as_ref().map(text_of).unwrap_or_default()
                    ),
                    _ if takes_text(x) => "Empty: the usual one.".into(),
                    _ => String::new(),
                };
                (
                    x.label.clone(),
                    hint,
                    o.value(x).as_ref().map(text_of).unwrap_or_default(),
                )
            }
        };
        let value: Vec<char> = value.chars().collect();
        self.put("TextEntry", "title", s(&title));
        self.put("TextEntry", "hint", s(&hint));
        self.type_in(
            "text-entry",
            Entry {
                owner: format!("form:{id}"),
                cursor: value.len(),
                value,
                shift: false,
                page: "alpha",
            },
        );
    }
    /// A text was typed in. Wrong: why.
    pub(super) fn launch_typed(self: &Rc<Live>, id: &str, typed: &str) -> Result<(), String> {
        if self.launch_locked() {
            return Err("Close the game to change its launch options.".into());
        }
        let r = self.launch_typed_in(id, typed);
        if r.is_ok() {
            self.launch_autosave();
        }
        r
    }
    fn launch_typed_in(&self, id: &str, typed: &str) -> Result<(), String> {
        if let Some(r) = self.launch_pm_typed(id, typed) {
            return r;
        }
        let mut open = self.launching_with.open.borrow_mut();
        let Some(o) = open.as_mut() else {
            return Ok(());
        };
        if id == "env-add" {
            let (name, value) = new_var(typed, &o.vars)?;
            let mut v = Var::new(&name, &value);
            v.over = o.over().get(&name).cloned();
            o.vars.push(v);
            o.vars.sort_by(|a, b| a.name.cmp(&b.name));
        } else if let Some(name) = id.strip_prefix("env:") {
            let Some(v) = o.vars.iter_mut().find(|v| v.name == name) else {
                return Ok(());
            };
            match (typed.is_empty(), is_secret_name(name)) {
                (true, true) => {}
                (true, false) => {
                    let to = v.inherited.clone();
                    var_put(&mut o.vars, name, to.as_deref());
                }
                _ => v.value = typed.into(),
            }
        } else if o
            .find(id)
            .is_some_and(|x| x.kind.as_deref() == Some("range"))
        {
            let x = o.find(id).cloned();
            let Some(x) = x else { return Ok(()) };
            let t = typed.trim();
            if t.is_empty() {
                o.set(id, None);
                return Ok(());
            }
            let v: i64 = t.parse().map_err(|_| "Enter a whole number.".to_string())?;
            let lo = x.min.as_ref().and_then(Json::as_i64);
            let hi = x.max.as_ref().and_then(Json::as_i64);
            if lo.is_some_and(|lo| v < lo) || hi.is_some_and(|hi| v > hi) {
                let (lo, hi) = (lo.unwrap_or(i64::MIN), hi.unwrap_or(i64::MAX));
                return Err(format!("Enter a number from {lo} to {hi}."));
            }
            o.set(id, Some(Json::from(v)));
        } else if o.find(id).is_some_and(takes_text) && typed.trim().is_empty() {
            o.set(id, None);
        } else {
            let same = o.find(id).and_then(|x| o.value(x)).map(|v| text_of(&v));
            if same.as_deref() != Some(typed) {
                o.set(id, Some(Json::String(typed.into())));
            }
        }
        Ok(())
    }
    pub(super) fn launch_hides(&self, owner: &str) -> bool {
        owner.strip_prefix("form:env:").is_some_and(is_secret_name)
    }
    pub(super) fn launch_write(self: &Rc<Live>) {
        let Some(x) = self.launching_with.setup.get().cloned() else {
            return;
        };
        let (key, id, game, schema_file, runner_file, runner, (changes, explicit_env), sent) = {
            let open = self.launching_with.open.borrow();
            let Some(o) = open.as_ref() else { return };
            (
                o.key.clone(),
                o.id,
                o.game.clone(),
                o.schema.file.sha256.clone(),
                o.schema.runner_file.as_ref().map(|f| f.sha256.clone()),
                o.schema.runner.clone(),
                o.asked(),
                Sent::of(o),
            )
        };
        let global = key == GLOBAL;
        if self.launch_locked() {
            return;
        }
        if self.launching_with.saving.replace(true) {
            return;
        }
        self.launching_with.failed.set(false);
        *self.launching_with.sent.borrow_mut() = sent;
        self.launch_show();
        std::thread::spawn(move || {
            let r = match global {
                _ if changes.is_empty() => Ok(()),
                true => {
                    let mut expect = BTreeMap::new();
                    expect.insert("system".to_string(), schema_file);
                    if let Some(f) = runner_file {
                        expect.insert("runner".to_string(), f);
                    }
                    let req = GlobalApplyRequest {
                        root: &x.root,
                        runner: &runner,
                        expect,
                        changes,
                    };
                    x.cmd.global_apply(&x.policy, &req).map(|_| ())
                }
                false => x
                    .cmd
                    .apply(
                        &x.policy,
                        &ApplyRequest {
                            root: &x.root,
                            lutris_id: id,
                            game_key: &game,
                            expect_sha256: &schema_file,
                            changes,
                            explicit_env,
                        },
                    )
                    .map(|_| ()),
            };
            post(move |h| h.launch_written(&key, r));
        });
    }
    fn launch_written(self: &Rc<Live>, key: &str, r: Result<(), HelperError>) {
        let here = self.on_launch() && self.launch_ready(key);
        // the options stay "saving" until they are read again, so that no second write starts on the old file
        if !here {
            self.launching_with.saving.set(false);
        }
        let label = |k: &str| {
            let open = self.launching_with.open.borrow();
            let o = open.as_ref().and_then(|o| {
                let (a, b) = k.split_once('.')?;
                o.schema.option(a, b)
            });
            o.map_or(k.to_string(), |o| o.label.clone())
        };
        let mut retry = false;
        match r {
            Ok(()) => self.launching_with.retried.set(false),
            Err(e) => {
                tracing::warn!("the launch options are not saved: {e}");
                let why = error_text(&e, &label);
                self.refuse(&why);
                let again = matches!(e.code(), Some("changed-outside"))
                    || matches!(e, HelperError::Timeout { .. });
                self.launching_with.failed.set(true);
                // a conflict is written once more with the fresh file; a second failure waits for the user
                retry = again && !self.launching_with.retried.replace(true);
                // what the file does not hold is what the user still wants
                *self.launching_with.sent.borrow_mut() = Sent::default();
                if !again {
                    self.launching_with.saving.set(false);
                    if here {
                        self.launch_show();
                    }
                    return;
                }
            }
        }
        if !here {
            // the kept copy of the global options is read again
            if key == GLOBAL {
                self.launch_refresh_global(std::time::Duration::ZERO);
            }
            return;
        }
        let k = key.to_string();
        self.launch_show();
        self.launch_schema(key, move |h, r| {
            h.launching_with.saving.set(false);
            let at = match h.launching_with.open.borrow().as_ref() {
                Some(o) if o.key == k => o.page.clone(),
                _ => return,
            };
            if !h.on_launch() {
                return;
            }
            match r {
                Ok((id, game, schema)) => {
                    let mut fresh = Open::new(&k, id, game, schema, &at);
                    // the edits made while it was written are not lost
                    if let Some(old) = h.launching_with.open.borrow().as_ref() {
                        fresh.carry(old, &h.launching_with.sent.borrow());
                    }
                    let again = fresh.dirty() && (retry || !h.launching_with.failed.get());
                    *h.launching_with.open.borrow_mut() = Some(fresh);
                    h.launch_show();
                    if again {
                        h.launch_autosave();
                    }
                }
                // what is shown is no longer what the file has
                Err(why) => {
                    h.refuse(&why);
                    h.launch_close();
                }
            }
        });
    }
}
