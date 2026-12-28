//! The overlay file loader (spec 3.3) and compiler construction.
//!
//! Slint calls the loader with the resolved path of every `.slint` file it reads. The loader
//! * refuses anything outside the theme folder, its extends chain and the shipped `lco/` library
//!   (`import-escape`; symlinks are resolved first),
//! * serves a file that is missing in a theme from the next theme of the chain, compiled where it
//!   lives (a one-line `export * from "<abs path>"`), so a theme ships only what differs,
//! * serves a replacement for a screen that failed its probe,

use slint_interpreter::Compiler;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

pub struct LoaderCtx {
    /// canonical folders, theme first
    pub chain_dirs: Vec<PathBuf>,
    pub chain_ids: Vec<String>,
    pub lib_dir: PathBuf,
    /// failed file (canonical) -> the file that replaces it
    pub replace: RefCell<HashMap<PathBuf, PathBuf>>,
    /// the entry file when it comes from an ancestor (mounted at the theme's own path): (path, chain index)
    pub inherited_entry: RefCell<Option<(PathBuf, usize)>>,
    /// every request that left the allowed folders
    pub escapes: RefCell<Vec<String>>,
}

pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| normalize(p))
}

impl LoaderCtx {
    pub fn new(chain_dirs: &[PathBuf], chain_ids: &[String], lib_dir: &Path) -> Rc<LoaderCtx> {
        Rc::new(LoaderCtx {
            chain_dirs: chain_dirs.iter().map(|d| canon(d)).collect(),
            chain_ids: chain_ids.to_vec(),
            lib_dir: canon(lib_dir),
            replace: Default::default(),
            inherited_entry: Default::default(),
            escapes: Default::default(),
        })
    }

    pub fn is_allowed(&self, real: &Path) -> bool {
        real.starts_with(&self.lib_dir) || self.chain_dirs.iter().any(|d| real.starts_with(d))
    }

    /// Position in the chain of the folder that contains `real`.
    pub fn owner(&self, real: &Path) -> Option<usize> {
        self.chain_dirs.iter().position(|d| real.starts_with(d))
    }

    /// A folder between a chain folder and `np` is a symbolic link. The chain folder itself may be
    /// one (the user links a theme into the themes folder).
    fn linked_folder_on_the_way(&self, np: &Path) -> bool {
        self.chain_dirs.iter().any(|d| {
            let Ok(rel) = np.strip_prefix(d) else {
                return false;
            };
            let mut cur = d.clone();
            let n = rel.components().count();
            rel.components().take(n.saturating_sub(1)).any(|c| {
                cur.push(c);
                std::fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink())
            })
        })
    }

    pub fn shim(target: &Path) -> String {
        format!("export * from {:?};\n", target.to_string_lossy())
    }

    /// The loader hook: `None` = read the file from disk as usual.
    pub fn read(&self, path: &Path) -> Option<io::Result<String>> {
        let np = normalize(path);
        let real = if np.exists() { canon(&np) } else { np.clone() };
        // a theme file that is itself a symbolic link is not read (r9-TL-7): its target may be any
        // text. The shipped library is ours and may be linked by a package.
        // the same for a folder on the way inside a theme folder (r22-CC-11)
        let in_lib = real.starts_with(&self.lib_dir) || np.starts_with(&self.lib_dir);
        let linked = !in_lib
            && (std::fs::symlink_metadata(&np).is_ok_and(|m| m.file_type().is_symlink())
                || self.linked_folder_on_the_way(&np));
        if linked {
            let msg = format!(
                "import-escape: '{}' is or goes through a symbolic link; theme files must be real files",
                path.display()
            );
            self.escapes.borrow_mut().push(msg.clone());
            return Some(Err(io::Error::new(io::ErrorKind::PermissionDenied, msg)));
        }
        if !self.is_allowed(&real) {
            let msg = format!(
                "import-escape: '{}' leaves the theme folder, its extends chain and lco/",
                path.display()
            );
            self.escapes.borrow_mut().push(msg.clone());
            return Some(Err(io::Error::new(io::ErrorKind::PermissionDenied, msg)));
        }
        if let Some(rep) = self.replace.borrow().get(&real) {
            return Some(Ok(Self::shim(rep)));
        }
        let k = self.owner(&real)?;
        if real.exists() {
            return None;
        }
        // missing here: look further down the chain, same relative path
        let rel = real.strip_prefix(&self.chain_dirs[k]).ok()?;
        for d in &self.chain_dirs[k + 1..] {
            let cand = d.join(rel);
            if cand.is_file() {
                return Some(Ok(Self::shim(&cand)));
            }
        }
        None
    }
}

pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    let mut f = Box::pin(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// The edition every theme is compiled with (explicit, so a Slint upgrade does not change
/// behaviour; the interpreter refuses an older edition than 1.18).
pub const EDITION: (u32, u32) = (1, 19);

pub fn new_compiler(ctx: &Rc<LoaderCtx>, lib_dir: &Path) -> Compiler {
    // in-process tests never run a `main` that pins the variable (r9-TH-10); the first compile of
    // the process does it, so an experimental construct is refused everywhere
    static PIN: std::sync::Once = std::sync::Once::new();
    PIN.call_once(pin_experimental_features);
    COMPILES.with(|c| c.set(c.get() + 1));
    let mut c = Compiler::default();
    c.set_edition(EDITION);
    let mut libs = HashMap::new();
    libs.insert("lco".to_string(), lib_dir.to_path_buf());
    c.set_library_paths(libs);
    let ctx = ctx.clone();
    c.set_file_loader(move |p| {
        let r = ctx.read(p);
        Box::pin(async move { r })
    });
    c
}

/// Make theme compiles identical in every run (r9-TH-10). Slint's compiler reads
/// `SLINT_ENABLE_EXPERIMENTAL_FEATURES` at run time; `.cargo/config.toml` sets it for cargo runs
/// (the compiled host window needs it at build time), so a theme using an experimental feature
/// would compile under `cargo test` and fail in the installed app. Call this first thing in
/// `main`, before any thread starts: the variable is emptied, so no theme gets experimental
/// features anywhere. `new_compiler` also pins it once, for processes with no such `main`.
pub fn pin_experimental_features() {
    // SAFETY: called at the start of `main`, before other threads exist.
    unsafe { std::env::set_var("SLINT_ENABLE_EXPERIMENTAL_FEATURES", "") };
}

thread_local! { static COMPILES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }

/// Compilations started on this thread (every `new_compiler` is one). The "no recompile" tests
/// read this instead of a counter the manager increments by hand.
pub fn compilations() -> u64 {
    COMPILES.with(|c| c.get())
}
