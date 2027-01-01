use super::*;
use crate::categories::steam_world::{GAMES, library};
use rusqlite::Connection;

struct Pc {
    dir: tempfile::TempDir,
    w: Writer,
}

impl Pc {
    fn new() -> Pc {
        let dir = tempfile::tempdir().unwrap();
        let w = library(&dir.path().join("lutris"), GAMES);
        std::fs::create_dir_all(dir.path().join("steam/steamapps/common")).unwrap();
        Pc { dir, w }
    }
    fn roots(&self) -> Vec<PathBuf> {
        vec![
            self.dir.path().join("steam"),
            self.dir.path().join("no-steam"),
        ]
    }
    fn acf(&self, lib: &str, app: u32) -> PathBuf {
        self.dir
            .path()
            .join(lib)
            .join(format!("steamapps/appmanifest_{app}.acf"))
    }
    fn install(&self, lib: &str, app: u32, name: &str, state: u32) {
        let f = self.acf(lib, app);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n")).unwrap();
    }
    fn look(&self) -> Report {
        self.look_but(&[])
    }
    fn look_but(&self, hidden: &[u32]) -> Report {
        let hidden = hidden.iter().copied().collect();
        let kept = self.dir.path().join("kept.json");
        follow(&self.w, &self.roots(), &kept, &hidden).unwrap()
    }
    fn sql(&self, q: &str) {
        Connection::open(&self.w.paths.pga_path)
            .unwrap()
            .execute_batch(q)
            .unwrap();
    }
    fn names(&self) -> Vec<String> {
        let c = Connection::open(&self.w.paths.pga_path).unwrap();
        let mut st = c
            .prepare(
                "SELECT name FROM games WHERE installed = 1 AND runner = 'steam' ORDER BY name",
            )
            .unwrap();
        let l = st.query_map([], |r| r.get(0)).unwrap();
        l.map(Result::unwrap).collect()
    }
}

#[test]
fn what_is_installed_in_steam_comes_in_once_and_goes_when_steam_has_it_no_more() {
    let pc = Pc::new();
    pc.install("steam", 620, "Portal 2", 4);
    pc.install("steam", 1_145_360, "Hades", 4);
    // no games, and one that is still being fetched
    pc.install("steam", 228_980, "Steamworks Common Redistributables", 4);
    pc.install("steam", 2_805_730, "Proton 9.0", 4);
    pc.install("steam", 570, "Dota 2", 1026);
    let r = pc.look();
    assert_eq!((r.found, r.installed, r.added, r.gone), (true, 2, 2, 0));
    assert_eq!(pc.names(), ["Hades", "Portal 2"]);
    assert_eq!(pc.look().added, 0);
    // it is whole now
    pc.install("steam", 570, "Dota 2", 4);
    assert_eq!(pc.look().added, 1);
    // an update is not the end of it
    pc.install("steam", 570, "Dota 2", 1030);
    assert_eq!(pc.look().gone, 0);
    std::fs::remove_file(pc.acf("steam", 620)).unwrap();
    assert_eq!(pc.look().gone, 1);
    assert_eq!(pc.names(), ["Dota 2", "Hades"]);
    // and installed again
    pc.install("steam", 620, "Portal 2", 4);
    assert_eq!(pc.look().added, 1);
    assert_eq!(pc.names(), ["Dota 2", "Hades", "Portal 2"]);
}

#[test]
fn a_game_that_is_there_already_is_not_added_and_never_taken_out() {
    let pc = Pc::new();
    // one that Lutris found, and one that somebody added by hand: only its game file has the number
    pc.sql("INSERT INTO games (id, name, slug, runner, installed, service, service_id, installer_slug) VALUES \
            (900200, 'Portal 2', 'portal-2', 'steam', 1, 'steam', '620', 'steam-620')");
    pc.sql(
        "INSERT INTO games (id, name, slug, runner, installed, configpath) VALUES \
            (900201, 'My Hades', 'hades', 'steam', 1, 'hades-1')",
    );
    let yml = pc.w.paths.settings_dir().join("games/hades-1.yml");
    std::fs::write(yml, "game:\n  appid: 1145360\n").unwrap();
    pc.install("steam", 620, "Portal 2", 4);
    pc.install("steam", 1_145_360, "Hades", 4);
    assert_eq!(pc.look().added, 0);
    assert_eq!(pc.names(), ["My Hades", "Portal 2"]);
    std::fs::remove_file(pc.acf("steam", 620)).unwrap();
    assert_eq!(pc.look().gone, 0);
    assert_eq!(pc.names(), ["My Hades", "Portal 2"]);
}

#[test]
fn one_that_the_user_took_out_stays_out_until_it_is_installed_anew() {
    let pc = Pc::new();
    // (what Steam brings for itself stays when the last game goes; a Steam with nothing at all is one that was just set up)
    pc.install("steam", 228_980, "Steamworks Common Redistributables", 4);
    pc.install("steam", 620, "Portal 2", 4);
    pc.look();
    pc.sql("UPDATE games SET installed = 0, runner = '' WHERE service_id = '620'");
    assert_eq!(pc.look().added, 0);
    assert_eq!(pc.look().added, 0);
    std::fs::remove_file(pc.acf("steam", 620)).unwrap();
    pc.look();
    pc.install("steam", 620, "Portal 2", 4);
    assert_eq!(pc.look().added, 1);
}

#[test]
fn a_drive_that_is_not_there_takes_nothing_out() {
    let pc = Pc::new();
    let other = pc.dir.path().join("drive");
    std::fs::write(
        pc.dir.path().join("steam/steamapps/libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n\t\"path\"\t\t\"{}\"\n}}\n",
            other.display()
        ),
    )
    .unwrap();
    pc.install("drive", 620, "Portal 2", 4);
    assert_eq!(pc.look().added, 1);
    std::fs::rename(&other, pc.dir.path().join("away")).unwrap();
    // what is on the others goes on coming in
    pc.install("steam", 400, "Portal", 4);
    let r = pc.look();
    assert_eq!((r.added, r.gone), (1, 0));
    assert_eq!(pc.names(), ["Portal", "Portal 2"]);
    std::fs::rename(pc.dir.path().join("away"), &other).unwrap();
    assert_eq!(pc.look().gone, 0);
}

#[test]
fn without_steam_nothing_happens() {
    let pc = Pc::new();
    std::fs::remove_dir_all(pc.dir.path().join("steam")).unwrap();
    assert_eq!(pc.look(), Report::default());
    assert!(!pc.dir.path().join("kept.json").exists());
}

#[test]
fn one_from_the_list_of_lutris_goes_too_and_has_its_settings_again_when_it_is_back() {
    let pc = Pc::new();
    pc.sql("INSERT INTO games (id, name, slug, runner, installed, service, service_id, installer_slug, configpath) VALUES \
            (900200, 'Portal 2', 'portal-2', 'steam', 1, 'steam', '620', 'steam-620', 'steam-620-1700000000')");
    let yml = (pc.w.paths.settings_dir()).join("games/steam-620-1700000000.yml");
    std::fs::write(&yml, "game:\n  appid: '620'\nsystem:\n  gamemode: true\n").unwrap();
    pc.install("steam", 620, "Portal 2", 4);
    pc.install("steam", 400, "Portal", 4);
    assert_eq!((pc.look().added, pc.look().gone), (1, 0));
    std::fs::remove_file(pc.acf("steam", 620)).unwrap();
    assert_eq!(pc.look().gone, 1);
    assert_eq!(pc.names(), ["Portal"]);
    pc.install("steam", 620, "Portal 2", 4);
    assert_eq!(pc.look().added, 1);
    let (id, config): (i64, String) = Connection::open(&pc.w.paths.pga_path)
        .unwrap()
        .query_row("SELECT id, configpath FROM games WHERE service_id = '620'", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!((id, config.as_str()), (900200, "steam-620-1700000000"));
    assert!(std::fs::read_to_string(yml).unwrap().contains("gamemode"));
}

#[test]
fn a_hidden_one_is_left_to_others_and_an_empty_steam_takes_nothing_out() {
    let pc = Pc::new();
    pc.install("steam", 620, "Portal 2", 4);
    pc.install("steam", 400, "Portal", 4);
    assert_eq!(pc.look_but(&[400]).added, 1);
    assert_eq!(pc.names(), ["Portal 2"]);
    std::fs::remove_file(pc.acf("steam", 620)).unwrap();
    std::fs::remove_file(pc.acf("steam", 400)).unwrap();
    assert_eq!(pc.look().gone, 0);
    assert_eq!(pc.names(), ["Portal 2"]);
}
