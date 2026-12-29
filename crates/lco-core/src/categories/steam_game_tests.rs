//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::paths::LutrisPaths;
use crate::policy::{FixtureRoot, Marker, WritePolicy};
use rusqlite::Connection;
use std::path::PathBuf;

/// The table `games` as Lutris 0.5.23 makes it (`lutris/database/schema.py`).
pub(crate) const GAMES: &str = "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT,
    installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT, directory TEXT, updated DATETIME,
    lastplayed INTEGER, installed INTEGER, installed_at INTEGER, year INTEGER, configpath TEXT,
    has_custom_banner INTEGER, has_custom_icon INTEGER, has_custom_coverart_big INTEGER, playtime REAL, service TEXT,
    service_id TEXT, discord_id TEXT);
    CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
    CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);";

/// A library of its own in `dir`, with a folder for the game files.
pub(crate) fn library(dir: &std::path::Path, schema: &str) -> Writer {
    std::fs::create_dir_all(dir.join("games")).unwrap();
    let paths = LutrisPaths::for_data_dir(dir);
    let con = Connection::open(&paths.pga_path).unwrap();
    con.execute_batch(schema).unwrap();
    // (ids of a test's own: the next one is a fixture's as well)
    con.execute("INSERT INTO games (id, name, slug, runner, installed) VALUES (900100, 'A Game', 'a-game', 'linux', 1)", [])
        .unwrap();
    let policy = WritePolicy::Fixture(FixtureRoot {
        root: dir.canonicalize().unwrap(),
        marker: Marker {
            dir: dir.into(),
            copy: false,
        },
    });
    Writer::new(paths, dir.join("bk"), policy)
}

fn files(w: &Writer) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(w.paths.settings_dir().join("games"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    l.sort();
    l
}

#[test]
fn a_slug_is_the_one_lutris_makes() {
    // (what `slugify` of Lutris 0.5.23 answers to each)
    for (name, slug) in [
        ("Half-Life 2: Episode One", "half-life-2-episode-one"),
        ("Pokémon – Édition  Été", "pokemon-edition-ete"),
        ("ÆON FLUX®", "on-flux"),
        ("  DOOM Eternal™ ", "doom-eternal"),
        ("Baldur's Gate 3", "baldurs-gate-3"),
        ("東方", ""),
        ("a_b - c", "a_b-c"),
        ("-- x --", "-x-"),
        ("NieR:Automata™", "nierautomata"),
        ("Straße 7", "strae-7"),
        ("Ōkami HD", "okami-hd"),
        ("Tab\tand\nline", "tab-and-line"),
        ("Half–Life", "halflife"),
    ] {
        assert_eq!(slugify(name), slug, "{name:?}");
    }
}

#[test]
fn a_game_of_steam_is_added_as_lutris_adds_one() {
    let t = tempfile::tempdir().unwrap();
    let w = library(t.path(), GAMES);
    let id = w.add_steam_game(99_999, "Pokémon: Sample™").unwrap();
    assert_eq!(id, 900_101);
    let lib = crate::library::Library::load(&w.paths).unwrap();
    let g = lib
        .games()
        .iter()
        .find(|g| g.id == id)
        .expect("it is there");
    assert_eq!(
        (g.name.as_str(), g.slug.as_str()),
        ("Pokémon: Sample™", "pokemon-sample")
    );
    assert_eq!((g.runner.as_str(), g.platform.as_str()), ("steam", "Linux"));
    assert_eq!(
        (g.service.as_str(), g.service_id.as_str()),
        ("steam", "99999")
    );
    assert!(g.installed && !g.hidden && g.lastplayed.is_none());
    assert!(g.installed_at.is_some() && g.configpath.starts_with("steam-99999-"));
    let file = w
        .paths
        .settings_dir()
        .join(format!("games/{}.yml", g.configpath));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "game:\n  appid: '99999'\n"
    );
    assert_eq!(
        crate::lutris_env::game_appid(&file).as_deref(),
        Some("99999")
    );
    let own: String = Connection::open(&w.paths.pga_path)
        .unwrap()
        .query_row(
            "SELECT installer_slug FROM games WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        own, "steam-99999",
        "Lutris finds it by this and does not add a second one"
    );
    // asked again it is the same game, and no file is left lying about
    assert_eq!(w.add_steam_game(99_999, "Pokémon: Sample™").unwrap(), id);
    assert_eq!(files(&w), [file]);
    // the library was saved before the first write
    assert_eq!(std::fs::read_dir(&w.backups).unwrap().count(), 1);
}

#[test]
fn a_game_that_lutris_took_out_keeps_its_name_and_its_row() {
    let t = tempfile::tempdir().unwrap();
    let w = library(t.path(), GAMES);
    let con = Connection::open(&w.paths.pga_path).unwrap();
    con.execute_batch(
        "INSERT INTO games (id, name, slug, installer_slug, runner, installed, configpath, service, service_id) VALUES \
         (900200, 'My own name', 'mine', 'steam-77', '', 0, '', 'steam', '77')",
    )
    .unwrap();
    assert_eq!(w.add_steam_game(77, "Its name in Steam").unwrap(), 900_200);
    let lib = crate::library::Library::load(&w.paths).unwrap();
    let g = lib.games().iter().find(|g| g.id == 900_200).unwrap();
    assert_eq!((g.name.as_str(), g.slug.as_str()), ("My own name", "mine"));
    assert!(g.installed && g.runner == "steam" && g.configpath.starts_with("steam-77-"));
}

#[test]
fn nothing_is_written_where_it_may_not_be() {
    let t = tempfile::tempdir().unwrap();
    let mut w = library(t.path(), GAMES);
    // a real game's number in a test library: the row and its file are taken back
    let con = Connection::open(&w.paths.pga_path).unwrap();
    con.execute("DELETE FROM games", []).unwrap();
    assert!(w.add_steam_game(5, "Five").is_err());
    let left: i64 = con
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!((left, files(&w).len()), (0, 0));
    w.policy = WritePolicy::Off("a trial".into());
    assert!(w.add_steam_game(5, "Five").is_err());
    assert_eq!(files(&w).len(), 0);
    // no folder of game files: none is made
    let bare = tempfile::tempdir().unwrap();
    let w = library(bare.path(), GAMES);
    std::fs::remove_dir(bare.path().join("games")).unwrap();
    assert!(w.add_steam_game(5, "Five").is_err());
    assert!(!bare.path().join("games").exists());
}

#[test]
fn a_name_without_letters_gets_the_number_as_its_slug() {
    let t = tempfile::tempdir().unwrap();
    let w = library(t.path(), GAMES);
    let id = w.add_steam_game(42, "東方").unwrap();
    let lib = crate::library::Library::load(&w.paths).unwrap();
    let g = lib.games().iter().find(|g| g.id == id).unwrap();
    assert_eq!((g.name.as_str(), g.slug.as_str()), ("東方", "steam-42"));
}
