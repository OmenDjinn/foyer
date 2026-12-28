//! The Secret Service backend (`org.freedesktop.secrets`: KWallet's ksecretd, GNOME Keyring,
//! KeePassXC). Keys of extensions are items in the default collection with the attributes
//! `application = lutris-console`, `extension = <namespace>`, `key = <name>`.
//!
//! The session uses the `plain` algorithm: the secret travels over the user's own session bus,
//! which only that user (and root) can read. Values are never logged; only names are cached.
//!
//! The store is blocking and runs its D-Bus calls on a private one-thread tokio runtime. A call
//! may wait for the wallet's unlock prompt (up to [`PROMPT_TIMEOUT`]), so it must not be made
//! from the UI thread: `available()` and `keys()` answer from a cache that a background thread
//! fills at start, so the settings page and `info` never wait on the bus. `get` and `set` do wait;
//! the app saves a secret setting on a worker thread (`hub_ext.rs`, `ExtBg::Setting`).

use crate::secrets::{SecretError, SecretStore};
use futures_lite::StreamExt;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::Future;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Type, Value};

pub const APPLICATION: &str = "lutris-console";
/// One bus call (the wallet answers in milliseconds; this bounds a dead service).
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// A call that waits for the user to unlock the wallet.
pub const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);
/// How long `get` and `set` wait for the first load.
const FIRST_LOAD_WAIT: Duration = Duration::from_millis(2500);
/// A call that finds no keyring asks the bus again, but not more often than this.
const RETRY_MIN: Duration = Duration::from_secs(2);
/// The background retry after a failed load: the pauses between tries. After the last try the
/// thread ends (no idle wake-up for the whole run on a machine without a keyring); a keyring that
/// starts after that is found by the next `get`, `delete` or `set`, which ask again.
const RETRY_PAUSES: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

#[derive(Debug, serde::Serialize, serde::Deserialize, Type)]
struct Secret {
    session: OwnedObjectPath,
    parameters: Vec<u8>,
    value: Vec<u8>,
    content_type: String,
}

#[zbus::proxy(
    interface = "org.freedesktop.Secret.Service",
    default_service = "org.freedesktop.secrets",
    default_path = "/org/freedesktop/secrets"
)]
trait Service {
    fn open_session(
        &self,
        algorithm: &str,
        input: &Value<'_>,
    ) -> zbus::Result<(OwnedValue, OwnedObjectPath)>;
    fn search_items(
        &self,
        attributes: HashMap<&str, &str>,
    ) -> zbus::Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>)>;
    fn unlock(
        &self,
        objects: Vec<ObjectPath<'_>>,
    ) -> zbus::Result<(Vec<OwnedObjectPath>, OwnedObjectPath)>;
    fn read_alias(&self, name: &str) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.Secret.Session",
    default_service = "org.freedesktop.secrets"
)]
trait Session {
    fn close(&self) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "org.freedesktop.Secret.Collection",
    default_service = "org.freedesktop.secrets"
)]
trait Collection {
    fn create_item(
        &self,
        properties: HashMap<&str, Value<'_>>,
        secret: &Secret,
        replace: bool,
    ) -> zbus::Result<(OwnedObjectPath, OwnedObjectPath)>;
}

#[zbus::proxy(
    interface = "org.freedesktop.Secret.Item",
    default_service = "org.freedesktop.secrets"
)]
trait Item {
    fn get_secret(&self, session: &ObjectPath<'_>) -> zbus::Result<Secret>;
    fn delete(&self) -> zbus::Result<OwnedObjectPath>;
    #[zbus(property)]
    fn attributes(&self) -> zbus::Result<HashMap<String, String>>;
}

#[zbus::proxy(
    interface = "org.freedesktop.Secret.Prompt",
    default_service = "org.freedesktop.secrets"
)]
trait Prompt {
    fn prompt(&self, window_id: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    fn completed(&self, dismissed: bool, result: OwnedValue) -> zbus::Result<()>;
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("lco-secrets")
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

fn block<T>(
    limit: Duration,
    f: impl Future<Output = Result<T, SecretError>>,
) -> Result<T, SecretError> {
    runtime().block_on(async {
        tokio::time::timeout(limit, f)
            .await
            .unwrap_or_else(|_| Err(SecretError::Io("the keyring did not answer in time".into())))
    })
}

/// [`block`] that also ends, with `Unavailable`, within 50 ms of `cancelled()` turning true. The future is dropped,
/// so the prompt call is abandoned (the wallet's own dialog may stay until the user closes it).
fn block_unless<T>(
    limit: Duration,
    cancelled: &dyn Fn() -> bool,
    f: impl Future<Output = Result<T, SecretError>>,
) -> Result<T, SecretError> {
    runtime().block_on(async {
        let mut f = Box::pin(f);
        let started = std::time::Instant::now();
        loop {
            match tokio::time::timeout(Duration::from_millis(50), &mut f).await {
                Ok(r) => return r,
                Err(_) if cancelled() => return Err(SecretError::Unavailable),
                Err(_) if started.elapsed() >= limit => {
                    return Err(SecretError::Io("the keyring did not answer in time".into()));
                }
                Err(_) => {}
            }
        }
    })
}

fn io<E: std::fmt::Display>(e: E) -> SecretError {
    // zbus errors carry names and texts of the service, never a secret
    SecretError::Io(e.to_string())
}

fn none_path(p: &OwnedObjectPath) -> bool {
    p.as_str() == "/"
}

/// What the background load learned: the names of the keys per namespace.
#[derive(Default)]
struct Names {
    loaded: bool,
    connected: bool,
    /// When the last load started (a retry waits at least [`RETRY_MIN`] after it).
    last_try: Option<std::time::Instant>,
    /// A load is running (on the first thread or a retry thread): one at a time.
    loading: bool,
    /// How many loads have run, and the name of the thread that ran the last one (tests check
    /// that a caller never runs a bus call on its own thread and that the retries end).
    loads: usize,
    last_loader: String,
    by_ns: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Clone)]
pub struct SecretServiceStore {
    /// `None`: the session bus (the app). `Some`: an explicit bus address (tests).
    address: Option<String>,
    names: Arc<(Mutex<Names>, Condvar)>,
    /// The `get`s that are waiting right now, by key: a second `get` for the same key while the
    /// first waits for the user to unlock the wallet does not raise a second prompt (r2a-xd1-12).
    reading: Arc<Mutex<BTreeSet<(String, String)>>>,
}

/// Takes the key out of `reading` when the `get` ends, however it ends.
struct ReadingGuard(Arc<Mutex<BTreeSet<(String, String)>>>, (String, String));
impl Drop for ReadingGuard {
    fn drop(&mut self) {
        self.0.lock().unwrap().remove(&self.1);
    }
}

impl SecretServiceStore {
    /// The user's session bus. Starts a background load of the key names (no secrets are read).
    pub fn session() -> Arc<SecretServiceStore> {
        Self::start(None)
    }

    /// A bus at `address` (a private bus in tests).
    pub fn at_address(address: &str) -> Arc<SecretServiceStore> {
        Self::start(Some(address.to_string()))
    }

    /// Like [`SecretServiceStore::at_address`] with the pauses between the background tries
    /// chosen (tests).
    pub fn at_address_with_pauses(
        address: &str,
        pauses: &'static [Duration],
    ) -> Arc<SecretServiceStore> {
        Self::start_with(Some(address.to_string()), pauses)
    }

    fn start(address: Option<String>) -> Arc<SecretServiceStore> {
        Self::start_with(address, &RETRY_PAUSES)
    }

    /// How many loads of the key names have run (tests).
    pub fn load_count(&self) -> usize {
        self.names.0.lock().unwrap().loads
    }

    /// The name of the thread that ran the last load (tests).
    pub fn last_loader(&self) -> String {
        self.names.0.lock().unwrap().last_loader.clone()
    }

    fn start_with(address: Option<String>, pauses: &'static [Duration]) -> Arc<SecretServiceStore> {
        let s = Arc::new(SecretServiceStore {
            address,
            names: Arc::new((Mutex::new(Names::default()), Condvar::new())),
            reading: Default::default(),
        });
        // the thread holds the store weakly: it ends when the store is dropped
        let weak = Arc::downgrade(&s);
        let _ = std::thread::Builder::new()
            .name("lco-secrets-load".into())
            .spawn(move || {
                // the first try, then one after each pause; then the thread ends
                let mut step = 0usize;
                loop {
                    let Some(s) = weak.upgrade() else { return };
                    if step == 0 || !s.names.0.lock().unwrap().connected {
                        s.load_names();
                    }
                    let done = s.names.0.lock().unwrap().connected;
                    drop(s);
                    if done || step >= pauses.len() {
                        return;
                    }
                    std::thread::sleep(pauses[step]);
                    step += 1;
                }
            });
        s
    }

    async fn connect(&self) -> Result<zbus::Connection, SecretError> {
        match &self.address {
            None => zbus::Connection::session().await.map_err(io),
            Some(a) => zbus::connection::Builder::address(a.as_str())
                .map_err(io)?
                .build()
                .await
                .map_err(io),
        }
    }

    fn load_names(&self) {
        {
            let mut n = self.names.0.lock().unwrap();
            n.last_try = Some(std::time::Instant::now());
            n.loading = true;
            n.loads += 1;
            n.last_loader = std::thread::current().name().unwrap_or("").to_string();
        }
        let res = block(CALL_TIMEOUT, async {
            let c = self.connect().await?;
            let svc = ServiceProxy::new(&c).await.map_err(io)?;
            // the service must exist and have a default collection
            let coll = svc.read_alias("default").await.map_err(io)?;
            if none_path(&coll) {
                return Err(SecretError::Io(
                    "the keyring has no default collection".into(),
                ));
            }
            let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            let (open, locked) = svc
                .search_items(HashMap::from([("application", APPLICATION)]))
                .await
                .map_err(io)?;
            for path in open.iter().chain(locked.iter()) {
                let item = ItemProxy::builder(&c)
                    .path(path.clone())
                    .map_err(io)?
                    .build()
                    .await
                    .map_err(io)?;
                if let Ok(a) = item.attributes().await
                    && let (Some(ns), Some(k)) = (a.get("extension"), a.get("key"))
                {
                    found.entry(ns.clone()).or_default().insert(k.clone());
                }
            }
            Ok(found)
        });
        let (lock, cv) = &*self.names;
        let mut n = lock.lock().unwrap();
        match res {
            Ok(found) => {
                n.connected = true;
                n.by_ns = found;
            }
            Err(e) => {
                tracing::info!("no Secret Service: {e}");
                n.connected = false;
            }
        }
        n.loaded = true;
        n.loading = false;
        cv.notify_all();
    }

    /// Start one load on a thread of its own, unless one is running or (without `force`) the
    /// last try was less than [`RETRY_MIN`] ago. Returns at once.
    fn kick_load(&self, force: bool) {
        {
            let mut n = self.names.0.lock().unwrap();
            if n.loading || (!force && n.last_try.is_some_and(|t| t.elapsed() < RETRY_MIN)) {
                return;
            }
            n.loading = true;
        }
        let me = self.clone();
        if std::thread::Builder::new()
            .name("lco-secrets-retry".into())
            .spawn(move || me.load_names())
            .is_err()
        {
            self.names.0.lock().unwrap().loading = false;
        }
    }

    /// Wait (at most `FIRST_LOAD_WAIT`) until the first background load has ended, then say
    /// whether a service answered. For calls that talk to the bus anyway (`get`, `set`); the UI
    /// paths (`available`, `keys`) never use it.
    fn wait_loaded(&self) -> bool {
        self.wait_ready(FIRST_LOAD_WAIT)
    }

    /// For tests and tools: wait up to `timeout` for the first load, then say whether a service
    /// answered. The UI does not call this.
    pub fn wait_ready(&self, timeout: Duration) -> bool {
        let (lock, cv) = &*self.names;
        let g = lock.lock().unwrap();
        cv.wait_timeout_while(g, timeout, |n| !n.loaded)
            .unwrap()
            .0
            .connected
    }

    /// Is a keyring reachable? Waits for the first load; when that found none, starts another
    /// load on a thread of its own (at most every [`RETRY_MIN`]) and waits at most
    /// [`FIRST_LOAD_WAIT`] for it (`force` skips the pause between tries: the user asked), so a keyring that came up late is used by the next `get` or
    /// `delete` and the caller never waits longer than that for a dead bus. For calls that
    /// talk to the bus anyway.
    fn ensure_connected(&self, force: bool) -> bool {
        if self.wait_loaded() {
            return true;
        }
        self.kick_load(force);
        let (lock, cv) = &*self.names;
        let g = lock.lock().unwrap();
        cv.wait_timeout_while(g, FIRST_LOAD_WAIT, |n| n.loading)
            .unwrap()
            .0
            .connected
    }

    fn remember(&self, ext: &str, key: &str, present: bool) {
        let mut n = self.names.0.lock().unwrap();
        let set = n.by_ns.entry(ext.to_string()).or_default();
        if present {
            set.insert(key.to_string());
        } else {
            set.remove(key);
        }
    }

    /// Run a prompt the service asked for and wait for its answer.
    async fn run_prompt(c: &zbus::Connection, path: &OwnedObjectPath) -> Result<bool, SecretError> {
        if none_path(path) {
            return Ok(true);
        }
        let p = PromptProxy::builder(c)
            .path(path.clone())
            .map_err(io)?
            .build()
            .await
            .map_err(io)?;
        let mut done = p.receive_completed().await.map_err(io)?;
        p.prompt("").await.map_err(io)?;
        let sig = done
            .next()
            .await
            .ok_or_else(|| SecretError::Io("the keyring prompt ended without an answer".into()))?;
        let args = sig.args().map_err(io)?;
        Ok(!args.dismissed)
    }

    async fn unlock(
        c: &zbus::Connection,
        svc: &ServiceProxy<'_>,
        paths: &[OwnedObjectPath],
    ) -> Result<(), SecretError> {
        if paths.is_empty() {
            return Ok(());
        }
        let objs: Vec<ObjectPath<'_>> = paths.iter().map(|p| p.as_ref()).collect();
        let (_, prompt) = svc.unlock(objs).await.map_err(io)?;
        if !Self::run_prompt(c, &prompt).await? {
            return Err(SecretError::Io("the keyring stayed locked".into()));
        }
        Ok(())
    }

    async fn find(
        c: &zbus::Connection,
        svc: &ServiceProxy<'_>,
        ext: &str,
        key: &str,
    ) -> Result<Vec<OwnedObjectPath>, SecretError> {
        let (open, locked) = svc
            .search_items(HashMap::from([
                ("application", APPLICATION),
                ("extension", ext),
                ("key", key),
            ]))
            .await
            .map_err(io)?;
        Self::unlock(c, svc, &locked).await?;
        Ok(open.into_iter().chain(locked).collect())
    }

    async fn open_session(svc: &ServiceProxy<'_>) -> Result<OwnedObjectPath, SecretError> {
        let (_, session) = svc
            .open_session("plain", &Value::from(""))
            .await
            .map_err(io)?;
        Ok(session)
    }
}

impl SecretStore for SecretServiceStore {
    /// The cached answer; never waits. False until the first background load has found a
    /// service. A keyring that starts later is picked up when a key is saved (`set` asks again).
    fn available(&self) -> bool {
        self.names.0.lock().unwrap().connected
    }

    fn get(&self, ext: &str, key: &str) -> Result<Option<String>, SecretError> {
        self.get_unless(ext, key, &|| false)
    }

    fn get_unless(
        &self,
        ext: &str,
        key: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<String>, SecretError> {
        if !self.ensure_connected(false) {
            return Err(SecretError::Unavailable);
        }
        // the trait has no cancel flag, so a call that times out in the host still waits here for
        // the user; its retry must not raise a second unlock prompt for the same key
        let k = (ext.to_string(), key.to_string());
        if !self.reading.lock().unwrap().insert(k.clone()) {
            return Err(SecretError::Unavailable);
        }
        let _reading = ReadingGuard(self.reading.clone(), k);
        block_unless(PROMPT_TIMEOUT, cancelled, async {
            let c = self.connect().await?;
            let svc = ServiceProxy::new(&c).await.map_err(io)?;
            let items = Self::find(&c, &svc, ext, key).await?;
            let Some(item) = items.first() else {
                return Ok(None);
            };
            let session = Self::open_session(&svc).await?;
            let item = ItemProxy::builder(&c)
                .path(item.clone())
                .map_err(io)?
                .build()
                .await
                .map_err(io)?;
            let sec = item.get_secret(&session.as_ref()).await.map_err(io);
            if let Ok(s) = SessionProxy::builder(&c)
                .path(session.clone())
                .map_err(io)?
                .build()
                .await
            {
                let _ = s.close().await;
            }
            let sec = sec?;
            Ok(Some(String::from_utf8_lossy(&sec.value).into_owned()))
        })
    }

    fn set(&self, ext: &str, key: &str, value: &str) -> Result<(), SecretError> {
        // a save is the user's own action: ask the bus again if the first try found nothing
        if !self.wait_loaded() {
            self.load_names();
        }
        if !self.available() {
            return Err(SecretError::Unavailable);
        }
        block(PROMPT_TIMEOUT, async {
            let c = self.connect().await?;
            let svc = ServiceProxy::new(&c).await.map_err(io)?;
            let coll_path = svc.read_alias("default").await.map_err(io)?;
            if none_path(&coll_path) {
                return Err(SecretError::Io(
                    "the keyring has no default collection".into(),
                ));
            }
            Self::unlock(&c, &svc, std::slice::from_ref(&coll_path)).await?;
            let coll = CollectionProxy::builder(&c)
                .path(coll_path)
                .map_err(io)?
                .build()
                .await
                .map_err(io)?;
            let session = Self::open_session(&svc).await?;
            let attrs: HashMap<String, String> = HashMap::from([
                ("application".to_string(), APPLICATION.to_string()),
                ("extension".to_string(), ext.to_string()),
                ("key".to_string(), key.to_string()),
            ]);
            let props = HashMap::from([
                (
                    "org.freedesktop.Secret.Item.Label",
                    Value::from(format!("{APPLICATION}: {ext} / {key}")),
                ),
                ("org.freedesktop.Secret.Item.Attributes", Value::from(attrs)),
            ]);
            let secret = Secret {
                session: session.clone(),
                parameters: vec![],
                value: value.as_bytes().to_vec(),
                content_type: "text/plain; charset=utf8".into(),
            };
            let res = coll.create_item(props, &secret, true).await.map_err(io);
            if let Ok(s) = SessionProxy::builder(&c)
                .path(session.clone())
                .map_err(io)?
                .build()
                .await
            {
                let _ = s.close().await;
            }
            let (_, prompt) = res?;
            if !Self::run_prompt(&c, &prompt).await? {
                return Err(SecretError::Io(
                    "the keyring refused to save the key".into(),
                ));
            }
            Ok(())
        })?;
        self.remember(ext, key, true);
        Ok(())
    }

    fn delete(&self, ext: &str, key: &str) -> Result<(), SecretError> {
        // a key that could not be deleted is an error, not a silent "done"
        if !self.ensure_connected(false) {
            return Err(SecretError::Unavailable);
        }
        block(PROMPT_TIMEOUT, async {
            let c = self.connect().await?;
            let svc = ServiceProxy::new(&c).await.map_err(io)?;
            for p in Self::find(&c, &svc, ext, key).await? {
                let item = ItemProxy::builder(&c)
                    .path(p)
                    .map_err(io)?
                    .build()
                    .await
                    .map_err(io)?;
                let prompt = item.delete().await.map_err(io)?;
                Self::run_prompt(&c, &prompt).await?;
            }
            Ok(())
        })?;
        self.remember(ext, key, false);
        Ok(())
    }

    fn reconnect(&self) -> bool {
        self.ensure_connected(true)
    }

    fn keys(&self, ext: &str) -> Result<Vec<String>, SecretError> {
        let n = self.names.0.lock().unwrap();
        Ok(n.by_ns
            .get(ext)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default())
    }

    fn name(&self) -> &'static str {
        "system keyring"
    }
}
