//! The Secret Service backend against a STAND-IN `org.freedesktop.secrets` on a private
//! `dbus-daemon` (no real keyring, no real bus). The stand-in keeps items in memory, can start
//! locked (then asks for a prompt), and records what it was asked.

mod common;
use common::*;
use lco_ext::secret_service::SecretServiceStore;
use lco_ext::secrets::{SecretError, SecretStore};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Type, Value};

#[derive(Debug, serde::Serialize, serde::Deserialize, Type)]
struct Secret {
    session: OwnedObjectPath,
    parameters: Vec<u8>,
    value: Vec<u8>,
    content_type: String,
}

struct StoredItem {
    attrs: HashMap<String, String>,
    label: String,
    value: Vec<u8>,
}

#[derive(Default)]
struct Mock {
    locked: bool,
    items: BTreeMap<String, StoredItem>,
    next: u32,
    prompts: u32,
    /// the prompt never completes (a user who walked away)
    hang_prompt: bool,
    sessions: Vec<String>,
}
type Shared = Arc<Mutex<Mock>>;

const COLL: &str = "/org/freedesktop/secrets/collection/default";

struct Svc(Shared);
#[zbus::interface(name = "org.freedesktop.Secret.Service")]
impl Svc {
    fn open_session(
        &self,
        algorithm: String,
        _input: Value<'_>,
    ) -> zbus::fdo::Result<(OwnedValue, OwnedObjectPath)> {
        if algorithm != "plain" {
            return Err(zbus::fdo::Error::NotSupported(algorithm));
        }
        let mut m = self.0.lock().unwrap();
        let p = format!("/org/freedesktop/secrets/session/s{}", m.sessions.len() + 1);
        m.sessions.push(p.clone());
        Ok((
            Value::from("").try_into().unwrap(),
            OwnedObjectPath::try_from(p).unwrap(),
        ))
    }
    fn search_items(
        &self,
        attributes: HashMap<String, String>,
    ) -> (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) {
        let m = self.0.lock().unwrap();
        let hits: Vec<OwnedObjectPath> = m
            .items
            .iter()
            .filter(|(_, i)| attributes.iter().all(|(k, v)| i.attrs.get(k) == Some(v)))
            .map(|(p, _)| OwnedObjectPath::try_from(p.clone()).unwrap())
            .collect();
        if m.locked {
            (vec![], hits)
        } else {
            (hits, vec![])
        }
    }
    fn unlock(&self, objects: Vec<OwnedObjectPath>) -> (Vec<OwnedObjectPath>, OwnedObjectPath) {
        if self.0.lock().unwrap().locked {
            (vec![], OwnedObjectPath::try_from("/prompt/p1").unwrap())
        } else {
            (objects, OwnedObjectPath::try_from("/").unwrap())
        }
    }
    fn read_alias(&self, name: String) -> OwnedObjectPath {
        OwnedObjectPath::try_from(if name == "default" { COLL } else { "/" }).unwrap()
    }
}

struct Coll(Shared);
#[zbus::interface(name = "org.freedesktop.Secret.Collection")]
impl Coll {
    async fn create_item(
        &self,
        properties: HashMap<String, OwnedValue>,
        secret: Secret,
        replace: bool,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> zbus::fdo::Result<(OwnedObjectPath, OwnedObjectPath)> {
        let attrs: HashMap<String, String> = properties
            .get("org.freedesktop.Secret.Item.Attributes")
            .and_then(|v| HashMap::<String, String>::try_from(v.try_clone().ok()?).ok())
            .unwrap_or_default();
        let label: String = properties
            .get("org.freedesktop.Secret.Item.Label")
            .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
            .unwrap_or_default();
        let path = {
            let mut m = self.0.lock().unwrap();
            if m.locked {
                return Err(zbus::fdo::Error::Failed("the collection is locked".into()));
            }
            let same = m
                .items
                .iter()
                .find(|(_, i)| i.attrs == attrs)
                .map(|(p, _)| p.clone());
            let path = match (same, replace) {
                (Some(p), true) => p,
                _ => {
                    m.next += 1;
                    format!("{COLL}/{}", m.next)
                }
            };
            m.items.insert(
                path.clone(),
                StoredItem {
                    attrs,
                    label,
                    value: secret.value,
                },
            );
            path
        };
        let _ = server
            .at(path.as_str(), Item(self.0.clone(), path.clone()))
            .await;
        Ok((
            OwnedObjectPath::try_from(path).unwrap(),
            OwnedObjectPath::try_from("/").unwrap(),
        ))
    }
}

struct Item(Shared, String);
#[zbus::interface(name = "org.freedesktop.Secret.Item")]
impl Item {
    fn get_secret(&self, _session: OwnedObjectPath) -> zbus::fdo::Result<Secret> {
        let m = self.0.lock().unwrap();
        let i = m
            .items
            .get(&self.1)
            .ok_or_else(|| zbus::fdo::Error::Failed("gone".into()))?;
        Ok(Secret {
            session: OwnedObjectPath::try_from("/org/freedesktop/secrets/session/s1").unwrap(),
            parameters: vec![],
            value: i.value.clone(),
            content_type: "text/plain".into(),
        })
    }
    async fn delete(&self, #[zbus(object_server)] server: &zbus::ObjectServer) -> OwnedObjectPath {
        self.0.lock().unwrap().items.remove(&self.1);
        let _ = server.remove::<Item, _>(self.1.as_str()).await;
        OwnedObjectPath::try_from("/").unwrap()
    }
    #[zbus(property)]
    fn attributes(&self) -> HashMap<String, String> {
        self.0
            .lock()
            .unwrap()
            .items
            .get(&self.1)
            .map(|i| i.attrs.clone())
            .unwrap_or_default()
    }
}

struct SessionObj;
#[zbus::interface(name = "org.freedesktop.Secret.Session")]
impl SessionObj {
    fn close(&self) {}
}

struct PromptObj(Shared);
#[zbus::interface(name = "org.freedesktop.Secret.Prompt")]
impl PromptObj {
    async fn prompt(
        &self,
        _window_id: String,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        {
            let mut m = self.0.lock().unwrap();
            m.prompts += 1;
            if m.hang_prompt {
                return Ok(());
            }
            m.locked = false;
        }
        Self::completed(&emitter, false, Value::from("")).await?;
        Ok(())
    }
    #[zbus(signal)]
    async fn completed(
        emitter: &SignalEmitter<'_>,
        dismissed: bool,
        result: Value<'_>,
    ) -> zbus::Result<()>;
}

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

fn start_bus(dir: &std::path::Path) -> (Daemon, String) {
    let conf = dir.join("bus.conf");
    let sock = dir.join("bus.sock");
    std::fs::write(
        &conf,
        format!(
            "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
\"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\"><busconfig><type>session</type>\
<listen>unix:path={}</listen><auth>EXTERNAL</auth><policy context=\"default\">\
<allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/><allow own=\"*\"/>\
</policy></busconfig>",
            sock.display()
        ),
    )
    .unwrap();
    let mut child = Command::new("dbus-daemon")
        .arg("--nofork")
        .arg(format!("--config-file={}", conf.display()))
        .arg("--print-address=1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("dbus-daemon must be installed to test the Secret Service backend");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    (Daemon(child), line.trim().to_owned())
}

/// A private bus with the stand-in service on it. Keep the returned values alive.
struct Rig {
    _daemon: Daemon,
    _rt: tokio::runtime::Runtime,
    _conn: zbus::Connection,
    _dir: tempfile::TempDir,
    addr: String,
    mock: Shared,
}

const LOAD: std::time::Duration = std::time::Duration::from_secs(15);

fn rig(locked: bool) -> Rig {
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (daemon, addr) = start_bus(dir.path());
    serve_on(daemon, dir, addr, locked)
}

/// Put the stand-in service on a bus that is already running.
fn serve_on(daemon: Daemon, dir: tempfile::TempDir, addr: String, locked: bool) -> Rig {
    let mock: Shared = Arc::new(Mutex::new(Mock {
        locked,
        ..Default::default()
    }));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let conn = rt.block_on(async {
        let c = zbus::connection::Builder::address(addr.as_str())
            .unwrap()
            .name("org.freedesktop.secrets")
            .unwrap()
            .serve_at("/org/freedesktop/secrets", Svc(mock.clone()))
            .unwrap()
            .serve_at(COLL, Coll(mock.clone()))
            .unwrap()
            .serve_at("/prompt/p1", PromptObj(mock.clone()))
            .unwrap();
        let c = (1..=8).fold(c, |c, i| {
            c.serve_at(format!("/org/freedesktop/secrets/session/s{i}"), SessionObj)
                .unwrap()
        });
        c.build().await.unwrap()
    });
    Rig {
        _daemon: daemon,
        _rt: rt,
        _conn: conn,
        _dir: dir,
        addr,
        mock,
    }
}

#[test]
fn keys_are_saved_read_replaced_listed_and_deleted_through_the_service() {
    let r = rig(false);
    let s = SecretServiceStore::at_address(&r.addr);
    assert!(s.wait_ready(LOAD));
    assert!(s.available());
    assert_eq!(s.name(), "system keyring");
    assert_eq!(s.get("t.ext", "api_key").unwrap(), None);
    s.set("t.ext", "api_key", "s3cret-value-1").unwrap();
    s.set("t.ext", "other", "x").unwrap();
    assert_eq!(
        s.get("t.ext", "api_key").unwrap().as_deref(),
        Some("s3cret-value-1")
    );
    assert_eq!(
        s.keys("t.ext").unwrap(),
        vec!["api_key".to_string(), "other".to_string()]
    );
    assert!(
        s.keys("t.else").unwrap().is_empty(),
        "another extension has no keys"
    );
    // replacing keeps one item
    s.set("t.ext", "api_key", "s3cret-value-2").unwrap();
    assert_eq!(
        s.get("t.ext", "api_key").unwrap().as_deref(),
        Some("s3cret-value-2")
    );
    {
        let m = r.mock.lock().unwrap();
        assert_eq!(m.items.len(), 2);
        // attributes name the app, the extension and the key; the value is only in the secret
        for i in m.items.values() {
            assert_eq!(i.attrs["application"], "lutris-console");
            let all = format!("{} {:?}", i.label, i.attrs);
            assert!(
                !all.contains("s3cret"),
                "the value leaked into the label or attributes: {all}"
            );
        }
    }
    // a new store (a restart) learns the key names from the service
    let s2 = SecretServiceStore::at_address(&r.addr);
    assert!(s2.wait_ready(LOAD));
    assert_eq!(
        s2.keys("t.ext").unwrap(),
        vec!["api_key".to_string(), "other".to_string()]
    );
    assert_eq!(s2.get("t.ext", "other").unwrap().as_deref(), Some("x"));
    // delete
    s.delete("t.ext", "api_key").unwrap();
    assert_eq!(s.get("t.ext", "api_key").unwrap(), None);
    assert_eq!(s.keys("t.ext").unwrap(), vec!["other".to_string()]);
    assert_eq!(r.mock.lock().unwrap().items.len(), 1);
    // deleting what is not there is fine
    s.delete("t.ext", "api_key").unwrap();
}

/// r2a-xd1-12: `get` waits up to 120 s for the user; the call that asked it gave up long before,
/// and its retry raised a second prompt. A second `get` for a key whose first is still waiting
/// answers `Unavailable` at once and asks nothing.
#[test]
fn a_second_get_for_a_key_that_is_waiting_on_a_prompt_raises_no_second_prompt() {
    let r = rig(false);
    let s = SecretServiceStore::at_address(&r.addr);
    assert!(s.wait_ready(LOAD));
    s.set("t.ext", "k", "v1").unwrap();
    {
        let mut m = r.mock.lock().unwrap();
        m.locked = true;
        m.hang_prompt = true;
    }
    let first = s.clone();
    std::thread::spawn(move || {
        // waits for a prompt nobody answers; it ends with the process
        let _ = first.get("t.ext", "k");
    });
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while r.mock.lock().unwrap().prompts == 0 {
        assert!(std::time::Instant::now() < end, "the first get never asked");
        std::thread::sleep(Duration::from_millis(10));
    }
    let t = std::time::Instant::now();
    let second = s.get("t.ext", "k");
    assert!(
        matches!(second, Err(lco_ext::secrets::SecretError::Unavailable)),
        "{second:?}"
    );
    assert!(t.elapsed() < Duration::from_secs(1), "answered at once");
    assert_eq!(r.mock.lock().unwrap().prompts, 1, "no second prompt");
    // another key is not held up by it
    assert_eq!(s.get("t.ext", "other").unwrap(), None);
}

/// r2a-xd1-12 (rest): the first `get` also ends when the call it belongs to is cancelled, instead of waiting out
/// the prompt's 120 s.
#[test]
fn a_get_that_waits_on_a_prompt_ends_when_the_call_is_cancelled() {
    let r = rig(false);
    let s = SecretServiceStore::at_address(&r.addr);
    assert!(s.wait_ready(LOAD));
    s.set("t.ext", "k", "v1").unwrap();
    {
        let mut m = r.mock.lock().unwrap();
        m.locked = true;
        m.hang_prompt = true;
    }
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let c2 = cancel.clone();
    let mock = r.mock.clone();
    let setter = std::thread::spawn(move || {
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while mock.lock().unwrap().prompts == 0 && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        c2.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let t = std::time::Instant::now();
    let got = s.get_unless("t.ext", "k", &|| {
        cancel.load(std::sync::atomic::Ordering::SeqCst)
    });
    setter.join().unwrap();
    assert!(matches!(got, Err(SecretError::Unavailable)), "{got:?}");
    assert!(
        t.elapsed() < Duration::from_secs(10),
        "ended long before the 120 s wait: {:?}",
        t.elapsed()
    );
    assert_eq!(r.mock.lock().unwrap().prompts, 1, "it did ask once");
    // and the key is free again: no leftover 'waiting' mark
    r.mock.lock().unwrap().hang_prompt = false;
    r.mock.lock().unwrap().locked = false;
    assert_eq!(s.get("t.ext", "k").unwrap().as_deref(), Some("v1"));
}

#[test]
fn a_locked_wallet_is_unlocked_through_its_prompt() {
    let r = rig(true);
    let s = SecretServiceStore::at_address(&r.addr);
    assert!(s.wait_ready(LOAD));
    assert!(s.available());
    s.set("t.ext", "k", "v1").unwrap();
    assert_eq!(r.mock.lock().unwrap().prompts, 1, "one unlock prompt");
    assert_eq!(s.get("t.ext", "k").unwrap().as_deref(), Some("v1"));
    // locked again (the wallet timed out): reading asks again and works
    r.mock.lock().unwrap().locked = true;
    assert_eq!(s.get("t.ext", "k").unwrap().as_deref(), Some("v1"));
    assert_eq!(r.mock.lock().unwrap().prompts, 2);
}

#[test]
fn no_service_on_the_bus_means_unavailable_and_nothing_is_saved() {
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (_daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address(&addr);
    assert!(!s.wait_ready(LOAD));
    assert!(!s.available());
    assert!(matches!(
        s.set("t.ext", "k", "v"),
        Err(SecretError::Unavailable)
    ));
    assert!(matches!(s.get("t.ext", "k"), Err(SecretError::Unavailable)));
    assert!(s.keys("t.ext").unwrap().is_empty());
    // a bus address that does not exist at all
    let s = SecretServiceStore::at_address("unix:path=/nonexistent/lco-ss.sock");
    assert!(!s.wait_ready(LOAD));
    assert!(!s.available());
}

#[test]
fn the_host_keeps_an_extensions_key_in_the_service_under_its_namespace() {
    let r = rig(false);
    let store = SecretServiceStore::at_address(&r.addr);
    let st = store.clone();
    assert!(store.wait_ready(LOAD));
    let e = env_with(move |c| c.secrets_primary = st);
    fake("t.sec")
        .tail("[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n")
        .activate(&e);
    assert!(e.host.secret_store().available());
    e.host
        .set_setting("t.sec", "k", json!("host-secret-9"))
        .unwrap();
    {
        let m = r.mock.lock().unwrap();
        assert_eq!(m.items.len(), 1);
        let i = m.items.values().next().unwrap();
        assert_eq!(
            i.attrs["extension"], "t.sec@user",
            "a user folder's keys are kept apart"
        );
        assert_eq!(i.attrs["key"], "k");
        assert_eq!(i.value, b"host-secret-9");
    }
    // nothing was written to the private file
    assert!(!e.paths.config_root.join("secrets").exists());
    assert!(
        e.host
            .settings_form("t.sec")
            .unwrap()
            .iter()
            .any(|row| row.secret_set),
        "the settings page shows the key as set"
    );
}

#[test]
fn availability_and_key_names_never_wait_on_a_bus_that_does_not_answer() {
    // a bus that accepts the connection and never speaks: the first load hangs
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let sock = dir.path().join("mute.sock");
    let _l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    let s = SecretServiceStore::at_address(&format!("unix:path={}", sock.display()));
    let t = std::time::Instant::now();
    for _ in 0..50 {
        assert!(!s.available());
        assert!(s.keys("t.ext").unwrap().is_empty());
    }
    assert!(
        t.elapsed() < std::time::Duration::from_millis(500),
        "the UI-path calls waited on the bus: {:?}",
        t.elapsed()
    );
}

#[test]
fn a_keyring_that_starts_later_is_found_when_a_key_is_saved() {
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address(&addr);
    assert!(!s.wait_ready(LOAD));
    assert!(!s.available());
    let r = serve_on(daemon, dir, addr, false);
    s.set("t.ext", "k", "v").unwrap();
    assert!(s.available());
    assert_eq!(s.get("t.ext", "k").unwrap().as_deref(), Some("v"));
    assert_eq!(r.mock.lock().unwrap().items.len(), 1);
}

#[test]
fn a_keyring_that_starts_late_is_found_without_a_save_and_delete_reaches_it() {
    // r2a-xd1-5: the first load found no service; nothing retried it, so `get` said unavailable,
    // `keys` stayed empty and `delete` did nothing until a key was saved again
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address(&addr);
    assert!(!s.wait_ready(LOAD));
    // an item that is already in the keyring when it comes up
    let r = serve_on(daemon, dir, addr, false);
    let other = SecretServiceStore::at_address(&r.addr);
    other.set("t.late@user", "k", "seeded").unwrap();
    // no set: the background retry (or a get) finds the service
    assert!(
        wait_until(Duration::from_secs(20), || s.available()),
        "the service was never found"
    );
    assert_eq!(
        s.get("t.late@user", "k").unwrap().as_deref(),
        Some("seeded")
    );
    assert_eq!(s.keys("t.late@user").unwrap(), vec!["k".to_string()]);
    s.delete("t.late@user", "k").unwrap();
    assert!(r.mock.lock().unwrap().items.is_empty());
}

#[test]
fn a_get_asks_again_and_a_delete_without_a_keyring_is_an_error() {
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address(&addr);
    assert!(!s.wait_ready(LOAD));
    assert!(matches!(
        s.delete("t.ext", "k"),
        Err(SecretError::Unavailable)
    ));
    let _r = serve_on(daemon, dir, addr, false);
    // the get itself retries (no background wait, no set)
    assert!(
        wait_until(Duration::from_secs(20), || s.get("t.ext", "k").is_ok()),
        "get never reached the late service"
    );
}

static FAST_PAUSES: [Duration; 3] = [
    Duration::from_millis(20),
    Duration::from_millis(20),
    Duration::from_millis(20),
];

#[test]
fn the_background_retries_end_after_the_last_pause() {
    // NEW-keyring-idle-retry: a machine with no keyring must not wake up once a minute for the
    // whole run of the app
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (_daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address_with_pauses(&addr, &FAST_PAUSES);
    // the first try and one after each pause
    assert!(
        wait_until(Duration::from_secs(20), || s.load_count() >= 4),
        "the retries never ran: {}",
        s.load_count()
    );
    // nothing more happens (a wait for something that must not occur: 10 pauses' worth)
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(s.load_count(), 4, "the loader went on after its last pause");
    assert!(!s.available());
}

#[test]
fn a_caller_never_runs_the_bus_call_on_its_own_thread() {
    // NEW-keyring-idle-retry: get and delete asked the bus on the caller's thread (up to the
    // 10 s call limit); now the caller waits for a thread of its own, for at most 2.5 s
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (_daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address_with_pauses(&addr, &[]);
    assert!(!s.wait_ready(LOAD));
    assert!(wait_until(Duration::from_secs(5), || s.load_count() == 1));
    let before = s.load_count();
    assert!(!s.reconnect(), "no service on the bus");
    assert_eq!(s.load_count(), before + 1, "reconnect asks the bus again");
    assert_eq!(s.last_loader(), "lco-secrets-retry");
    assert!(matches!(
        s.delete("t.ext", "k"),
        Err(SecretError::Unavailable)
    ));
}

fn host_with_keyring(
    store: Arc<SecretServiceStore>,
    id: &str,
    secret_setting: bool,
) -> (Env, std::path::PathBuf) {
    let st = store.clone();
    let e = env_with(move |c| c.secrets_primary = st);
    let f = if secret_setting {
        fake(id).tail("[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n")
    } else {
        fake(id)
    };
    let d = f.install(&e);
    (e, d)
}

fn keyring_toasts(e: &Env) -> Vec<String> {
    e.host
        .drain_events()
        .into_iter()
        .filter_map(|x| match x {
            lco_ext::HostEvent::Toast { text, level, .. } if text.contains("keyring") => {
                assert_eq!(level, "warn");
                Some(text)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn removing_an_extension_says_so_when_the_keyring_could_not_be_reached() {
    // r2a-xd1-5-remove: its keys may still be in the keyring and the user was not told
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address_with_pauses(&addr, &[]);
    assert!(!s.wait_ready(LOAD));
    // an extension without a secret setting has nothing to leave behind: no warning
    let (e, _) = host_with_keyring(s.clone(), "t.nokey", false);
    e.host.remove("t.nokey", false).unwrap();
    assert!(keyring_toasts(&e).is_empty());
    // one with a secret setting may have: the user is told
    let (e, _) = host_with_keyring(s.clone(), "t.rmk", true);
    e.host.remove("t.rmk", false).unwrap();
    let t = keyring_toasts(&e);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(t[0].contains("t.rmk"), "{t:?}");
    drop((daemon, e));
}

#[test]
fn removing_an_extension_finds_a_keyring_that_started_after_the_app() {
    // r2a-xd1-5-remove: the key names are only known once the keyring answered; removal asks again
    let dir = tempfile::Builder::new()
        .prefix("lco-ss-")
        .tempdir_in(scratch())
        .unwrap();
    let (daemon, addr) = start_bus(dir.path());
    let s = SecretServiceStore::at_address_with_pauses(&addr, &[]);
    assert!(!s.wait_ready(LOAD));
    let (e, _) = host_with_keyring(s.clone(), "t.late2", true);
    let r = serve_on(daemon, dir, addr, false);
    SecretServiceStore::at_address(&r.addr)
        .set("t.late2@user", "k", "seeded")
        .unwrap();
    assert_eq!(r.mock.lock().unwrap().items.len(), 1);
    assert!(!s.available(), "the store has not looked again yet");
    e.host.remove("t.late2", false).unwrap();
    assert!(
        r.mock.lock().unwrap().items.is_empty(),
        "the key stayed in the keyring"
    );
    assert!(keyring_toasts(&e).is_empty(), "nothing was left behind");
}
