//! The host of the console: NXE, or the saved theme of the Theme API, shown by `lco-nxe` in this program. Choosing a theme on
//! NXE's own Themes page saves the choice and starts the program again.

use crate::update::{start_again, start_installed};
use lco_nxe::{Ended, Options, ThemeRow};
use lco_themes::boot_guard::{BootDecision, BootGuard};
use std::path::{Path, PathBuf};

/// The id in `ui.toml` and on the Themes page.
pub const ID: &str = "nxe";
/// Why the safe screen opens: the program starts again with this set (the backend can be chosen once per process), and the
/// next start shows the screen.
const SAFE_ENV: &str = "LCO_NXE_SAFE";
/// The theme to start with, for that one start only: set by the process before this one when a choice could not be written
/// to `ui.toml` (the new process would otherwise start the old theme again). Taken out of the environment early in `main`.
const THEME_ENV: &str = "LCO_THEME";
/// Set together with [`THEME_ENV`] by this program itself when it starts again. A `LCO_THEME` without it (a shell profile, a
/// script) is ignored, so the override cannot outlive the one start it was made for.
const ONCE_ENV: &str = "LCO_THEME_ONCE";
/// The theme the safe screen is about (the one the failed start tried), set with [`SAFE_ENV`].
const SAFE_THEME_ENV: &str = "LCO_NXE_SAFE_THEME";

pub(crate) fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

pub(crate) fn cache_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
}

/// The theme's files: `$LCO_NXE_FILES`, the checkout when it is asked for, the system package's, or what
/// `scripts/install.sh` put there.
pub fn files() -> Option<PathBuf> {
    let mut l: Vec<PathBuf> = std::env::var_os("LCO_NXE_FILES")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if std::env::var_os("LCO_USE_SOURCE_THEMES").is_some() {
        l.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe"));
    }
    l.extend(lco_base::installed::share("nxe"));
    l.extend(data_home().map(|d| d.join("lutris-console/shipped-nxe")));
    l.into_iter()
        .find(|d| d.join("scene.slint").is_file() && d.join("nxe/theme.toml").is_file())
}

/// NXE itself when it was updated on its own (docs/components.md). `None`: the one beside the other files. Whoever names
/// other files (a checkout, a test) gets theirs.
fn updated() -> Option<PathBuf> {
    let named = ["LCO_NXE_FILES", "LCO_USE_SOURCE_THEMES"];
    if named.iter().any(|k| std::env::var_os(k).is_some()) {
        return None;
    }
    lco_base::parts::folder(ID, ID).filter(|d| d.join("theme.toml").is_file())
}

/// The user's side: settings, avatar, own files.
pub(crate) fn home() -> Option<PathBuf> {
    data_home().map(|d| d.join("lutris-console/nxe"))
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        match e.file_type()? {
            k if k.is_dir() => copy_dir(&e.path(), &t)?,
            k if k.is_file() => std::fs::copy(e.path(), t).map(|_| ())?,
            _ => (),
        }
    }
    Ok(())
}

/// The user's settings, avatar and files of the preview program are taken over once; the preview's own stay as they are.
fn adopt_preview(home: &Path, preview: &Path) -> std::io::Result<()> {
    if home.exists() || !preview.is_dir() {
        return std::fs::create_dir_all(home);
    }
    let tmp = home.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    if preview.join("settings.toml").is_file() {
        std::fs::copy(preview.join("settings.toml"), tmp.join("settings.toml"))?;
    }
    for d in ["avatars", "my-files"] {
        if preview.join(d).is_dir() {
            copy_dir(&preview.join(d), &tmp.join(d))?;
        }
    }
    std::fs::rename(&tmp, home)
}

/// Start again in the same process with the same arguments. Returns only when that failed.
pub fn restart() -> std::io::Error {
    start_again(&[])
}

/// Start the program an update has just put in this one's place: with this mark, and with the theme that was asked for this
/// one start. Returns only when that failed; this one goes on with its start then.
pub fn restart_marked(mark: &str, theme: Option<&str>) -> std::io::Error {
    let mut env = vec![(mark, "1")];
    if let Some(id) = theme {
        env.extend([(THEME_ENV, id), (ONCE_ENV, "1")]);
    }
    start_installed(&env)
}

/// Start again to show the safe screen with this reason, about this theme (the one that was tried). Returns only when that
/// failed.
pub fn safe_restart(why: &str, attempted: Option<&str>) -> std::io::Error {
    let mut env = vec![(SAFE_ENV, why)];
    env.extend(attempted.map(|a| (SAFE_THEME_ENV, a)));
    start_again(&env)
}

/// What the process before this one asked the safe screen to say.
#[derive(Debug, PartialEq, Eq)]
pub struct SafeNote {
    pub why: String,
    /// the theme that was tried (`None`: not told, the saved one is used)
    pub attempted: Option<String>,
}

/// The reason the safe screen was asked for by the process before this one. Called from `main` before any thread of ours
/// exists; what this process starts does not inherit it.
pub fn take_safe_note() -> Option<SafeNote> {
    let why = std::env::var(SAFE_ENV).ok();
    let attempted = std::env::var(SAFE_THEME_ENV).ok();
    // SAFETY: single-threaded here; nothing else reads the environment meanwhile
    unsafe {
        std::env::remove_var(SAFE_ENV);
        std::env::remove_var(SAFE_THEME_ENV);
    }
    why.filter(|t| !t.is_empty()).map(|why| SafeNote {
        why,
        attempted: attempted.filter(|t| !t.is_empty()),
    })
}

/// The theme the process before this one asked for when it could not write the choice down (`LCO_THEME`). Only honoured when
/// that process says it set it itself (`LCO_THEME_ONCE`); a `LCO_THEME` from a shell profile is ignored with a warning. Called
/// from `main` before any thread of ours exists; what this process starts does not inherit either variable.
pub fn take_theme_override() -> Option<String> {
    let v = std::env::var(THEME_ENV).ok();
    let once = std::env::var_os(ONCE_ENV).is_some_and(|o| o == "1");
    // SAFETY: single-threaded here; nothing else reads the environment meanwhile
    unsafe {
        std::env::remove_var(THEME_ENV);
        std::env::remove_var(ONCE_ENV);
    }
    let v = v.filter(|t| !t.is_empty())?;
    if !once {
        tracing::warn!(
            "{THEME_ENV} is set outside this program and is ignored (it is for one restart only)"
        );
        return None;
    }
    Some(v)
}

/// Start again, and tell the new process to show this theme whatever `ui.toml` says. Returns only when that failed.
fn restart_with_theme(id: &str) -> std::io::Error {
    start_again(&[(THEME_ENV, id), (ONCE_ENV, "1")])
}

/// At the first start on a PC the console begins with [`crate::ui_state::FIRST`], when this program can show it.
pub fn first_look(had_foyer: bool) {
    let config = lco_core::config::Config::default_path();
    let Some(dir) = config.parent() else { return };
    let there = api_theme(crate::ui_state::FIRST, &lco_themes::ThemeRoots::from_env()).is_some();
    match crate::ui_state::first_theme(dir, had_foyer, there) {
        Ok(false) => {}
        Ok(true) => tracing::info!("the first start: the look is {}", crate::ui_state::FIRST),
        Err(e) => tracing::warn!("the first look is not written down: {e}"),
    }
}

/// The theme this start shows: the override of this start, else the saved one. `None`: NXE (nothing saved).
pub fn attempted(s: &Start) -> Option<String> {
    s.theme_override
        .map(str::to_string)
        .or_else(|| crate::ui_state::load_theme(s.config_dir))
}

/// NXE's settings file is put aside (not deleted) so the next start begins with the defaults.
pub fn reset_settings(home: &Path) -> std::io::Result<()> {
    let f = home.join("settings.toml");
    if !f.is_file() {
        return Ok(());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::fs::rename(&f, home.join(format!("settings.toml.reset-{stamp}")))
}

/// What one choice on the safe screen does. `Quit` ends the program, the others start it again.
#[derive(Debug, PartialEq, Eq)]
pub enum After {
    Quit,
    Restart,
    /// start again with `LCO_THEME=nxe`: the choice of NXE could not be written down
    RestartAsNxe,
    /// start again with `LCO_THEME=<id>`: the theme that was tried is not the saved one, and it is the one to try again
    RestartWith(String),
}

/// Start again to try the theme that failed: with the saved one a plain restart is enough, with another one (an override of
/// the failed start) the new process is told, or the saved old theme would silently take its place.
fn again(config_dir: Option<&Path>, attempted: Option<&str>) -> After {
    let saved = config_dir.and_then(crate::ui_state::load_theme);
    let (saved, tried) = (saved.as_deref().unwrap_or(ID), attempted.unwrap_or(ID));
    if saved == tried {
        After::Restart
    } else {
        After::RestartWith(tried.to_string())
    }
}

/// The choice of the safe screen, carried out (settings put aside when asked).
pub fn after(
    act: lco_nxe::safe::SafeAct,
    home: Option<&Path>,
    config_dir: Option<&Path>,
    attempted: Option<&str>,
) -> After {
    use lco_nxe::safe::SafeAct;
    match act {
        SafeAct::Reset => {
            if let Some(h) = home
                && let Err(e) = reset_settings(h)
            {
                tracing::warn!("NXE settings could not be put aside: {e}");
            }
            again(config_dir, attempted)
        }
        SafeAct::Retry => again(config_dir, attempted),
        SafeAct::Parts => {
            crate::parts::reset();
            again(config_dir, attempted)
        }
        SafeAct::Nxe => {
            // 9b.2: back to NXE: the choice is written down, then the program starts again. When it cannot be written,
            // the new process is told (`LCO_THEME`) so it really goes back
            match config_dir.map(|d| crate::ui_state::save_theme(d, ID)) {
                Some(Ok(())) => After::Restart,
                Some(Err(e)) => {
                    tracing::warn!("the choice of NXE could not be saved: {e}");
                    After::RestartAsNxe
                }
                None => After::RestartAsNxe,
            }
        }
        SafeAct::Log | SafeAct::Quit => After::Quit,
    }
}

/// Show the safe screen with this reason and do what is chosen. Returns when the program is to end.
pub fn safe_screen(note: &SafeNote, windowed: bool, output: &str, config_dir: &Path) {
    let why = note.why.as_str();
    tracing::warn!("safe screen: {why}");
    let tried = note
        .attempted
        .clone()
        .or_else(|| crate::ui_state::load_theme(config_dir));
    let theme = failed_theme(tried.as_deref(), &lco_themes::ThemeRoots::from_env());
    let act = lco_nxe::safe::show(&lco_nxe::safe::Safe {
        theme,
        reason: why.into(),
        parts: crate::parts::changed(),
        log: crate::paths::state_dir().join("lutris-console.log"),
        windowed,
        output: output.into(),
    })
    .unwrap_or_else(|e| {
        tracing::error!("the safe screen failed: {e}");
        lco_nxe::safe::SafeAct::Quit
    });
    // (nothing covers the screen after it either)
    lco_desktop::entrance::lift();
    match after(act, home().as_deref(), Some(config_dir), tried.as_deref()) {
        After::Quit => {}
        After::Restart => tracing::error!("cannot start again: {}", restart()),
        After::RestartWith(id) => {
            tracing::error!("cannot start again: {}", restart_with_theme(&id))
        }
        After::RestartAsNxe => {
            tracing::error!("cannot start again: {}", restart_with_theme(ID))
        }
    }
}

/// Is NXE the theme to show? It is when it is saved, and when nothing is saved (a first start).
pub fn chosen(saved: Option<&str>) -> bool {
    matches!(saved, None | Some(ID))
}

/// 9b.2: may Live offer and start this theme? Not a contract check (`_golden-*`) or a probe (`_probe-*`) of the repository,
/// not a shelved one, and one that stands on its own (no `extends`, which needs the old theme system's `base`). The Themes
/// page and the routing of the saved id both ask this, so they never differ. Tests still load any folder through
/// `Options.theme`.
fn offered(folder_id: &str, m: &lco_themes::manifest::Manifest) -> bool {
    !folder_id.starts_with("_golden-")
        && !folder_id.starts_with("_probe-")
        && !m.shelved
        && m.extends.is_none()
}

/// 9b.1: the saved id names an installed theme of the Theme API that Live can show (see [`offered`]). `None`: not such a theme.
pub fn api_theme(id: &str, roots: &lco_themes::ThemeRoots) -> Option<lco_nxe::apitheme::ApiTheme> {
    let l = roots.locate(id)?;
    let m = lco_themes::manifest::load(&l.dir, &l.id).manifest?;
    offered(&l.id, &m).then_some(lco_nxe::apitheme::ApiTheme { dir: l.dir })
}

/// 9b.2: which host shows the saved theme.
pub enum Route {
    /// NXE: saved, nothing saved, or a saved id Live cannot show
    Nxe,
    /// a theme of the Theme API that Live shows
    Api(lco_nxe::apitheme::ApiTheme),
}

/// Which host the saved id goes to. Every saved id that is not NXE and not [`offered`] starts NXE with a warning: a deleted
/// theme, a golden or probe, a shelved one, one that extends another, a broken manifest, a garbage id. The Hub is not
/// reachable from here.
fn route(saved: Option<&str>, roots: &lco_themes::ThemeRoots) -> Route {
    let Some(id) = saved.filter(|id| !chosen(Some(id))) else {
        return Route::Nxe;
    };
    match api_theme(id, roots) {
        Some(t) => Route::Api(t),
        None => {
            tracing::warn!(
                "the saved theme {id} cannot be shown by this program (not installed, shelved or not standalone): starting NXE"
            );
            Route::Nxe
        }
    }
}

/// What NXE's Themes page lists beside itself: the installed themes of the Theme API that Live can start ([`offered`]).
fn rows(roots: &lco_themes::ThemeRoots) -> Vec<ThemeRow> {
    roots
        .list()
        .0
        .into_iter()
        .filter_map(|l| {
            let m = lco_themes::manifest::load(&l.dir, &l.id).manifest?;
            // (a copy of NXE's own folder is not another theme: the saved id `nxe` always is the console's own)
            if chosen(Some(&l.id)) || !offered(&l.id, &m) {
                return None;
            }
            Some(ThemeRow {
                id: l.id,
                name: m.name,
                author: m.authors.join(", "),
                version: m.version,
                license: m.license.unwrap_or_default(),
                user: l.origin == lco_themes::Origin::User,
                preview: m.preview.map(|p| l.dir.join(p)).filter(|p| p.is_file()),
            })
        })
        .collect()
}

/// 9b.2: the name of the non-NXE theme the safe screen is about: the one the failed start tried (its override, else the saved
/// one) when Live would have shown it (as `show` routes). `None`: NXE (or nothing tried, or an id Live does not show).
fn failed_theme(tried: Option<&str>, roots: &lco_themes::ThemeRoots) -> Option<String> {
    let tried = tried?;
    if chosen(Some(tried)) {
        return None;
    }
    let l = roots.locate(tried)?;
    let m = lco_themes::manifest::load(&l.dir, &l.id).manifest?;
    offered(&l.id, &m).then_some(m.name)
}

pub struct Start<'a> {
    pub config_dir: &'a Path,
    pub output: &'a str,
    pub windowed: bool,
    pub trial: bool,
    /// the run's one writer of Lutris' categories and flags; `None`: no Lutris folder was found
    pub writer: Option<lco_core::categories::Writer>,
    /// Lutris' options of a game; `None`: no Lutris folder was found
    pub launch: Option<std::sync::Arc<lco_nxe::LaunchSetup>>,
    /// the theme to show instead of the saved one, for this start only ([`take_theme_override`])
    pub theme_override: Option<&'a str>,
}

/// Counts this start; `Err(why)` when NXE did not start twice in a row (the record is cleared, so the next start tries again).
/// NXE is its own fallback here (`begin(ID, ID)`): no other theme is written down.
fn boot_check(guard: &BootGuard) -> Result<(), String> {
    if guard.begin(ID) != BootDecision::Proceed {
        guard.finish_ok();
        return Err("it did not start twice in a row".into());
    }
    Ok(())
}

/// NXE cannot start: the reason goes on the safe screen. Nothing is saved (ui.toml keeps the choice) and no theme takes over.
fn give_up(why: String) -> Shown {
    tracing::error!("NXE: {why}");
    Shown::Failed(why)
}

pub enum Shown {
    /// the window was closed
    Closed,
    /// NXE could not be shown; the safe screen opens in its place, this is why (nothing is saved)
    Failed(String),
    /// the safe-mode chord was held on NXE
    Safe(String),
}

/// Show NXE, or the saved theme of the Theme API when Live can show it. When it cannot start, the safe screen takes its place:
/// the saved theme choice is left as it is.
pub fn show(s: &Start) -> Shown {
    let saved = attempted(s);
    let theme = match route(saved.as_deref(), &lco_themes::ThemeRoots::from_env()) {
        Route::Nxe => None,
        Route::Api(t) => Some(t),
    };
    let (Some(files), Some(home)) = (files(), home()) else {
        return give_up("its files are not there".into());
    };
    if let Err(e) = adopt_preview(
        &home,
        &home
            .parent()
            .and_then(Path::parent)
            .unwrap_or(&home)
            .join("lutris-console-nxe-preview"),
    ) {
        return give_up(format!("{}: {e}", home.display()));
    }
    let guard = BootGuard::new(&crate::paths::state_dir());
    // what is on trial when this start fails
    let shown = theme.as_ref().and_then(|t| t.dir.file_name());
    let shown = shown.map_or(ID.to_string(), |n| n.to_string_lossy().into_owned());
    if let Err(why) = boot_check(&guard) {
        return theme_back(&shown, &why).unwrap_or_else(|| give_up(why));
    }
    if let Err(e) = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("skia".into())
        .select()
    {
        guard.finish_ok();
        return give_up(format!("no Skia renderer: {e}"));
    }
    let _ = slint::set_xdg_app_id("org.lutrisconsole.Console");
    crate::install_quit_signals();
    // a theme that panics after this 10 s "good" mark is not counted by the boot guard (the same as NXE today)
    let good = {
        let d = crate::paths::state_dir();
        Box::new(move || BootGuard::new(&d).finish_ok())
    };
    let r = lco_nxe::run(Options {
        nxe: updated(),
        files,
        home,
        output: if s.windowed {
            String::new()
        } else {
            s.output.into()
        },
        windowed: s.windowed.then_some((1280, 720)),
        themes: rows(&lco_themes::ThemeRoots::from_env()),
        app_version: env!("CARGO_PKG_VERSION").into(),
        notice: None,
        trial: s.trial,
        config: s.config_dir.join("config.toml"),
        writer: s.writer.clone(),
        heroes: cache_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/heroes"),
        covers: cache_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/covers"),
        logos: cache_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/logos"),
        wide: cache_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/wide"),
        choose: cache_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/choose"),
        helper_cache: data_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/helper-cache"),
        facts: cache_home()
            .unwrap_or_else(std::env::temp_dir)
            .join("lutris-console/facts"),
        launch: s.launch.clone(),
        theme,
        good,
    });
    guard.finish_ok();
    match r {
        Ok(Ended::Quit) => Shown::Closed,
        Ok(Ended::Safe(why)) => Shown::Safe(why),
        Ok(Ended::Restart) if crate::told_to_quit() => Shown::Closed,
        Ok(Ended::Restart) => {
            tracing::info!("starting again, as asked on the Updates page");
            tracing::error!("cannot start again: {}", restart());
            Shown::Closed
        }
        Ok(Ended::Switch(id)) => {
            let saved = crate::ui_state::save_theme(s.config_dir, &id);
            if let Err(e) = &saved {
                tracing::error!("saving the theme choice failed: {e}");
            }
            if crate::told_to_quit() {
                tracing::info!("theme {id} was chosen: for the next start");
                return Shown::Closed;
            }
            tracing::info!("theme {id} was chosen: starting again");
            // when the choice cannot be written the new process is told (`LCO_THEME`), so the console does not just end
            let err = match saved {
                Ok(()) => restart(),
                Err(_) => restart_with_theme(&id),
            };
            tracing::error!("cannot start again: {err}");
            Shown::Closed
        }
        Err(e) => {
            let why = format!("{e:#}");
            theme_back(&shown, &why).unwrap_or_else(|| give_up(why))
        }
    }
}

/// The theme did not start. When this version of it is new here, the one before comes back, and the program starts again with it.
fn theme_back(id: &str, why: &str) -> Option<Shown> {
    if crate::told_to_quit() || !crate::parts::theme_failed(id, why) {
        return None;
    }
    tracing::error!("cannot start again: {}", restart());
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nxe_takes_the_previews_files_over_once_and_leaves_them() {
        let t = tempfile::tempdir().unwrap();
        let (p, h) = (t.path().join("preview"), t.path().join("data/nxe"));
        std::fs::create_dir_all(p.join("avatars/x")).unwrap();
        std::fs::create_dir_all(t.path().join("data")).unwrap();
        std::fs::write(p.join("settings.toml"), "seen = true").unwrap();
        std::fs::write(p.join("avatars/x/look.toml"), "a").unwrap();
        std::fs::write(p.join("program"), "b").unwrap();
        adopt_preview(&h, &p).unwrap();
        assert_eq!(
            std::fs::read_to_string(h.join("avatars/x/look.toml")).unwrap(),
            "a"
        );
        assert!(!h.join("program").exists() && p.join("settings.toml").exists());
        std::fs::write(h.join("settings.toml"), "mine").unwrap();
        adopt_preview(&h, &p).unwrap();
        assert_eq!(
            std::fs::read_to_string(h.join("settings.toml")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn a_start_that_failed_twice_in_a_row_gives_up_without_saving_a_theme() {
        let t = tempfile::tempdir().unwrap();
        let g = BootGuard::new(t.path());
        let mut why = None;
        for _ in 0..8 {
            if let Err(w) = boot_check(&g) {
                why = Some(w);
                break;
            }
        }
        let why = why.expect("it gives up in the end");
        assert!(why.contains("twice in a row"));
        // the give-up leads to the safe screen and writes nothing: ui.toml is as it was
        let cfg = tempfile::tempdir().unwrap();
        assert!(matches!(give_up(why), Shown::Failed(_)));
        assert!(crate::ui_state::load_theme(cfg.path()).is_none());
        crate::ui_state::save_theme(cfg.path(), ID).unwrap();
        let _ = give_up("no Skia renderer".into());
        assert_eq!(crate::ui_state::load_theme(cfg.path()).as_deref(), Some(ID));
        // the record is clear again: the next start tries
        assert!(boot_check(&g).is_ok());
    }

    /// a themes folder with one theme per name; `extra` is added to its `theme.toml`
    fn themes_folder(list: &[(&str, &str)]) -> (tempfile::TempDir, lco_themes::ThemeRoots) {
        let t = tempfile::tempdir().unwrap();
        for (id, extra) in list {
            let d = t.path().join(id);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("theme.toml"),
                format!(
                    "id = \"{id}\"\nname = \"Name of {id}\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\nsummary = \"s\"\nauthors = [\"a\"]\nlicense = \"GPL-3.0-only\"\n{extra}\n[screens]\nimplemented = []\n"
                ),
            )
            .unwrap();
            std::fs::write(d.join("theme.slint"), "").unwrap();
        }
        let roots = lco_themes::ThemeRoots::new(vec![t.path().to_path_buf()]);
        (t, roots)
    }

    const MIX: [(&str, &str); 6] = [
        ("mine", ""),
        ("_golden-x", ""),
        ("_probe-y", ""),
        ("old", "shelved = true\n"),
        ("ext", "extends = \"other\"\n"),
        ("another", ""),
    ];

    #[test]
    fn the_themes_page_lists_nxe_beside_real_api_themes_and_never_goldens_probes_or_shelved() {
        let (_t, roots) = themes_folder(&MIX);
        let mut ids: Vec<String> = rows(&roots).into_iter().map(|r| r.id).collect();
        ids.sort();
        assert_eq!(ids, ["another", "mine"]);
        // the routing of the saved id asks the same question
        for id in ["mine", "another"] {
            assert!(api_theme(id, &roots).is_some(), "{id}");
        }
        for id in ["_golden-x", "_probe-y", "old", "ext", "nothing"] {
            assert!(api_theme(id, &roots).is_none(), "{id}");
        }
        assert!(
            !chosen(Some("mine")),
            "NXE's own id is the only one `chosen` takes"
        );
        // the repository's own folder: goldens and probes of it are not offered either
        let repo = lco_themes::ThemeRoots::new(vec![
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes"),
        ]);
        assert!(api_theme("_golden-api1", &repo).is_none());
        assert!(
            rows(&repo)
                .iter()
                .all(|r| !r.id.starts_with("_golden-") && !r.id.starts_with("_probe-")),
            "{:?}",
            rows(&repo).iter().map(|r| &r.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_saved_id_that_is_not_offered_starts_nxe_and_the_hub_is_not_reachable() {
        let (_t, roots) = themes_folder(&MIX);
        assert!(matches!(route(None, &roots), Route::Nxe));
        assert!(matches!(route(Some("nxe"), &roots), Route::Nxe));
        assert!(matches!(route(Some("mine"), &roots), Route::Api(_)));
        // shelved, extends, golden, probe, deleted, garbage: all NXE (with a warning)
        for id in [
            "old",
            "ext",
            "_golden-x",
            "_probe-y",
            "deleted-since",
            "../x",
            "",
        ] {
            assert!(matches!(route(Some(id), &roots), Route::Nxe), "{id:?}");
        }
        // a golden of the repository and a broken manifest
        let repo = lco_themes::ThemeRoots::new(vec![
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes"),
        ]);
        assert!(matches!(route(Some("_golden-api1"), &repo), Route::Nxe));
        let (t, roots) = themes_folder(&[]);
        let d = t.path().join("broken");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("theme.toml"), "this is = = not toml [").unwrap();
        assert!(matches!(route(Some("broken"), &roots), Route::Nxe));
    }

    #[test]
    fn a_choice_that_cannot_be_written_restarts_with_the_theme_in_the_environment() {
        use lco_nxe::safe::SafeAct;
        let t = tempfile::tempdir().unwrap();
        // a file where the settings folder should be: nothing can be written there
        let blocked = t.path().join("file");
        std::fs::write(&blocked, "x").unwrap();
        assert!(crate::ui_state::save_theme(&blocked, "nxe").is_err());
        assert_eq!(
            after(SafeAct::Nxe, None, Some(&blocked), None),
            After::RestartAsNxe
        );
        // SAFETY: this test is the only one that touches the theme variables
        unsafe {
            // the program's own restart sets both: honoured once, and both are gone after
            std::env::set_var(THEME_ENV, "mine");
            std::env::set_var(ONCE_ENV, "1");
            assert_eq!(take_theme_override().as_deref(), Some("mine"));
            assert_eq!(take_theme_override(), None);
            assert!(std::env::var_os(ONCE_ENV).is_none());
            // a LCO_THEME from a shell profile is ignored and removed
            std::env::set_var(THEME_ENV, "mine");
            assert_eq!(take_theme_override(), None);
            assert!(std::env::var_os(THEME_ENV).is_none());
            // the marker alone, or with another value, is not an override
            std::env::set_var(ONCE_ENV, "1");
            assert_eq!(take_theme_override(), None);
            std::env::set_var(THEME_ENV, "mine");
            std::env::set_var(ONCE_ENV, "0");
            assert_eq!(take_theme_override(), None);
            // the safe note carries the theme that was tried, and both are gone after
            std::env::set_var(SAFE_ENV, "why");
            std::env::set_var(SAFE_THEME_ENV, "mine");
            let n = take_safe_note().unwrap();
            assert_eq!(
                (n.why.as_str(), n.attempted.as_deref()),
                ("why", Some("mine"))
            );
            assert_eq!(take_safe_note(), None);
            assert!(std::env::var_os(SAFE_THEME_ENV).is_none());
        }
    }

    fn start<'a>(dir: &'a Path, over: Option<&'a str>) -> Start<'a> {
        Start {
            config_dir: dir,
            output: "",
            windowed: true,
            trial: true,
            writer: None,
            launch: None,
            theme_override: over,
        }
    }

    #[test]
    fn an_override_beats_the_saved_theme_in_the_attempt_the_route_and_the_safe_screen() {
        use lco_nxe::safe::SafeAct;
        let (_t, roots) = themes_folder(&MIX);
        let cfg = tempfile::tempdir().unwrap();
        crate::ui_state::save_theme(cfg.path(), "another").unwrap();
        // override X with saved Y: the attempt is X, it routes to X, the screen is about X
        let s = start(cfg.path(), Some("mine"));
        assert_eq!(attempted(&s).as_deref(), Some("mine"));
        assert!(matches!(
            route(attempted(&s).as_deref(), &roots),
            Route::Api(_)
        ));
        assert_eq!(
            failed_theme(attempted(&s).as_deref(), &roots).as_deref(),
            Some("Name of mine")
        );
        // Try again retries X, not the saved Y; Go back to NXE writes ui.toml
        assert_eq!(
            after(SafeAct::Retry, None, Some(cfg.path()), Some("mine")),
            After::RestartWith("mine".into())
        );
        assert_eq!(
            after(SafeAct::Retry, None, Some(cfg.path()), Some("another")),
            After::Restart
        );
        // override nxe with saved X: not X's fault, NXE's screen, and retry goes to NXE
        let s = start(cfg.path(), Some("nxe"));
        assert!(matches!(
            route(attempted(&s).as_deref(), &roots),
            Route::Nxe
        ));
        assert_eq!(failed_theme(attempted(&s).as_deref(), &roots), None);
        assert_eq!(
            after(SafeAct::Retry, None, Some(cfg.path()), Some("nxe")),
            After::RestartWith("nxe".into())
        );
        // override X with nothing saved or NXE saved: the screen is about X and offers the way back to NXE
        let empty = tempfile::tempdir().unwrap();
        let s = start(empty.path(), Some("mine"));
        assert_eq!(
            failed_theme(attempted(&s).as_deref(), &roots).as_deref(),
            Some("Name of mine")
        );
        assert_eq!(
            after(SafeAct::Retry, None, Some(empty.path()), Some("mine")),
            After::RestartWith("mine".into())
        );
        // no override: the saved theme, and nothing saved is NXE (a plain restart)
        assert_eq!(attempted(&start(empty.path(), None)), None);
        assert_eq!(
            after(SafeAct::Retry, None, Some(empty.path()), None),
            After::Restart
        );
        // an override Live cannot show starts NXE
        assert!(matches!(route(Some("deleted-since"), &roots), Route::Nxe));
    }

    #[test]
    fn the_safe_screen_is_about_the_tried_theme_and_back_to_nxe_writes_the_choice() {
        use lco_nxe::safe::SafeAct;
        let (_t, roots) = themes_folder(&MIX);
        let cfg = tempfile::tempdir().unwrap();
        assert_eq!(failed_theme(None, &roots), None, "nothing saved: NXE");
        assert_eq!(failed_theme(Some("nxe"), &roots), None);
        assert_eq!(
            failed_theme(Some("mine"), &roots).as_deref(),
            Some("Name of mine")
        );
        assert_eq!(
            failed_theme(Some("deleted-since"), &roots),
            None,
            "gone: NXE's screen"
        );
        crate::ui_state::save_theme(cfg.path(), "mine").unwrap();
        // Try again keeps the theme
        assert_eq!(
            after(SafeAct::Retry, None, Some(cfg.path()), Some("mine")),
            After::Restart
        );
        assert_eq!(
            crate::ui_state::load_theme(cfg.path()).as_deref(),
            Some("mine")
        );
        // Go back to NXE writes ui.toml
        assert_eq!(
            after(SafeAct::Nxe, None, Some(cfg.path()), Some("mine")),
            After::Restart
        );
        assert_eq!(
            crate::ui_state::load_theme(cfg.path()).as_deref(),
            Some("nxe")
        );
        // quitting changes nothing
        crate::ui_state::save_theme(cfg.path(), "mine").unwrap();
        assert_eq!(
            after(SafeAct::Quit, None, Some(cfg.path()), None),
            After::Quit
        );
        assert_eq!(
            crate::ui_state::load_theme(cfg.path()).as_deref(),
            Some("mine")
        );
    }

    #[test]
    fn no_saved_theme_starts_nxe_and_another_saved_theme_does_not() {
        assert!(chosen(None));
        assert!(chosen(Some("nxe")));
        assert!(!chosen(Some("mine")));
    }

    #[test]
    fn the_safe_screen_buttons_do_what_they_say() {
        use lco_nxe::safe::SafeAct;
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("settings.toml"), "x = 1").unwrap();
        assert_eq!(
            after(SafeAct::Retry, Some(t.path()), None, None),
            After::Restart
        );
        assert!(
            t.path().join("settings.toml").is_file(),
            "retry keeps the settings"
        );
        assert_eq!(
            after(SafeAct::Quit, Some(t.path()), None, None),
            After::Quit
        );
        assert_eq!(after(SafeAct::Log, Some(t.path()), None, None), After::Quit);
        assert_eq!(
            after(SafeAct::Reset, Some(t.path()), None, None),
            After::Restart
        );
        assert!(!t.path().join("settings.toml").exists());
        // put aside, not deleted
        let kept = std::fs::read_dir(t.path()).unwrap().count();
        assert_eq!(kept, 1);
        assert_eq!(after(SafeAct::Reset, None, None, None), After::Restart);
    }

    #[test]
    fn the_chord_of_the_console_opens_the_safe_screen() {
        // the keyboard chord and the pad chord are the Hub's own (lco-themes::panic), Live reports them as `Ended::Safe`
        assert!(lco_themes::panic::keyboard_combo(true, true, true, true));
        assert!(!lco_themes::panic::keyboard_combo(true, true, false, true));
        let mut t = lco_themes::panic::PanicTracker::default();
        let t0 = std::time::Instant::now();
        assert!(!t.pad(true, true, t0));
        assert!(t.pad(true, true, t0 + lco_themes::panic::HOLD));
        assert!(matches!(
            Shown::Safe(lco_nxe::SAFE_CHORD.into()),
            Shown::Safe(w) if w.contains("chord")
        ));
    }

    #[test]
    fn nxe_without_a_preview_gets_an_empty_folder() {
        let t = tempfile::tempdir().unwrap();
        adopt_preview(&t.path().join("nxe"), &t.path().join("none")).unwrap();
        assert!(t.path().join("nxe").is_dir());
    }

    #[test]
    fn nxe_lists_a_theme_that_is_not_shelved_with_its_name() {
        // (a copy of NXE's own folder among them is NXE, which every list begins with already)
        let (_t, roots) = themes_folder(&[("kept", ""), ("away", "shelved = true\n"), (ID, "")]);
        let r = rows(&roots);
        let ids: Vec<_> = r.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["kept"]);
        assert!(r.iter().all(|t| !t.name.is_empty() && t.id != ID));
    }
}
