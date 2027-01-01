//! The parts of Foyer that have versions of their own (docs/components.md), outside of the window: which copy of each is used is
//! worked out at the start, the safe screen goes back to those that came with Foyer, and `--components` does the rest from a
//! terminal. SPDX-License-Identifier: GPL-3.0-only

use lco_core::config::Config;
use lco_parts::fits::Facts;
use lco_parts::job::From;
use lco_parts::list::KEYS;
use lco_parts::store::{Dirs, Store};
use lco_update::place::{Kind, Places};
use std::time::Instant;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where they are, when there are any.
fn there() -> Option<Dirs> {
    Dirs::from_env().filter(|d| d.root().is_dir())
}

/// Once at the start, before anything asks for one of them. A fault in there must not keep the console from starting: then what
/// was used before is used. `had`: Foyer ran here before (`lco_parts::store::had_foyer`, asked before this start made files).
pub fn settle(had: bool) {
    if let Some(d) = Dirs::from_env() {
        Store::open(d, KEYS).settle_on(had);
    }
    let Some(dirs) = there() else { return };
    let t = Instant::now();
    let step = std::panic::AssertUnwindSafe(|| {
        let facts = Facts::gather(VERSION, &dirs.system);
        for c in Store::open(dirs, KEYS).settle(&facts) {
            tracing::info!("parts: {} {:?} -> {:?} ({:?})", c.id, c.from, c.to, c.why);
        }
    });
    if std::panic::catch_unwind(step).is_err() {
        tracing::error!("parts: the step at the start failed");
    }
    tracing::debug!("parts: looked at in {:?}", t.elapsed());
}

/// Our own Lutris, before anything reads a library: it comes out of the file of Foyer when it is not here yet, and gets its library.
/// When that fails, Foyer goes on with the Lutris that was used until now. `had`: Foyer ran here before.
pub fn lutris(had: bool) {
    let t = Instant::now();
    if let Some(dirs) = Dirs::from_env() {
        let facts = Facts::gather(VERSION, &dirs.system);
        let mut s = Store::open(dirs, KEYS);
        if lco_parts::job::bring_lutris(&mut s, &facts) {
            tracing::info!("parts: our Lutris came with this Foyer");
        }
    }
    match lco_core::own_lutris::make_ready(had) {
        Ok(lco_core::own_lutris::Ready::Was) => {}
        Ok(did) => {
            tracing::info!("our Lutris has its library: {did:?} in {:?}", t.elapsed());
            if let lco_core::own_lutris::Ready::Copied(_) = did {
                goes_on_together();
            }
        }
        Err(e) => tracing::error!("our Lutris has no library yet: {e}"),
    }
}

/// Until now there was one library for both: what was done in the one was there in the other. That goes on, until somebody turns it off.
fn goes_on_together() {
    let path = Config::default_path();
    let saved = Config::load_from(&path).and_then(|mut c| {
        c.lutris_sync = true;
        c.save_to(&path)
    });
    if let Err(e) = saved {
        tracing::warn!("the system's Lutris is not kept in step: {e}");
    }
    // what is known of the games of Steam goes along with the library
    let was = lco_core::lutris_helper::console_data_dir().join("steam-games.json");
    if let Some(own) = lco_base::parts::own_lutris().filter(|_| was.is_file()) {
        let _ = std::fs::copy(was, own.join("foyer-steam.json"));
    }
}

/// Is one of them in use that did not come with Foyer?
pub fn changed() -> bool {
    there().is_some_and(|d| {
        let s = Store::open(d, KEYS);
        lco_parts::parts::KNOWN
            .iter()
            .any(|k| k.section != lco_parts::list::Section::Extension && s.current(k.id).is_some())
    })
}

/// Use those that came with Foyer.
pub fn reset() {
    if let Some(dirs) = there() {
        let facts = Facts::gather(VERSION, &dirs.system);
        for c in Store::open(dirs, KEYS).reset(&facts) {
            tracing::info!("parts: {} {:?} -> {:?}", c.id, c.from, c.to);
        }
    }
}

/// This theme did not start. True: its version was new here, and another one is used now.
pub fn theme_failed(id: &str, why: &str) -> bool {
    let known = lco_parts::parts::known(id).filter(|k| lco_parts::parts::is_theme(k));
    let (Some(k), Some(dirs)) = (known, there()) else {
        return false;
    };
    let facts = Facts::gather(VERSION, &dirs.system);
    let mut s = Store::open(dirs, KEYS);
    // (one that worked here before fails for another reason)
    if s.remembered(id).trial.is_none() {
        return false;
    }
    let c = s.failed(k, why, true, &facts);
    if let Some(c) = &c {
        tracing::warn!(
            "parts: {id} goes back from {:?} to {:?}: {why}",
            c.from,
            c.to
        );
    }
    c.is_some_and(|c| c.from != c.to)
}

/// `lutris-console --components ...`. Gives the exit code; 3 tells the two uninstallers that a part has to stay for now.
pub fn cli(args: &[String]) -> i32 {
    let c = Config::load_read_only(&Config::default_path()).config;
    let run = || -> Result<(), String> {
        let from = From::new(&c.component_from, &c.component_key, c.component_test_list)?;
        let dirs = Dirs::from_env().ok_or("there is no home folder")?;
        let facts = Facts::gather(VERSION, &dirs.system);
        let mut s = Store::open(dirs, &from.keys);
        s.settle(&facts);
        let kind = lco_core::self_exe::path()
            .map_or(Kind::Other, |e| Kind::of(&e, Places::from_env().as_ref()));
        let kind = lco_parts::words::kind(kind);
        lco_parts::cli::run(args, &mut s, &facts, &from, kind, &mut |l| println!("{l}"))
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("lutris-console --components: {}", e.trim_end());
            match args {
                [a] if a == "leave" => 3,
                _ => 1,
            }
        }
    }
}
