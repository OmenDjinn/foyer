//! Protocol 1.3 (protocol.md 5.8): a mod manager for one game. The permission `game_files`, what the sandbox opens and
//! hides for it, `mods.list`, `mods.act`, `mods.install`, and progress reaching the console.

mod common;
use common::*;
use lco_ext::host::{CallError, ModFile, WorkBridge, WorkError, mods_list_clean};
use lco_ext::manifest::{Severity, check_str};
use lco_ext::registry::GameRef;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const APPID: &str = "1091500";
const TAIL: &str = "[permissions]\ngame_files = [\"steam:1091500\"]\n";

/// A Steam library with the managed game, a neighbour and a prefix.
fn steam(root: &Path) -> PathBuf {
    let apps = root.join("Steam/steamapps");
    for d in [
        "common/The Game/bin",
        "common/Other Game",
        "compatdata/1091500/pfx/drive_c",
    ] {
        std::fs::create_dir_all(apps.join(d)).unwrap();
    }
    std::fs::write(apps.join("common/Other Game/save.dat"), "theirs").unwrap();
    std::fs::write(
        apps.join("libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            root.join("Steam").display()
        ),
    )
    .unwrap();
    std::fs::write(
        apps.join("appmanifest_1091500.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"1091500\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"The Game\"\n\t\"buildid\"\t\t\"77\"\n}\n",
    )
    .unwrap();
    root.join("Steam")
}

fn managed(name: &str) -> GameRef {
    let mut g = game(name);
    g.ids.insert("steam_appid".into(), APPID.into());
    g
}

type Heard = (String, Option<f64>, String, bool);

#[derive(Default)]
struct Bridge {
    progress: Mutex<Vec<Heard>>,
}

impl WorkBridge for Bridge {
    fn downloads_add(&self, _: &str, _: &Value) -> Result<Value, WorkError> {
        Err(WorkError::Unavailable("no".into()))
    }
    fn downloads_list(&self, _: &str) -> Result<Value, WorkError> {
        Err(WorkError::Unavailable("no".into()))
    }
    fn downloads_cancel(&self, _: &str, _: &str) -> Result<Value, WorkError> {
        Err(WorkError::Unavailable("no".into()))
    }
    fn nexus(&self, _: &str, _: &str, _: &Value) -> Result<Value, WorkError> {
        Err(WorkError::Unavailable("no".into()))
    }
    fn mods_update(&self, _: &str, _: &Value) -> Result<Value, WorkError> {
        Err(WorkError::Unavailable("no".into()))
    }
    fn progress(&self, ext_id: &str, fraction: Option<f64>, text: &str, done: bool) {
        self.progress
            .lock()
            .unwrap()
            .push((ext_id.into(), fraction, text.into(), done));
    }
}

/// A host with the library above; the folder lives as long as the environment.
fn with_steam(b: Arc<Bridge>) -> (Env, PathBuf, tempfile::TempDir) {
    let t = tempfile::Builder::new()
        .prefix("lco-13-")
        .tempdir_in(scratch())
        .unwrap();
    let root = steam(&t.path().canonicalize().unwrap());
    let r = root.to_string_lossy().into_owned();
    let e = env_with(move |c| {
        c.known_paths.insert("steam_root".into(), vec![r]);
        c.work = Some(b);
    });
    (e, root.join("steamapps"), t)
}

/// A switched-off manager looks after no game: the console takes the game's Mods button and row away. A Mods menu that is
/// still open can say which one it was.
#[test]
fn a_manager_that_is_switched_off_is_no_games_manager() {
    let (e, _apps, _t) = with_steam(Default::default());
    fake("t.mm").kinds(&["mods"]).tail(TAIL).activate(&e);
    let g = managed("__modlist__");
    assert_eq!(e.host.mods_manager(&g).as_deref(), Some("t.mm"));
    e.host.disable("t.mm").unwrap();
    assert_eq!(e.host.mods_manager(&g), None);
    assert!(e.host.mods_manager_off(&g).is_some());
    assert_eq!(e.host.mods_manager_off(&game("Tetris")), None);
    e.host.enable("t.mm").unwrap();
    assert_eq!(e.host.mods_manager(&g).as_deref(), Some("t.mm"));
}

#[test]
fn the_list_of_the_managed_game_reaches_the_page() {
    let (e, apps, _t) = with_steam(Default::default());
    fake("t.mm").kinds(&["mods"]).tail(TAIL).activate(&e);
    fake("t.plain").kinds(&["mods"]).activate(&e);
    let g = managed("__modlist__");
    assert_eq!(e.host.mods_manager(&g).as_deref(), Some("t.mm"));
    assert_eq!(e.host.mods_manager(&game("Tetris")), None);
    assert_eq!(e.host.mods_open("t.mm", &g).unwrap()["list"], true);
    // only the manager of the game may open the list
    assert!(
        e.host
            .mods_open("t.plain", &g)
            .unwrap()
            .get("list")
            .is_none()
    );
    assert!(
        e.host
            .mods_open("t.mm", &game("__modlist__"))
            .unwrap()
            .get("list")
            .is_none()
    );
    let l = e.host.mods_list("t.mm", &g).unwrap();
    assert!(l.can_change);
    assert_eq!(l.rows.len(), 2);
    assert_eq!(
        (l.rows[0].id.as_str(), l.rows[0].order, l.rows[0].on),
        ("b", 1, true)
    );
    assert_eq!((l.rows[1].order, l.rows[1].movable), (0, false));
    let f: Value = serde_json::from_str(&read_data(&e, "t.mm", "files.json")).unwrap();
    assert_eq!(f["dir"], json!(apps.join("common/The Game")));
    assert_eq!(f["mods_dir"], json!(apps.join("common/The Game Mods")));
    assert_eq!(f["prefix"], json!(apps.join("compatdata/1091500/pfx")));
    assert_eq!((&f["build"], &f["running"]), (&json!("77"), &json!(false)));
    assert_eq!(
        (&f["updating"], &f["prefix_busy"]),
        (&json!(false), &json!(false))
    );
    let mut busy = managed("x");
    busy.running = true;
    assert!(!e.host.mods_list("t.mm", &busy).unwrap().can_change);
    // not its game, and a game that is gone
    assert!(matches!(
        e.host.mods_list("t.plain", &g),
        Err(CallError::Remote { .. })
    ));
    std::fs::remove_file(apps.join("appmanifest_1091500.acf")).unwrap();
    assert!(matches!(
        e.host.mods_list("t.mm", &g),
        Err(CallError::Remote { .. })
    ));
}

#[test]
fn a_steam_game_without_a_folder_in_the_library_gets_it_from_steam() {
    let (e, apps, _t) = with_steam(Default::default());
    fake("t.sees")
        .kinds(&["mods"])
        .tail("[permissions]\ngame_paths = true\n")
        .activate(&e);
    fake("t.plain").kinds(&["mods"]).activate(&e);
    let dir = |id: &str, g: &GameRef| e.host.mods_open(id, g).unwrap()["toast"]["text"].clone();
    let g = managed("__dir__");
    assert_eq!(dir("t.sees", &g), json!(apps.join("common/The Game")));
    assert_eq!(dir("t.plain", &g), "no folder", "not without game_paths");
    // the library's own word wins, and a game Steam does not have stays without one
    let mut own = managed("__dir__");
    own.dir = Some("/games/own".into());
    assert_eq!(dir("t.sees", &own), "/games/own");
    let mut gone = managed("__dir__");
    gone.ids.insert("steam_appid".into(), "7".into());
    assert_eq!(dir("t.sees", &gone), "no folder");
}

#[test]
fn a_change_is_asked_once_and_its_progress_reaches_the_console() {
    let b = Arc::new(Bridge::default());
    let (e, _, _t) = with_steam(b.clone());
    fake("t.mm").kinds(&["mods"]).tail(TAIL).activate(&e);
    let g = managed("x");
    let v = e
        .host
        .mods_act("t.mm", &g, "move", "b", Some(2), None)
        .unwrap();
    assert_eq!(v, json!({"ok": true, "toast": "done move"}));
    let f = ModFile {
        path: "/x/a.zip".into(),
        name: "A".into(),
        version: "1".into(),
        mod_id: 107,
        file_id: 5,
    };
    assert_eq!(
        e.host.mods_install("t.mm", &g, &f, None).unwrap()["toast"],
        "done A"
    );
    // the process dies in the middle: the change is not asked a second time
    assert!(
        e.host
            .mods_act("t.mm", &g, "disable", "b", None, None)
            .is_err()
    );
    let log = read_data(&e, "t.mm", "mods.log");
    let asked: Vec<Value> = log
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(asked.len(), 3, "{log}");
    assert_eq!(
        asked[0],
        json!(["mods.act", {"act": "move", "id": "b", "to": 2}])
    );
    assert_eq!(asked[1][1]["nexus"], json!({"mod_id": 107, "file_id": 5}));
    assert_eq!(asked[2][1], json!({"act": "disable", "id": "b"}));
    let p = b.progress.lock().unwrap();
    assert_eq!(p[0].0, "t.mm");
    assert_eq!((p[0].1, p[0].3), (Some(0.5), false));
    assert!(
        p[0].2.starts_with("half") && !p[0].2.contains('\x1b'),
        "{:?}",
        p[0]
    );
}

#[test]
fn the_box_opens_the_game_and_hides_its_neighbours() {
    if !lco_ext::supervisor::sandbox_available() {
        skip_or_fail("bwrap does not work here");
        return;
    }
    let (e, apps, _t) = with_steam(Default::default());
    fake("t.mm").kinds(&["mods"]).tail(TAIL).activate(&e);
    e.host
        .mods_act("t.mm", &managed("x"), "enable", "b", None, None)
        .unwrap();
    let r: Value = serde_json::from_str(&read_data(&e, "t.mm", "box.json")).unwrap();
    assert_eq!(r["link"], true, "a mod is hard-linked into the game: {r}");
    assert_eq!(r["prefix"], true, "{r}");
    assert_ne!(r["neighbour"], true, "{r}");
    assert_eq!(r["seen"], json!([]), "another game is hidden: {r}");
    assert_eq!(
        std::fs::read_to_string(apps.join("common/The Game/linked.txt")).unwrap(),
        "mod"
    );
    let left: Vec<_> = std::fs::read_dir(apps.join("common/Other Game"))
        .unwrap()
        .collect();
    assert_eq!(left.len(), 1);
}

#[test]
fn the_permission_is_checked_and_worded() {
    let head =
        "id = \"t.m\"\nname = \"M\"\nversion = \"1.0.0\"\napi = \"1\"\nprotocol_min = \"1.3\"\n";
    let run = "[run]\ncommand = [\"python3\", \"main.py\"]\n";
    let errors = |kinds: &str, files: &str| -> Vec<String> {
        check_str(
            &format!("{head}kinds = [{kinds}]\n{run}[permissions]\ngame_files = [{files}]\n"),
            None,
        )
        .diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.to_string())
        .collect()
    };
    assert!(
        errors("\"mods\"", "\"steam:1091500\"").is_empty(),
        "{:?}",
        errors("\"mods\"", "\"steam:1091500\"")
    );
    assert!(!errors("\"events\"", "\"steam:1091500\"").is_empty());
    for bad in [
        "\"1091500\"",
        "\"steam:\"",
        "\"steam:0\"",
        "\"steam:../x\"",
        "\"gog:1\"",
        "\"steam:12345678901\"",
    ] {
        assert!(!errors("\"mods\"", bad).is_empty(), "{bad}");
    }
    let m = check_str(
        &format!(
            "{head}kinds = [\"mods\"]\n{run}[permissions]\ngame_files = [\"steam:1091500\"]\n"
        ),
        None,
    )
    .manifest
    .unwrap();
    let lines = lco_ext::consent::lines(&m);
    let l = lines
        .iter()
        .find(|l| l.text.contains("1091500"))
        .expect("a consent line");
    assert_eq!(l.risk, lco_ext::consent::Risk::High);
}

#[test]
fn a_list_is_cleaned_before_the_page_shows_it() {
    let l = mods_list_clean(&json!({
        "title": "T\u{1b}[31m", "summary": "x".repeat(500), "can_change": "yes", "rows": [
            {"id": "a", "name": "A\nB", "order": 7, "on": true},
            {"id": "a", "name": "twice"}, {"id": ""}, {"name": "no id"}, 5,
            {"id": "n", "order": -3, "on": 1}],
    }));
    assert!(!l.title.contains('\u{1b}') && l.summary.chars().count() <= 121 && !l.can_change);
    assert_eq!(l.rows.len(), 2);
    assert!(!l.rows[0].name.contains('\n'));
    assert_eq!(
        (l.rows[1].name.as_str(), l.rows[1].order, l.rows[1].on),
        ("n", 0, false)
    );
    assert_eq!(mods_list_clean(&json!(null)).rows.len(), 0);
}
