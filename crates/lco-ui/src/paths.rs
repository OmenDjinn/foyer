//! Where the console keeps its state (9d): the folders of the extension host and the state database, the app lock's
//! folder, the boot guard's folder and the one clock. Shared by the NXE start and the Hub start; no Hub or router
//! code is used here.

use std::path::PathBuf;

/// Which folders the extension host and the state database use (r13-XT-6, r13-XW-1, r16-RA-4).
/// Only a run on the user's real Lutris data (`real_world`, not a test mode) or inside a sandbox
/// (the `LGUI_FIXTURE` marker: HOME and the XDG folders are fixtures) may use the real paths.
/// Every other world (`--script`, `LCO_TEST_MODE`, the demo fallback) gets a throw-away folder
/// under `scratch`, so demo and fixture libraries are never scanned into the real `state.db`.
/// `--fake` has no host at all.
pub fn ext_paths_for(
    fake: bool,
    real_world: bool,
    test: bool,
    sandboxed: bool,
    scratch: &std::path::Path,
    env_paths: impl FnOnce() -> lco_ext::HostPaths,
) -> Option<lco_ext::HostPaths> {
    if fake {
        None
    } else if sandboxed || (real_world && !test) {
        Some(env_paths())
    } else {
        Some(lco_ext::HostPaths::under(scratch))
    }
}

/// The data folder whose `app.lock` this run takes (spec 4.6): the one [`ext_paths_for`] gives a
/// run on Lutris data (a normal start: the user's own; a sandbox: the fixture's; any other test
/// run: its scratch folder). The lock is taken before the library is read, so a normal start
/// that falls back to demo data holds the user's lock too: one console per data folder.
pub fn app_lock_dir(
    test: bool,
    sandboxed: bool,
    scratch: &std::path::Path,
    env_paths: impl FnOnce() -> lco_ext::HostPaths,
) -> PathBuf {
    ext_paths_for(false, true, test, sandboxed, scratch, env_paths)
        .map(|p| p.data_root)
        .unwrap_or_else(|| scratch.join("data"))
}

/// `$XDG_STATE_HOME/lutris-console` (the boot guard record, the validation cache).
pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("lutris-console")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn real() -> lco_ext::HostPaths {
        lco_ext::HostPaths::under(Path::new("/real-home"))
    }

    #[test]
    fn demo_and_test_worlds_never_get_the_real_state_paths() {
        let scratch = Path::new("/scratch/x");
        // --fake: no host at all
        assert!(ext_paths_for(true, true, false, false, scratch, real).is_none());
        // the user's real world, normal run: the real folders
        let p = ext_paths_for(false, true, false, false, scratch, real).unwrap();
        assert_eq!(p.state_db(), real().state_db());
        // demo fallback (Lutris unreadable), --script, LCO_TEST_MODE: the scratch folder
        for (real_world, test) in [(false, false), (false, true), (true, true)] {
            let p = ext_paths_for(false, real_world, test, false, scratch, real).unwrap();
            assert!(p.state_db().starts_with(scratch), "{:?}", p.state_db());
            assert!(p.cache_db().starts_with(scratch));
            assert!(p.config_root.starts_with(scratch));
        }
        // a sandbox (fixture HOME) uses its own environment paths
        let p = ext_paths_for(false, false, true, true, scratch, real).unwrap();
        assert_eq!(p.state_db(), real().state_db());
    }

    #[test]
    fn the_env_paths_are_not_even_read_for_a_demo_world() {
        let r = ext_paths_for(false, false, false, false, Path::new("/s"), || {
            panic!("the environment must not be consulted")
        });
        assert!(r.is_some());
    }
}
