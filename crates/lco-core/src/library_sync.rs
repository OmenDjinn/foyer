//! Foyer's own Lutris and the Lutris of the system have a library each (docs/components.md). While somebody wants it, the two hold the same
//! games: one that comes into the one comes into the other, and one that is taken out of the one goes out of the other.
//!
//! Only WHICH games there are is kept in step. What starts a game comes along once, when the game does: its settings, its pictures, its
//! categories. From then on each library goes its own way, as with the global launch options. Files of a game are never touched.
//!
//! No game stands twice. Two entries are the same game when (in this order)
//! 1. Steam's number is the same, wherever it stands: in the row, or only in the game's own file;
//! 2. the store and its number are the same;
//! 3. the program, its arguments and the Wine folder are the same;
//! 4. the program and the name are the same, and both stand together only once on each side: its options were changed in one of the two.
//!
//! The same name is never enough, and neither is the same program: a launcher or an emulator starts many games.
//!
//! When many games are gone at once, that is more likely a library that was lost than somebody who cleaned up: nothing is taken out then,
//! until the user says so. SPDX-License-Identifier: GPL-3.0-only

use crate::categories::Writer;
use crate::paths::LutrisPaths;
use crate::{Error, Result};
use rusqlite::types::Value;
use serde_yaml::Value as Yaml;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// What is taken over of a row, when both libraries have the column.
const COLUMNS: [&str; 19] = [
    "name",
    "sortname",
    "slug",
    "installer_slug",
    "parent_slug",
    "platform",
    "runner",
    "executable",
    "directory",
    "updated",
    "lastplayed",
    "installed_at",
    "year",
    "has_custom_banner",
    "has_custom_icon",
    "has_custom_coverart_big",
    "playtime",
    "service",
    "service_id",
];

/// The words of a game file that say what is started; which one it is depends on the runner.
const PROGRAMS: [&str; 8] = [
    "exe",
    "main_file",
    "iso",
    "appid",
    "game_id",
    "wua_rom",
    "project_path",
    "disk-a",
];

/// Which entries belong together, in a file beside our library: a new library begins anew.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Kept {
    /// the library the numbers on the right are of
    of: PathBuf,
    /// (ours, theirs)
    pairs: Vec<(Mark, Mark)>,
}

/// An entry, known again. The number alone is not enough: a library that was made anew gives the same numbers to other games.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
struct Mark {
    id: i64,
    config: String,
    slug: String,
}

impl Mark {
    fn of(e: &Entry) -> Mark {
        Mark {
            id: e.id,
            config: e.config.clone(),
            slug: e.text("slug").into(),
        }
    }
    /// (a game that was installed anew has another file of settings, one that was renamed another slug)
    fn is(&self, e: &Entry) -> bool {
        self.id == e.id && (self.config == e.config || self.slug == e.text("slug"))
    }
}

/// A game of a library.
#[derive(Debug, Clone, Default)]
struct Entry {
    id: i64,
    installed: bool,
    config: String,
    row: BTreeMap<&'static str, Value>,
    /// what it is known by, the surest first
    keys: [Option<String>; 4],
}

impl Entry {
    fn text(&self, column: &str) -> &str {
        match self.row.get(column) {
            Some(Value::Text(t)) => t,
            _ => "",
        }
    }
}

/// What the two libraries have, and what has to be done so that they hold the same games.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    /// games that are in both
    pub both: usize,
    /// so many of them are Steam's
    pub of_steam: usize,
    /// games that are to come to ours
    pub to_ours: usize,
    /// and to the other one
    pub to_theirs: usize,
    /// games that were taken out of the other one, and go out of ours
    pub out_of_ours: usize,
    /// and the other way round
    pub out_of_theirs: usize,
    /// so many are missing at once that somebody has to say that this is right
    pub held: bool,
    pairs: Vec<(Mark, Mark)>,
    halves: Vec<(Mark, Mark)>,
    add_ours: Vec<Entry>,
    add_theirs: Vec<Entry>,
    gone: [Vec<i64>; 2],
}

impl Plan {
    /// Is there anything to do?
    pub fn changes(&self) -> bool {
        self.to_ours + self.to_theirs + self.out_of_ours + self.out_of_theirs > 0
    }
}

/// The Lutris of the system that there is, its packaged one before the one from Flathub. `None`: there is none with a library.
pub fn of_the_system(home: &Path) -> Option<LutrisPaths> {
    let packaged = LutrisPaths::of_the_system(&|k| std::env::var_os(k));
    let flatpak = LutrisPaths::of_the_flatpak(home);
    [packaged, flatpak]
        .into_iter()
        .find(|p| p.pga_path.is_file())
}

/// Is this the library of the one from Flathub?
pub fn is_flatpak(p: &LutrisPaths) -> bool {
    p.data_dir
        .components()
        .any(|c| c.as_os_str() == "net.lutris.Lutris")
}

fn entries(w: &Writer) -> Result<Vec<Entry>> {
    let con = w.open_ro()?;
    let at = w.wrap();
    let has = columns(&con).map_err(&at)?;
    let wanted: Vec<&str> = (COLUMNS.iter().copied())
        .filter(|c| has.contains(*c))
        .collect();
    let sql = format!(
        "SELECT id, COALESCE(installed, 0), COALESCE(configpath, ''), {} FROM games",
        wanted.join(", ")
    );
    let mut st = con.prepare(&sql).map_err(&at)?;
    let rows = st
        .query_map([], |r| {
            let mut row = BTreeMap::new();
            for (i, c) in wanted.iter().enumerate() {
                let c = COLUMNS.iter().find(|x| *x == c).copied().unwrap_or("name");
                row.insert(c, r.get::<_, Value>(i + 3)?);
            }
            Ok(Entry {
                id: r.get(0)?,
                installed: r.get::<_, i64>(1)? == 1,
                config: r.get(2)?,
                row,
                keys: Default::default(),
            })
        })
        .map_err(&at)?;
    let mut l = rows
        .collect::<rusqlite::Result<Vec<Entry>>>()
        .map_err(&at)?;
    let games = w.paths.settings_dir().join("games");
    for e in &mut l {
        e.keys = keys(e, &games);
    }
    Ok(l)
}

fn columns(con: &rusqlite::Connection) -> rusqlite::Result<BTreeSet<String>> {
    con.prepare("SELECT name FROM pragma_table_info('games')")?
        .query_map([], |r| r.get(0))?
        .collect()
}

fn keys(e: &Entry, games: &Path) -> [Option<String>; 4] {
    let (service, number) = (e.text("service"), e.text("service_id").trim());
    let file = games.join(format!("{}.yml", e.config));
    let yml: Yaml = (!e.config.is_empty())
        .then(|| std::fs::read_to_string(file).ok())
        .flatten()
        .and_then(|t| serde_yaml::from_str(&t).ok())
        .unwrap_or_default();
    let game = yml.get("game").cloned().unwrap_or_default();
    let word = |k: &str| match game.get(k) {
        Some(Yaml::String(s)) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Some(Yaml::Number(n)) => Some(n.to_string()),
        _ => None,
    };
    let steam = match (service, e.text("runner")) {
        ("steam", _) if !number.is_empty() => Some(number.to_string()),
        (_, "steam") => word("appid").or_else(|| {
            let n = e.text("installer_slug").strip_prefix("steam-")?;
            Some(n.to_string())
        }),
        _ => None,
    };
    if let Some(n) = steam {
        return [Some(n), None, None, None];
    }
    let store = (!service.is_empty() && !number.is_empty()).then(|| format!("{service}:{number}"));
    let runner = e.text("runner");
    let program = (PROGRAMS.iter())
        .find_map(|k| Some((*k, word(k)?)))
        .map(|(k, p)| {
            // (a number or a name of a store is no path)
            if matches!(k, "appid" | "game_id") {
                return format!("{runner}:{p}");
            }
            let base = word("working_dir").unwrap_or_else(|| e.text("directory").into());
            format!("{runner}:{}", real(&p, &base))
        });
    let exact = program.as_ref().map(|p| {
        let prefix = word("prefix").map(|p| real(&p, "")).unwrap_or_default();
        format!("{p}\n{prefix}\n{}", word("args").unwrap_or_default())
    });
    let name: String = (e.text("name").chars())
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    [None, store, exact, program.map(|p| format!("{p}\n{name}"))]
}

/// The place a path of a game file means, so that two ways to write it are one. What is no path stays as it is.
fn real(p: &str, base: &str) -> String {
    let home = crate::policy::passwd_home().unwrap_or_default();
    let full = match p.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(p),
    };
    let full = match full.is_absolute() || base.is_empty() {
        true => full,
        false => Path::new(base).join(&full),
    };
    // (a folder that is not there, a drive that is not mounted for one, still loses its last slash)
    (full.canonicalize())
        .unwrap_or_else(|_| full.components().collect())
        .to_string_lossy()
        .into_owned()
}

/// What has to be done. Nothing is written. `theirs` is the other library.
pub fn look(ours: &Writer, theirs: &Writer) -> Result<Plan> {
    let (a, b) = (entries(ours)?, entries(theirs)?);
    let was = kept(ours, theirs);
    Ok(plan(a, b, &was.pairs))
}

fn plan(a: Vec<Entry>, b: Vec<Entry>, was: &[(Mark, Mark)]) -> Plan {
    let mut p = Plan::default();
    let index = |l: &[Entry]| -> HashMap<i64, usize> {
        (l.iter().enumerate()).map(|(i, e)| (e.id, i)).collect()
    };
    let (ia, ib) = (index(&a), index(&b));
    let find = |m: &Mark, l: &[Entry], at: &HashMap<i64, usize>| -> Option<usize> {
        (at.get(&m.id).copied()).filter(|i| l[*i].installed && m.is(&l[*i]))
    };
    let (mut done_a, mut done_b) = (vec![false; a.len()], vec![false; b.len()]);
    let mut pairs: Vec<(usize, usize)> = vec![];
    let mut broken = vec![];
    for pair in was {
        match (find(&pair.0, &a, &ia), find(&pair.1, &b, &ib)) {
            (Some(x), Some(y)) if !done_a[x] && !done_b[y] => {
                (done_a[x], done_b[y]) = (true, true);
                pairs.push((x, y));
            }
            (None, None) => {}
            (x, y) => broken.push((x, y, pair)),
        }
    }
    let often = |l: &[Entry], k: &String| {
        (l.iter().filter(|e| e.installed))
            .filter(|e| e.keys[3].as_ref() == Some(k))
            .count()
            > 1
    };
    for pass in 0..4 {
        let known = |l: &[Entry], done: &[bool]| -> HashMap<String, Vec<usize>> {
            let mut m: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, e) in l
                .iter()
                .enumerate()
                .filter(|(i, e)| e.installed && !done[*i])
            {
                if let Some(k) = &e.keys[pass] {
                    m.entry(k.clone()).or_default().push(i);
                }
            }
            m
        };
        let (ka, kb) = (known(&a, &done_a), known(&b, &done_b));
        for (k, l) in &ka {
            let Some(r) = kb.get(k) else { continue };
            // what stands more than once on a side is more than one game, whether or not the others have found theirs
            if pass == 3 && (often(&a, k) || often(&b, k)) {
                continue;
            }
            for (x, y) in l.iter().zip(r) {
                (done_a[*x], done_b[*y]) = (true, true);
                pairs.push((*x, *y));
            }
            // (the same game twice in one library is one game for the other)
            l.iter().skip(r.len()).for_each(|x| done_a[*x] = true);
            r.iter().skip(l.len()).for_each(|y| done_b[*y] = true);
        }
    }
    // one half of a pair that found no other: it was taken out on the other side
    for (x, y, pair) in broken {
        let (x, y) = (x.filter(|x| !done_a[*x]), y.filter(|y| !done_b[*y]));
        if let Some(x) = x {
            done_a[x] = true;
            p.gone[0].push(a[x].id);
        }
        if let Some(y) = y {
            done_b[y] = true;
            p.gone[1].push(b[y].id);
        }
        if x.is_some() || y.is_some() {
            p.halves.push(pair.clone());
        }
    }
    let left = |l: Vec<Entry>, done: &[bool]| -> Vec<Entry> {
        (l.into_iter().enumerate())
            .filter(|(i, e)| e.installed && !done[*i] && e.keys.iter().any(Option::is_some))
            .map(|(_, e)| e)
            .collect()
    };
    p.both = pairs.len();
    p.of_steam = (pairs.iter())
        .filter(|(x, _)| a[*x].keys[0].is_some())
        .count();
    p.pairs = (pairs.iter())
        .map(|(x, y)| (Mark::of(&a[*x]), Mark::of(&b[*y])))
        .collect();
    (p.out_of_ours, p.out_of_theirs) = (p.gone[0].len(), p.gone[1].len());
    p.held = (p.gone.iter()).any(|g| g.len() > 2 && g.len() * 3 > was.len())
        || (p.both == 0 && p.gone.iter().any(|g| !g.is_empty()));
    p.add_ours = left(b, &done_b);
    p.add_theirs = left(a, &done_a);
    (p.to_ours, p.to_theirs) = (p.add_ours.len(), p.add_theirs.len());
    p
}

fn file(ours: &Writer) -> PathBuf {
    ours.paths.data_dir.join("foyer-sync.json")
}

fn kept(ours: &Writer, theirs: &Writer) -> Kept {
    (std::fs::read(file(ours)).ok())
        .and_then(|t| serde_json::from_slice::<Kept>(&t).ok())
        .filter(|k| k.of == theirs.paths.pga_path)
        .unwrap_or_default()
}

/// Forget which entries belong together: nothing that is taken out from now on goes out on the other side, also when the two are kept in
/// step again later.
pub fn forget(ours: &Writer) {
    let _ = std::fs::remove_file(file(ours));
}

/// Do it. `all`: also take out what was held. Both libraries are copied before the first change of the day, as with every write.
/// Blocking: not for the thread of the window.
pub fn carry_out(ours: &Writer, theirs: &Writer, p: &Plan, all: bool) -> Result<()> {
    let mut pairs = p.pairs.clone();
    bring_programs(ours, theirs, &p.add_ours);
    let new = add(ours, theirs, &p.add_ours)?;
    pairs.extend(new.into_iter().zip(p.add_ours.iter().map(Mark::of)));
    // what is done is remembered step by step: the next look goes on from there
    let save = |pairs: &[(Mark, Mark)]| {
        let k = Kept {
            of: theirs.paths.pga_path.clone(),
            pairs: pairs.to_vec(),
        };
        crate::guide::write_json(&file(ours), &k)
    };
    save(&[pairs.clone(), p.halves.clone()].concat())?;
    let new = add(theirs, ours, &p.add_theirs)?;
    pairs.extend(p.add_theirs.iter().map(Mark::of).zip(new));
    save(&[pairs.clone(), p.halves.clone()].concat())?;
    if !p.held || all {
        ours.take_out(&p.gone[0])?;
        theirs.take_out(&p.gone[1])?;
        save(&pairs)?;
    }
    Ok(())
}

/// The programs of the games that come to us: a Wine version that only the system's Lutris has. In the other direction Lutris asks for
/// it by itself.
fn bring_programs(ours: &Writer, theirs: &Writer, games: &[Entry]) {
    if games.is_empty() {
        return;
    }
    let dir = theirs.paths.settings_dir();
    let mut files: Vec<PathBuf> = (games.iter())
        .map(|e| dir.join(format!("games/{}.yml", e.config)))
        .collect();
    // (a game that names no version ran with the one of the global options)
    if games.iter().any(|e| e.text("runner") == "wine") {
        files.push(dir.join("runners/wine.yml"));
    }
    let names = crate::own_lutris::words_of(&files);
    let (from, to) = (&theirs.paths.data_dir, &ours.paths.data_dir);
    if let Err(e) = crate::own_lutris::bring_programs(from, to, &names) {
        tracing::warn!("the library: a program of the system's Lutris did not come along: {e}");
    }
}

/// Put games of `from` into `to`. Gives the new entries, in the same order.
fn add(to: &Writer, from: &Writer, games: &[Entry]) -> Result<Vec<Mark>> {
    if games.is_empty() {
        return Ok(vec![]);
    }
    to.policy.check_db(&to.paths.pga_path)?;
    to.first_write_backup()?;
    let now = (std::time::SystemTime::now())
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut made: Vec<PathBuf> = vec![];
    let done = add_all(to, from, games, now, &mut made);
    if done.is_err() {
        made.iter().for_each(|f| drop(std::fs::remove_file(f)));
    }
    done
}

fn add_all(
    to: &Writer,
    from: &Writer,
    games: &[Entry],
    now: u64,
    made: &mut Vec<PathBuf>,
) -> Result<Vec<Mark>> {
    let (src, dst) = (
        from.paths.settings_dir().join("games"),
        to.paths.settings_dir().join("games"),
    );
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| Error::Io { path, source }
    };
    std::fs::create_dir_all(&dst).map_err(io(&dst))?;
    let categories = categories_of(from)?;
    let mut configs = vec![];
    for e in games {
        // (one from Steam's list is known by the name of its file: crate::steam_library)
        let listed = (e.keys[0].as_ref())
            .map(|n| format!("steam-{n}"))
            .filter(|s| e.config.starts_with(&format!("{s}-")));
        let slug = match (&listed, e.text("slug")) {
            (Some(s), _) => s,
            (_, "") => "game",
            (_, s) => s,
        };
        let (config, at) = (now..)
            .map(|t| format!("{slug}-{t}"))
            .map(|c| (c.clone(), dst.join(format!("{c}.yml"))))
            .find(|(_, f)| !f.exists())
            .unwrap_or_default();
        let was = src.join(format!("{}.yml", e.config));
        let text = match std::fs::read_to_string(&was) {
            Ok(t) => with_wine_of(&from.paths, e, t),
            // (a game without settings has none here either)
            Err(x) if x.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(x) => return Err(io(&was)(x)),
        };
        made.push(at.clone());
        std::fs::write(&at, text).map_err(io(&at))?;
        configs.push(config);
        pictures(&from.paths, &to.paths, e.text("slug"));
    }
    let mut con = to.open_rw()?;
    let w = to.wrap();
    let tx = con
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(&w)?;
    let has = columns(&tx).map_err(&w)?;
    let mut marks = vec![];
    for (e, name) in games.iter().zip(&configs) {
        let mut set: Vec<(&str, &Value)> = (e.row.iter())
            .filter(|(c, _)| has.contains(**c))
            .map(|(c, v)| (*c, v))
            .collect();
        let (config, one) = (Value::Text(name.clone()), Value::Integer(1));
        set.extend([("configpath", &config), ("installed", &one)]);
        // a row that was left of it has its categories and the time it was played: it comes back
        let before = left_of(&tx, e, &has).map_err(&w)?;
        if before.is_some() {
            set.retain(|(c, _)| !matches!(*c, "playtime" | "lastplayed" | "name" | "sortname"));
        }
        let values: Vec<&dyn rusqlite::ToSql> = set.iter().map(|c| c.1 as _).collect();
        let id = match before {
            Some(id) => {
                let what: Vec<String> = (set.iter().enumerate())
                    .map(|(i, c)| format!("{} = ?{}", c.0, i + 1))
                    .collect();
                let sql = format!("UPDATE games SET {} WHERE id = {id}", what.join(", "));
                tx.execute(&sql, &values[..]).map_err(&w)?;
                id
            }
            None => {
                let names: Vec<&str> = set.iter().map(|c| c.0).collect();
                let places: Vec<String> = (1..=set.len()).map(|i| format!("?{i}")).collect();
                let sql = format!(
                    "INSERT INTO games ({}) VALUES ({})",
                    names.join(", "),
                    places.join(", ")
                );
                tx.execute(&sql, &values[..]).map_err(&w)?;
                tx.last_insert_rowid()
            }
        };
        to.policy.check_game(&to.paths.pga_path, id)?;
        for category in categories.get(&e.id).into_iter().flatten() {
            tx.execute(
                "INSERT OR IGNORE INTO categories (name) VALUES (?1)",
                [category],
            )
            .map_err(&w)?;
            tx.execute(
                "INSERT INTO games_categories (game_id, category_id) \
                 SELECT ?1, id FROM categories WHERE name = ?2 AND NOT EXISTS \
                 (SELECT 1 FROM games_categories g WHERE g.game_id = ?1 AND g.category_id = categories.id)",
                rusqlite::params![id, category],
            )
            .map_err(&w)?;
        }
        marks.push(Mark {
            id,
            config: name.clone(),
            slug: e.text("slug").into(),
        });
    }
    tx.commit().map_err(&w)?;
    crate::categories::after_commit(&to.paths.pga_path);
    Ok(marks)
}

/// The row of a game of a store that was taken out of this library before.
fn left_of(
    tx: &rusqlite::Connection,
    e: &Entry,
    has: &BTreeSet<String>,
) -> rusqlite::Result<Option<i64>> {
    use rusqlite::OptionalExtension;
    if !has.contains("service_id") || e.text("service").is_empty() {
        return Ok(None);
    }
    tx.query_row(
        "SELECT id FROM games WHERE service = ?1 AND service_id = ?2 AND COALESCE(installed, 0) = 0 \
         ORDER BY id LIMIT 1",
        [e.text("service"), e.text("service_id")],
        |r| r.get(0),
    )
    .optional()
}

/// The names of the categories of every game.
fn categories_of(w: &Writer) -> Result<HashMap<i64, Vec<String>>> {
    let con = w.open_ro()?;
    let at = w.wrap();
    let mut st = con
        .prepare(
            "SELECT g.game_id, c.name FROM games_categories g JOIN categories c ON c.id = g.category_id",
        )
        .map_err(&at)?;
    let mut m: HashMap<i64, Vec<String>> = HashMap::new();
    let rows = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(&at)?;
    for r in rows {
        let (id, name) = r.map_err(&at)?;
        m.entry(id).or_default().push(name);
    }
    Ok(m)
}

/// A game that names no Wine version runs with the one of the global options, which are others in the other library: the one it ran with
/// is written into its own settings, so that its Wine folder is not opened with another version.
fn with_wine_of(from: &LutrisPaths, e: &Entry, text: String) -> String {
    if e.text("runner") != "wine" {
        return text;
    }
    let version = |t: &str| {
        let y: Yaml = serde_yaml::from_str(t).ok()?;
        Some(y.get("wine")?.get("version")?.as_str()?.to_string())
    };
    if version(&text).is_some() {
        return text;
    }
    let global = std::fs::read_to_string(from.settings_dir().join("runners/wine.yml"));
    let Some(v) = global.ok().and_then(|t| version(&t)) else {
        return text;
    };
    let quoted = v.replace('\'', "''");
    if text.lines().any(|l| l.trim_end() == "wine:") {
        let line = format!("wine:\n  version: '{quoted}'");
        let l: Vec<&str> = text.lines().collect();
        return l
            .iter()
            .map(|l| match l.trim_end() {
                "wine:" => line.as_str(),
                _ => l,
            })
            .flat_map(|l| [l, "\n"])
            .collect();
    }
    // `wine: {}` or none at all
    let rest: String = (text.lines())
        .filter(|l| l.trim_end() != "wine: {}")
        .flat_map(|l| [l, "\n"])
        .collect();
    format!("{rest}wine:\n  version: '{quoted}'\n")
}

fn pictures(from: &LutrisPaths, to: &LutrisPaths, slug: &str) {
    if slug.is_empty() || slug.contains('/') {
        return;
    }
    let jpg = format!("{slug}.jpg");
    let all = [
        (
            from.data_dir.join("coverart"),
            to.data_dir.join("coverart"),
            jpg.clone(),
        ),
        (
            from.data_dir.join("banners"),
            to.data_dir.join("banners"),
            jpg,
        ),
        (
            from.icons_dir.clone(),
            to.icons_dir.clone(),
            format!("lutris_{slug}.png"),
        ),
    ];
    for (a, b, name) in all {
        let (a, at) = (a.join(&name), b.join(&name));
        if a.is_file() && !at.exists() {
            let _ = std::fs::create_dir_all(&b);
            let _ = std::fs::copy(a, at);
        }
    }
}

/// The global launch options of the system's Lutris: how many files there are to take over.
pub fn global_options(of: &LutrisPaths) -> Vec<PathBuf> {
    let dir = of.settings_dir();
    let yml = |p: &PathBuf| p.extension().is_some_and(|e| e == "yml") && p.is_file();
    let mut l: Vec<PathBuf> = (std::fs::read_dir(dir.join("runners"))
        .into_iter()
        .flatten()
        .flatten())
    .map(|e| e.path())
    .filter(yml)
    .collect();
    l.push(dir.join("system.yml"));
    l.retain(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 0));
    l.sort();
    l
}

/// Copy them to ours, once: nothing that is changed later on either side comes over. Ours as they were are kept in `backups`, and that
/// folder is given. Options of a runner that the other one does not have stay.
pub fn import_global(ours: &Writer, from: &LutrisPaths, backups: &Path) -> Result<PathBuf> {
    ours.policy.check_db(&ours.paths.pga_path)?;
    let (src, dst) = (from.settings_dir(), ours.paths.settings_dir());
    let at = |path: PathBuf| move |source| Error::Io { path, source };
    let now = (std::time::SystemTime::now())
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let keep = (now..)
        .map(|t| backups.join(format!("launch-options-{t}")))
        .find(|d| !d.exists())
        .unwrap_or_default();
    let all = global_options(from);
    std::fs::create_dir_all(keep.join("runners")).map_err(at(keep.clone()))?;
    for f in global_options(&ours.paths) {
        if let Ok(rel) = f.strip_prefix(dst) {
            std::fs::copy(&f, keep.join(rel)).map_err(at(f.clone()))?;
        }
    }
    // the programs they name come first: an option that names a missing one would be worse than none
    let names = crate::own_lutris::words_of(&all);
    if let Err(e) = crate::own_lutris::bring_programs(&from.data_dir, &ours.paths.data_dir, &names)
    {
        tracing::warn!("launch options: a program did not come along: {e}");
    }
    std::fs::create_dir_all(dst.join("runners")).map_err(at(dst.to_path_buf()))?;
    for f in &all {
        let Ok(rel) = f.strip_prefix(src) else {
            continue;
        };
        let (to, new) = (dst.join(rel), dst.join(rel).with_extension("yml.new"));
        std::fs::copy(f, &new)
            .and_then(|_| std::fs::rename(&new, &to))
            .map_err(at(to))?;
    }
    Ok(keep)
}

#[cfg(test)]
#[path = "library_sync_tests.rs"]
mod tests;
