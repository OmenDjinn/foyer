//! Secret storage. Keys are entered by the user in Settings and held by the host; they are
//! never in the repo, `initialize`, logs, caches or themes.
//!
//! Backends: [`FileSecrets`] (opt-in, `secrets/<id>.toml`, mode 0600), [`MemorySecrets`]
//! (tests), [`Unavailable`] and, in `secret_service.rs`, `SecretServiceStore` (the system
//! keyring: KWallet, GNOME Keyring, KeePassXC), all behind the same trait.

use lco_base::percent_encode;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("Secure storage is not available")]
    Unavailable,
    #[error("secret storage failed: {0}")]
    Io(String),
}

pub trait SecretStore: Send + Sync {
    /// False when no secure backend can be used right now.
    fn available(&self) -> bool;
    fn get(&self, ext: &str, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, ext: &str, key: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, ext: &str, key: &str) -> Result<(), SecretError>;
    /// Which keys of this extension have a value (names only).
    fn keys(&self, ext: &str) -> Result<Vec<String>, SecretError>;
    fn name(&self) -> &'static str;
    /// Like `get`, but gives up with `Unavailable` soon after `cancelled()` turns true (the call the read belongs to
    /// was cancelled or timed out), so a wallet prompt nobody answers does not hold a worker for its whole wait
    /// (r2a-xd1-12). A store that never waits keeps this default.
    fn get_unless(
        &self,
        ext: &str,
        key: &str,
        _cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<String>, SecretError> {
        self.get(ext, key)
    }
    /// Try once more to reach the backend when `available()` is false (a keyring that started
    /// after the app); true when it can be used now. Waits a few seconds at most.
    fn reconnect(&self) -> bool {
        self.available()
    }
}

/// No secure storage: refuses everything.
pub struct Unavailable;

impl SecretStore for Unavailable {
    fn available(&self) -> bool {
        false
    }
    fn get(&self, _: &str, _: &str) -> Result<Option<String>, SecretError> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable)
    }
    fn delete(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Ok(())
    }
    fn keys(&self, _: &str) -> Result<Vec<String>, SecretError> {
        Ok(vec![])
    }
    fn name(&self) -> &'static str {
        "unavailable"
    }
}

/// In memory only (tests, and a stand-in for the Secret Service).
#[derive(Default)]
pub struct MemorySecrets(Mutex<HashMap<(String, String), String>>);

impl SecretStore for MemorySecrets {
    fn available(&self) -> bool {
        true
    }
    fn get(&self, e: &str, k: &str) -> Result<Option<String>, SecretError> {
        Ok(self.0.lock().unwrap().get(&(e.into(), k.into())).cloned())
    }
    fn set(&self, e: &str, k: &str, v: &str) -> Result<(), SecretError> {
        self.0
            .lock()
            .unwrap()
            .insert((e.into(), k.into()), v.into());
        Ok(())
    }
    fn delete(&self, e: &str, k: &str) -> Result<(), SecretError> {
        self.0.lock().unwrap().remove(&(e.into(), k.into()));
        Ok(())
    }
    fn keys(&self, e: &str) -> Result<Vec<String>, SecretError> {
        let mut v: Vec<String> = self
            .0
            .lock()
            .unwrap()
            .keys()
            .filter(|(x, _)| x == e)
            .map(|(_, k)| k.clone())
            .collect();
        v.sort();
        Ok(v)
    }
    fn name(&self) -> &'static str {
        "memory"
    }
}

/// `<root>/<ext>.toml` with mode 0600 in a 0700 folder. Written atomically.
pub struct FileSecrets {
    dir: PathBuf,
}

/// `FileSecrets` values are made again for every call, so the lock is one for the process:
/// a save is read, change, write, and two saves of one extension must not interleave.
static FILE_LOCK: Mutex<()> = Mutex::new(());
static TMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl FileSecrets {
    /// `dir` is the `secrets` folder (see `HostPaths::secrets_file`).
    pub fn new(dir: PathBuf) -> FileSecrets {
        FileSecrets { dir }
    }
    fn file(&self, ext: &str) -> PathBuf {
        self.dir.join(format!("{ext}.toml"))
    }
    fn read(&self, ext: &str) -> Result<BTreeMap<String, String>, SecretError> {
        match std::fs::read_to_string(self.file(ext)) {
            Ok(t) => {
                toml::from_str(&t).map_err(|_| SecretError::Io("secrets file is not valid".into()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(SecretError::Io(e.kind().to_string())),
        }
    }
    fn write(&self, ext: &str, m: &BTreeMap<String, String>) -> Result<(), SecretError> {
        let io = |e: std::io::Error| SecretError::Io(e.kind().to_string());
        std::fs::create_dir_all(&self.dir).map_err(io)?;
        std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700)).map_err(io)?;
        // a name of its own per call, so nothing shares the file being written
        let n = TMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = self
            .dir
            .join(format!(".{ext}.toml.{}.{n}.tmp", std::process::id()));
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(io)?;
        f.write_all(
            toml::to_string(m)
                .map_err(|e| SecretError::Io(e.to_string()))?
                .as_bytes(),
        )
        .map_err(io)?;
        f.sync_all().map_err(io)?;
        std::fs::rename(&tmp, self.file(ext)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            io(e)
        })
    }
}

impl SecretStore for FileSecrets {
    fn available(&self) -> bool {
        true
    }
    fn get(&self, e: &str, k: &str) -> Result<Option<String>, SecretError> {
        Ok(self.read(e)?.get(k).cloned())
    }
    fn set(&self, e: &str, k: &str, v: &str) -> Result<(), SecretError> {
        let _g = FILE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut m = self.read(e)?;
        m.insert(k.into(), v.into());
        self.write(e, &m)
    }
    fn delete(&self, e: &str, k: &str) -> Result<(), SecretError> {
        let _g = FILE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut m = self.read(e)?;
        if m.remove(k).is_some() {
            self.write(e, &m)?;
        }
        Ok(())
    }
    fn keys(&self, e: &str) -> Result<Vec<String>, SecretError> {
        Ok(self.read(e)?.into_keys().collect())
    }
    fn name(&self) -> &'static str {
        "private file"
    }
}

/// Replaces known secret values in text bound for logs and caches.
#[derive(Default)]
pub struct Redactor(Mutex<Vec<String>>);

impl Redactor {
    /// Remember a secret. Values under 4 characters are skipped (they would blank ordinary text). The
    /// percent-encoded form is remembered too. Scrubbing is best effort: other encodings (base64, split
    /// across calls) are not recognised.
    pub fn add(&self, secret: &str) {
        if secret.len() >= 4 {
            let mut v = self.0.lock().unwrap();
            for form in [secret.to_string(), percent_encode(secret)] {
                if !v.contains(&form) {
                    v.push(form);
                }
            }
        }
    }
    pub fn scrub(&self, text: &str) -> String {
        let v = self.0.lock().unwrap();
        let mut out = text.to_string();
        for s in v.iter() {
            if out.contains(s.as_str()) {
                out = out.replace(s.as_str(), "***");
            }
        }
        out
    }
    /// Length in bytes of the longest remembered form (0 when there is none).
    pub fn longest(&self) -> usize {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.len())
            .max()
            .unwrap_or(0)
    }
}
