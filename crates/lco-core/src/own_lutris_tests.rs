use super::*;
use std::cell::Cell;

struct Pc {
    dir: tempfile::TempDir,
    before: LutrisPaths,
}

fn put(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A Lutris of the system that Foyer worked with, its settings in `~/.config/lutris` as with an older one when `old`.
fn pc(old: bool) -> Pc {
    let dir = tempfile::tempdir().unwrap();
    let (data, conf) = (dir.path().join("data"), dir.path().join("config"));
    let l = data.join("lutris");
    let set = if old { conf.join("lutris") } else { l.clone() };
    put(
        &set.join("lutris.conf"),
        "[lutris]\npga_path = PGA\nshow_advanced_options = True\nrunner_dir = /elsewhere\npreferred_theme = light\n[services]\nsteam = True\n"
            .replace("PGA", &l.join("pga.db").to_string_lossy())
            .as_str(),
    );
    put(&set.join("system.yml"), "system:\n  mangohud: true\n");
    put(
        &set.join("runners/wine.yml"),
        "wine:\n  version: wine-ge-8-26-x86_64\n",
    );
    put(
        &set.join("games/doom-1.yml"),
        "game:\n  exe: /g/doom.exe\nwine:\n  version: lutris-7.2\n",
    );
    for v in [
        "wine/wine-ge-8-26-x86_64",
        "wine/lutris-7.2",
        "wine/unused",
        "zdoom",
    ] {
        put(&l.join("runners").join(v).join("bin/run"), v);
    }
    put(&l.join("runtime/dxvk/v2/d3d11.dll"), "dxvk");
    put(&l.join("coverart/doom.jpg"), "cover");
    put(&l.join("steamgrid/config.json"), "{\"api_key\":\"k\"}");
    let icons = data.join("icons/hicolor/128x128/apps");
    put(&icons.join("lutris_doom.png"), "icon");
    put(&icons.join("firefox.png"), "no");
    let c = rusqlite::Connection::open(l.join("pga.db")).unwrap();
    c.execute_batch(
        "PRAGMA journal_mode=WAL; CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT);
         INSERT INTO games VALUES (7, 'Doom'), (9, 'Hades');",
    )
    .unwrap();
    let d = dir.path().to_path_buf();
    let before = LutrisPaths::of_the_system(&|k| match k {
        "HOME" => Some(d.clone().into()),
        "XDG_DATA_HOME" => Some(d.join("data").into()),
        "XDG_CONFIG_HOME" => Some(d.join("config").into()),
        _ => None,
    });
    Pc { dir, before }
}

fn text(p: PathBuf) -> String {
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn somebody_who_used_foyer_before_gets_a_copy_with_the_same_numbers() {
    for old in [false, true] {
        let pc = pc(old);
        let own = pc.dir.path().join("own");
        let was = std::fs::read(&pc.before.pga_path).unwrap();
        let did = ready(&pc.before, &own, true, &|_| Ok(())).unwrap();
        assert_eq!(did, Ready::Copied(2));
        let c = rusqlite::Connection::open(own.join("pga.db")).unwrap();
        let id: i64 = c
            .query_row("SELECT id FROM games WHERE name = 'Hades'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(id, 9);
        // its settings, but none that leads back into the folders of the other one, and not its light look
        assert_eq!(
            text(own.join("lutris.conf")),
            "[lutris]\nshow_advanced_options = True\n[services]\nsteam = True\n"
        );
        assert!(text(own.join("system.yml")).contains("mangohud"));
        assert!(text(own.join("games/doom-1.yml")).contains("lutris-7.2"));
        assert_eq!(text(own.join("coverart/doom.jpg")), "cover");
        assert!(text(own.join("steamgrid/config.json")).contains("api_key"));
        assert_eq!(text(own.join("icons/lutris_doom.png")), "icon");
        assert!(!own.join("icons/firefox.png").exists());
        // the programs that a game needs, and no others
        assert_eq!(text(own.join("runtime/dxvk/v2/d3d11.dll")), "dxvk");
        assert!(
            own.join("runners/wine/wine-ge-8-26-x86_64/bin/run")
                .is_file()
        );
        assert!(own.join("runners/wine/lutris-7.2/bin/run").is_file());
        assert!(!own.join("runners/wine/unused").exists());
        assert!(!own.join("runners/zdoom").exists());
        // nothing of the other one was changed
        assert_eq!(std::fs::read(&pc.before.pga_path).unwrap(), was);
        assert!(pc.before.data_dir.join("runners/wine/unused").exists());
    }
}

#[test]
fn a_new_user_begins_with_an_empty_library_whatever_the_system_has() {
    let pc = pc(false);
    let own = pc.dir.path().join("own");
    let asked = Cell::new(0);
    let make = |o: &Path| {
        asked.set(asked.get() + 1);
        std::fs::write(o.join("pga.db"), "").map_err(|e| e.to_string())
    };
    assert_eq!(ready(&pc.before, &own, false, &make), Ok(Ready::Fresh));
    assert_eq!(asked.get(), 1);
    assert!(!own.join("system.yml").exists() && !own.join("games").exists());
}

#[test]
fn a_lutris_that_cannot_make_one_is_not_taken_for_ready() {
    let pc = pc(false);
    let own = pc.dir.path().join("own");
    assert!(ready(&pc.before, &own, false, &|_| Ok(())).is_err());
    assert!(ready(&pc.before, &own, false, &|_| Err("no gtk".into())).is_err());
    assert!(!own.join("pga.db").exists());
}

#[test]
fn a_copy_that_was_cut_off_is_made_again() {
    let pc = pc(false);
    let own = pc.dir.path().join("own");
    put(&own.join("pga.db.new"), "half");
    put(&own.join("coverart/doom.jpg"), "ha");
    let did = ready(&pc.before, &own, true, &|_| Err("no".into())).unwrap();
    assert_eq!(did, Ready::Copied(2));
    assert_eq!(text(own.join("coverart/doom.jpg")), "cover");
    assert!(!own.join("pga.db.new").exists());
}
