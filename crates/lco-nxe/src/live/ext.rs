// SPDX-License-Identifier: GPL-3.0-only
//! The extension host of the console (E3-5f.5): the Extensions page and its callbacks. The decisions (what a switch does, the
//! consent question, the removal) are `lco_ext::page`'s, the same for every console host; this file only runs them on a
//! worker and shows the result.
//!
//! The host is started lazily: nothing is made until the Extensions page is opened or a callback of it comes, so a console
//! with no extension installed pays no thread, lock or file for it (the Hub starts its host at once). The page reads what is
//! installed with `Extensions.installed` (typed: `e3spike/menu.rs`).

use super::*;
use lco_api::value::ToValue;
use lco_ext::host::ExtInfo;
use lco_ext::page::{self, CommandAsk, ConsentAsk, PageRow, SettingsView, Step};
use lco_ext::{ExtHost, HostConfig, HostPaths};
use std::sync::{Arc, mpsc};

/// What the page asks of the host. (No `Debug`: a `Save` may hold a key.)
#[derive(Clone, PartialEq)]
pub(super) enum Job {
    Refresh,
    Reload,
    Enable(String, bool),
    Allow(String, Option<String>),
    Refuse(String),
    Remove(String),
    /// the settings page of an extension opens
    Open(String),
    /// one setting; `confirmed`: the question about a command was answered yes
    Save {
        id: String,
        key: String,
        value: serde_json::Value,
        confirmed: bool,
    },
    /// the app's switch "Store keys in a private file", on the page of this extension
    KeysInFile(String, bool),
    /// a button row of the settings page
    Press(String, String),
}

impl Job {
    pub(super) fn save(id: &str, key: &str, value: serde_json::Value) -> Job {
        Job::Save {
            id: id.into(),
            key: key.into(),
            value,
            confirmed: false,
        }
    }
}

#[derive(Default)]
pub(super) struct Ext {
    host: RefCell<Option<Arc<ExtHost>>>,
    /// the worker of the switches (enable, remove, consent, rescan), in the order they were asked
    tx: RefCell<Option<mpsc::Sender<(u64, Job)>>>,
    /// the worker of the settings pages (open, save, keys file): a keyring or wallet prompt or an extension that does not
    /// answer holds only this one, never an enable or a remove
    tx_settings: RefCell<Option<mpsc::Sender<(u64, Job)>>>,
    /// the text entry of this owner holds a key (decided when it opened)
    pub(super) hidden: RefCell<String>,
    /// where the page was when its settings were asked for: they open only if the user is still there
    open_from: RefCell<Option<(String, String)>>,
    /// the settings page that is open (or opening)
    pub(super) form: RefCell<Option<SettingsView>>,
    /// the command that waits for its yes
    command: RefCell<Option<CommandAsk>>,
    starting: Cell<bool>,
    /// jobs that came before the host stood
    queue: RefCell<Vec<Job>>,
    infos: RefCell<Vec<ExtInfo>>,
    /// the same as the page shows them
    pub(super) rows: RefCell<Vec<lco_api::mirror::ExtensionInfo>>,
    /// the tab of the community is in front, not the one of the official ones
    community: Cell<bool>,
    /// how many are installed, as its tile says it (1.47); `None`: not counted yet
    count: Cell<Option<usize>>,
    /// the consent question on display
    asked: RefCell<Option<ConsentAsk>>,
    /// the extension the open removal question is about
    removing: RefCell<String>,
    seq: Cell<u64>,
    applied: Cell<u64>,
}

impl Drop for Ext {
    /// The console ends: running extensions hear it and stop. This runs on a thread that is waited for at most 2.5 s
    /// (`shutdown` itself waits `policy.shutdown_wait`, 2 s), so an extension that hangs cannot keep the process alive.
    fn drop(&mut self) {
        self.tx.get_mut().take();
        self.tx_settings.get_mut().take();
        if let Some(h) = self.host.get_mut().take() {
            let (done, wait) = mpsc::channel::<()>();
            let spawned = std::thread::Builder::new()
                .name("ext-stop".into())
                .spawn(move || {
                    h.emit("app.stopping", serde_json::json!({}));
                    h.shutdown();
                    let _ = done.send(());
                });
            if spawned.is_ok() {
                let _ = wait.recv_timeout(Duration::from_millis(2500));
            }
        }
    }
}

/// What a worker brings back.
struct Done {
    seq: u64,
    step: Step,
    infos: Vec<ExtInfo>,
    rows: Vec<PageRow>,
    /// the settings page of this extension, read again (`None` inside: it has none)
    view: Option<(String, Option<SettingsView>)>,
    open: bool,
}

/// One job on the host; blocks.
fn run(host: &ExtHost, seq: u64, job: &Job) -> Done {
    let step = match job {
        Job::Refresh => Step::Nothing,
        Job::Reload => {
            host.rescan();
            Step::Nothing
        }
        Job::Enable(id, on) => page::set_enabled(host, id, *on),
        Job::Allow(id, shown) => page::allow(host, id, shown.as_deref()),
        Job::Refuse(id) => {
            host.consent_cancelled(id);
            Step::Nothing
        }
        Job::Remove(id) => page::remove(host, id),
        Job::Open(_) => Step::Nothing,
        Job::Save {
            id,
            key,
            value,
            confirmed,
        } => page::save_setting(host, id, key, value.clone(), *confirmed),
        Job::KeysInFile(_, on) => page::set_keys_in_file(host, *on),
        Job::Press(id, key) => page::press(host, id, key),
    };
    let page_of = match job {
        Job::Open(id) | Job::KeysInFile(id, _) | Job::Save { id, .. } => Some(id),
        _ => None,
    };
    let view = page_of.map(|id| (id.clone(), page::settings_view(host, id)));
    let infos = host.list();
    let rows = page::page_rows(host, &infos);
    Done {
        seq,
        step,
        infos,
        rows,
        view,
        open: matches!(job, Job::Open(_)),
    }
}

/// The `Extensions.installed` value of the rows, with the words of each worked out.
pub(super) fn installed_of(rows: &[PageRow]) -> Vec<lco_api::mirror::ExtensionInfo> {
    rows.iter()
        .map(|r| {
            lco_api::fill::worded_extension(&lco_api::mirror::ExtensionInfo {
                id: r.id.clone(),
                name: r.name.clone(),
                version: r.version.clone(),
                author: r.author.clone(),
                summary: r.summary.clone(),
                kinds: r.kinds.clone(),
                state: r.state.clone(),
                enabled: r.enabled,
                bundled: r.bundled,
                // (what comes with Foyer is made by it)
                official: r.bundled,
                error: r.error.clone(),
                permissions: r
                    .permissions
                    .iter()
                    .map(|p| lco_api::mirror::PermissionItem {
                        id: p.id.clone(),
                        label: p.label.clone(),
                        detail: String::new(),
                        level: p.level.clone(),
                        granted: p.granted,
                    })
                    .collect(),
                has_settings: r.has_settings,
                attention: r.attention.clone(),
                ..Default::default()
            })
        })
        .collect()
}

/// How many extensions the folders hold: a folder with an `extension.toml`, one name counted once, as `discover` finds them.
fn installed_count(p: &HostPaths) -> usize {
    p.bundled
        .iter()
        .chain([&p.user])
        .chain(&p.extra)
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter(|e| e.path().join("extension.toml").is_file())
        .map(|e| e.file_name())
        .filter(|n| !n.to_string_lossy().starts_with('.'))
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

impl Live {
    /// The Extensions page opens, on the tab of the extension of this name or else the first one: the host stands (lazily) and reads
    /// what is installed.
    pub(super) fn ext_show(self: &Rc<Live>, name: &str) {
        let there = self
            .ext
            .rows
            .borrow()
            .iter()
            .any(|x| x.name == name && !x.official);
        self.ext.community.set(there);
        self.ext_put();
        self.ext_job(Job::Refresh);
    }

    /// `Extensions.installed`: first the official ones, which are always there (1.62), then those of the host. Each kind is a tab.
    pub(super) fn ext_put(&self) {
        let mut official = self.parts_ext_rows();
        let of_host = self.ext.rows.borrow().clone().into_iter();
        let (ours, community): (Vec<_>, Vec<_>) = of_host.partition(|x| x.official);
        official.extend(ours);
        let at = self.ext.community.get();
        self.put(
            "Extensions",
            "tabs",
            rows(vec![s("Official"), s("Community")]),
        );
        self.put("Extensions", "tab", n(f64::from(at)));
        let shown = if at { &community } else { &official };
        self.put("Extensions", "shown", shown.to_value());
        let all: Vec<_> = official.iter().chain(&community).cloned().collect();
        self.put("Extensions", "installed", all.to_value());
    }

    /// 1.62: a tab of the page: 0 the official ones, 1 those of the community.
    pub(super) fn ext_set_tab(&self, tab: i32) {
        self.ext.community.set(tab == 1);
        self.ext_put();
    }

    /// 1.33: the extension host, once it stands (None in a trial run and before `ext_started`).
    pub(super) fn ext_host(&self) -> Option<Arc<ExtHost>> {
        self.ext.host.borrow().clone()
    }

    fn ext_paths(&self) -> Option<HostPaths> {
        // a trial run (pictures, harnesses) never touches the user's extensions
        let frozen = std::env::var_os("LCO_FROZEN_NOW").is_some();
        (!self.trial && !frozen).then(HostPaths::from_env)
    }

    /// 1.33: whether any extension folder (the user's, an extra one, a bundled one) holds an extension, that is a
    /// subfolder with an `extension.toml`: a game's page stands the host for its Mods slot only then, so a console
    /// without extensions never pays for the host.
    pub(super) fn ext_installed_any(&self) -> bool {
        self.ext_paths().is_some_and(|p| installed_count(&p) > 0)
    }

    /// 1.47: the second line of the Extensions tile. The folders are counted once and the host's own list after that, so the
    /// tile never makes the host stand.
    pub(super) fn ext_blade(&self) -> String {
        let count = self.ext.count.get().unwrap_or_else(|| {
            let k = self.ext_paths().map_or(0, |p| installed_count(&p));
            self.ext.count.set(Some(k));
            k
        });
        lco_core::ui_words::extensions_count_text(count)
    }

    /// Runs a job: at once when the host stands, else after it has started.
    pub(super) fn ext_job(self: &Rc<Live>, job: Job) {
        let host = self.ext.host.borrow().clone();
        let Some(host) = host else {
            self.ext.queue.borrow_mut().push(job);
            self.ext_start();
            return;
        };
        let seq = self.ext.seq.get() + 1;
        self.ext.seq.set(seq);
        // a button may take as long as the extension likes: it has its own thread, the rest wait in line
        if matches!(job, Job::Press(..)) {
            let spawned = std::thread::Builder::new()
                .name("ext-press".into())
                .spawn(move || {
                    let d = run(&host, seq, &job);
                    post(move |l| l.ext_done(d));
                });
            if let Err(e) = spawned {
                tracing::warn!("extensions: no worker: {e}");
            }
            return;
        }
        let own = matches!(job, Job::Open(_) | Job::Save { .. } | Job::KeysInFile(..));
        let line = if own {
            &self.ext.tx_settings
        } else {
            &self.ext.tx
        };
        if let Some(tx) = line.borrow().as_ref()
            && tx.send((seq, job)).is_err()
        {
            tracing::warn!("extensions: the worker is gone");
        }
    }

    /// Makes the host on a worker (it takes its lock, opens state.db and scans the folders).
    fn ext_start(self: &Rc<Live>) {
        if self.ext.starting.get() {
            return;
        }
        let Some(paths) = self.ext_paths() else {
            self.ext.queue.borrow_mut().clear();
            return;
        };
        self.ext.starting.set(true);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let lutris = self.paths.data_dir.clone();
        let built = std::thread::Builder::new()
            .name("ext-start".into())
            .spawn(move || {
                let mut cfg = HostConfig::new(paths);
                // the console's state.db is the Org's and the Hub's to migrate: the host only reads and writes rows
                cfg.schema_owner = false;
                cfg.known_paths =
                    lco_ext::paths::discover_known_paths(home.as_deref(), Some(lutris.as_path()));
                // an extension added or removed on disk is noticed
                cfg.policy.watch = Some(Duration::from_secs(10));
                // keys live in the system keyring, as the Hub keeps them (never in trial: ext_paths is None there)
                cfg.secrets_primary = lco_ext::secret_service::SecretServiceStore::session();
                // 1.33 (extension protocol 1.2): the download queue, Nexus Mods and the Mods slot for extensions
                cfg.work = Some(Arc::new(super::ext_bridge::Bridge));
                let r = ExtHost::new(cfg).map(Arc::new).map_err(|e| e.to_string());
                post(move |l| l.ext_started(r));
            });
        if let Err(e) = built {
            self.ext.starting.set(false);
            tracing::warn!("extensions: no worker: {e}");
        }
    }

    fn ext_started(self: &Rc<Live>, r: Result<Arc<ExtHost>, String>) {
        self.ext.starting.set(false);
        match r {
            Ok(host) => {
                // a sender is kept only when its worker stands: else a job would be lost without a word
                let line = |name: &str| {
                    let (tx, rx) = mpsc::channel::<(u64, Job)>();
                    let h = host.clone();
                    std::thread::Builder::new()
                        .name(name.into())
                        .spawn(move || {
                            while let Ok((seq, job)) = rx.recv() {
                                let d = run(&h, seq, &job);
                                post(move |l| l.ext_done(d));
                            }
                        })
                        .map(|_| tx)
                        .map_err(|e| tracing::warn!("extensions: no worker: {e}"))
                        .ok()
                };
                *self.ext.tx.borrow_mut() = line("ext-job");
                *self.ext.tx_settings.borrow_mut() = line("ext-settings");
                *self.ext.host.borrow_mut() = Some(host);
                let mut q = std::mem::take(&mut *self.ext.queue.borrow_mut());
                if q.is_empty() {
                    q.push(Job::Refresh);
                }
                for j in q {
                    self.ext_job(j);
                }
                self.mods_host_stood();
                self.mods_menu_host(true);
                // mod files that were downloaded while no host stood
                self.modman_due();
            }
            Err(e) => {
                tracing::error!("extensions are off: {e}");
                self.mods_host_failed();
                self.mods_menu_host(false);
                self.ext.queue.borrow_mut().clear();
                let note = format!("Extensions are off: {e}");
                self.put("Extensions", "host-state", s("off"));
                self.put("Extensions", "host-note", s(&note));
                // a theme that does not draw the banner still shows this line (as the Hub does)
                self.put("Extensions", "last-error", s(&note));
                self.put(
                    "Extensions",
                    "empty-text",
                    s(&lco_core::ui_words::extensions_empty_text(&note, "off")),
                );
                self.toast(&note);
            }
        }
    }

    fn ext_done(self: &Rc<Live>, d: Done) {
        // the page that was read is always applied (a slow Open must not lose to a fast button); the list of
        // extensions only when it is not older than the one on display
        // (a view of an extension the same job found gone, as after Remove, is dropped)
        if let Some((id, view)) = d.view
            && d.infos.iter().any(|i| i.id == id)
        {
            self.ext_view(&id, view, d.open);
        }
        if d.seq >= self.ext.applied.get() {
            self.ext.applied.set(d.seq);
            let installed = installed_of(&d.rows);
            let managers = (d.infos.iter())
                .filter(|i| i.kinds.iter().any(|k| k == "mods"))
                .map(|i| (i.id.clone(), i.enabled))
                .collect();
            let count = Some(d.infos.len());
            *self.ext.infos.borrow_mut() = d.infos;
            if self.ext.count.replace(count) != count {
                self.channels();
            }
            self.mods_managers_now(managers);
            *self.ext.rows.borrow_mut() = installed;
            self.ext_put();
            self.put("Extensions", "host-state", s("on"));
            self.put("Extensions", "host-note", s(""));
            self.put(
                "Extensions",
                "empty-text",
                s(&lco_core::ui_words::extensions_empty_text("", "on")),
            );
            // the extension of the open page is gone (removed, or taken off the disk): back out
            let gone = self
                .ext
                .form
                .borrow()
                .as_ref()
                .is_some_and(|v| !self.ext.infos.borrow().iter().any(|i| i.id == v.id));
            if gone {
                // under another page: B passes it by (`properties_again`)
                let front = self.on_ext();
                *self.ext.form.borrow_mut() = None;
                if front {
                    self.back();
                }
            }
        }
        match d.step {
            Step::Said(t) => self.toast(&t),
            Step::Failed(t) => self.toast(&t),
            Step::Ask(a) => {
                self.ask("ext-consent", &a.title, &a.body, &["Allow", "Cancel"]);
                *self.ext.asked.borrow_mut() = Some(a);
            }
            Step::Command(a) => {
                let old = if a.old.is_empty() {
                    "(nothing)".to_string()
                } else {
                    page::cut(&a.old, 200)
                };
                let body = format!(
                    "{}\n\n{}\nWas: {}\nNow: {}\n{}",
                    a.body,
                    page::cut(&a.label, 80),
                    old,
                    page::cut(&a.new, 300),
                    a.source
                );
                self.ask("ext-command", a.title, &body, &["Save", "Cancel"]);
                *self.ext.command.borrow_mut() = Some(a);
            }
            Step::Nothing => {}
        }
    }

    /// The settings page was read: it opens, or it is made again with what is stored now.
    fn ext_view(self: &Rc<Live>, id: &str, view: Option<SettingsView>, opening: bool) {
        match view {
            Some(v) => {
                let here = self.ext_form_ready(&format!("ext:{id}"));
                let from = self.ext.open_from.borrow_mut().take();
                let top = self.top();
                let still = from.is_some_and(|f| f == (top.route.clone(), top.params.clone()));
                if opening && !(here && self.on_ext()) && still {
                    *self.ext.form.borrow_mut() = Some(v);
                    self.sound("page-in");
                    self.go("properties", &format!("ext:{id}"), "");
                } else if here {
                    *self.ext.form.borrow_mut() = Some(v);
                    if self.on_ext() {
                        self.ext_form_show();
                    }
                }
            }
            None if opening => self.toast("This extension has no settings"),
            None => {}
        }
    }

    // ----- the callbacks of the Extensions global -----

    /// 1.62: A on an entry: `ExtensionInfo.action`.
    pub(super) fn ext_activate(self: &Rc<Live>, id: &str) {
        let on = self
            .ext
            .rows
            .borrow()
            .iter()
            .find(|x| x.id == id)
            .map(|x| x.enabled);
        self.ext_set_enabled(id, !on.unwrap_or(true));
    }

    pub(super) fn ext_set_enabled(self: &Rc<Live>, id: &str, on: bool) {
        // (a theme that knows no official ones switches them: they have no switch, but a page)
        if self.parts_ext_open(id) {
            return;
        }
        self.ext_job(Job::Enable(id.into(), on));
    }

    pub(super) fn ext_reload(self: &Rc<Live>) {
        self.ext_job(Job::Reload);
    }

    /// Asks before it removes anything; a bundled extension stays.
    pub(super) fn ext_remove(self: &Rc<Live>, id: &str) {
        if self.parts_ext_remove(id) {
            return;
        }
        let q = page::remove_question(&self.ext.infos.borrow(), id);
        let Some((title, body, button)) = q else {
            return;
        };
        *self.ext.removing.borrow_mut() = id.into();
        self.ask("ext-remove", &title, body, &[button, "Cancel"]);
    }

    /// The settings page of an extension: read on the worker, then opened (or "no settings" said).
    pub(super) fn ext_open_settings(self: &Rc<Live>, id: &str) {
        if self.parts_ext_open(id) {
            return;
        }
        if self.ext.infos.borrow().iter().any(|i| i.id == id) {
            let top = self.top();
            *self.ext.open_from.borrow_mut() = Some((top.route, top.params));
            self.ext_job(Job::Open(id.into()));
        }
    }

    /// The answer of "ext-consent" and "ext-remove" (called from `answered`).
    pub(super) fn ext_answered(self: &Rc<Live>, id: &str, yes: bool) {
        match id {
            "ext-consent" => {
                let Some(a) = self.ext.asked.borrow_mut().take() else {
                    return;
                };
                self.ext_job(if yes {
                    Job::Allow(a.id, a.shown)
                } else {
                    Job::Refuse(a.id)
                });
            }
            "ext-command" => {
                let Some(a) = self.ext.command.borrow_mut().take() else {
                    return;
                };
                if yes {
                    self.ext_job(Job::Save {
                        id: a.id,
                        key: a.key,
                        value: serde_json::json!(a.new),
                        confirmed: true,
                    });
                } else {
                    // the page shows what is stored
                    self.ext_job(Job::Open(a.id));
                }
            }
            "ext-remove" => {
                let id = std::mem::take(&mut *self.ext.removing.borrow_mut());
                if yes && !id.is_empty() {
                    self.ext_job(Job::Remove(id));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "ext_tests.rs"]
mod tests;
