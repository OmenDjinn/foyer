//! The page of the save backups in a console without a window. Ludusavi is never started here: what it would answer is given,
//! and what it was asked for is looked at. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::unlocks::tests::game;
use lco_media::saves::{Change, Check, Program};
use slint::Model;

const D: i64 = 24 * 3600;
const SECRET: &str = "Secret Game";

/// Alpha was played three days ago and backed up a day later; Beta was played an hour ago and never backed up; Gamma has no
/// saves; the hidden one was played a moment ago and is backed up.
fn rig() -> Rig {
    let r = rig_on("_golden-api153");
    let l = &r.live;
    let now = lco_base::clock::now();
    let one = |id: i64, name: &str, last: i64, hidden: bool| Row {
        name: name.into(),
        last: Some(last),
        ..game(id, 5, false, hidden)
    };
    *l.rows.borrow_mut() = vec![
        one(1, "Alpha", now - 3 * D, false),
        one(2, "Beta", now - 3600, false),
        one(3, "Gamma", now - 9 * D, false),
        one(4, SECRET, now - 60, true),
    ];
    let d = |n: &str| r.tmp.path().join(n);
    std::fs::write(d("saves.toml"), "on = true\nplace = \"console\"\n").unwrap();
    let cfg = Cfg {
        program: Program {
            path: d("no-such-program"),
            first: vec![],
        },
        settings: d("saves.toml"),
        data: d("data"),
        roots: l.disk_roots(),
        ludu: None,
    };
    l.saves.cfg.set(cfg);
    let shelf = l.saves_dir(&l.saves_settings()).unwrap();
    for (title, at) in [("Alpha (2020)", now - 2 * D), (SECRET, now - 30)] {
        backup(&shelf, title, at);
    }
    r
}

/// A time as Ludusavi writes it, in UTC.
fn iso(t: i64) -> String {
    let (day, s) = (t.div_euclid(D), t.rem_euclid(D));
    let (mut y, mut left) = (1970, day);
    let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    while left >= 365 + i64::from(leap(y)) {
        left -= 365 + i64::from(leap(y));
        y += 1;
    }
    let mut m = 1;
    for len in [
        31,
        28 + i64::from(leap(y)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if left < len {
            break;
        }
        left -= len;
        m += 1;
    }
    let (h, min, s) = (s / 3600, s % 3600 / 60, s % 60);
    format!("{y}-{m:02}-{:02}T{h:02}:{min:02}:{s:02}Z", left + 1)
}

/// One backup of a game as Ludusavi writes it down.
fn backup(shelf: &Path, title: &str, at: i64) {
    let d = shelf.join(title);
    std::fs::create_dir_all(&d).unwrap();
    let when = iso(at);
    let t = format!(
        "name: \"{title}\"\ndrives:\n  drive-0: \"\"\nbackups:\n  - name: backup-{at}\n    when: \"{when}\"\n    os: linux\n    files:\n      /g/one.sav:\n        hash: aa\n        size: 100\n    registry:\n      hash: ~\n    children: []\n"
    );
    std::fs::write(d.join("mapping.yaml"), t).unwrap();
}

fn check(title: &str, change: Change, files: usize) -> Check {
    Check {
        title: title.into(),
        change,
        files,
        bytes: 4096,
        other: 1,
        saved: lco_base::clock::now() - 3600,
        folder: "/p/saves".into(),
        ..Default::default()
    }
}

/// The page as a test sees it.
struct Page(Rig);
impl Page {
    /// Opened, and its folders read.
    fn new() -> Page {
        let p = Page(rig());
        p.l().step_go("home", "", "saves");
        p.read();
        p
    }
    fn l(&self) -> &Rc<Live> {
        &self.0.live
    }
    /// What the thread would bring.
    fn read(&self) {
        self.read_with(|_| ());
    }
    fn read_with(&self, f: impl FnOnce(&mut Read)) {
        let l = self.l();
        let k = l.backups.known.borrow().memory.folder.clone();
        let mut r = read(Ask {
            cfg: l.saves_cfg().unwrap().clone(),
            dir: l.saves_dir(&l.saves_settings()),
            memory: l
                .backups_memory()
                .filter(|_| k.as_os_str().is_empty() && !l.backups.read.get()),
            folders: vec![],
            games: l.backups_places(),
            titles: l.backups.known.borrow().memory.titles.clone(),
            set: l.saves_settings(),
            trial: true,
        });
        f(&mut r);
        l.backups_were_read(r);
    }
    fn say(&self, x: Said) {
        self.l().saves_said(x);
    }
    fn names(&self) {
        let l = [
            ("1", "Alpha (2020)"),
            ("2", "Beta"),
            ("3", "Gamma"),
            ("4", SECRET),
        ];
        let l = l.map(|(k, t)| (k.to_string(), t.to_string()));
        self.say(Said::Names(Ok(l.into())));
    }
    /// All is known: Alpha is as it was backed up, Beta has saves and no backup, Gamma has none.
    fn all(&self) {
        self.names();
        self.say(Said::Checked("2".into(), Ok(check("Beta", Change::New, 3))));
        let same = check("Alpha (2020)", Change::Same, 1);
        self.say(Said::Checked("1".into(), Ok(same)));
        let none = check("Gamma", Change::Nothing, 0);
        self.say(Said::Checked("3".into(), Ok(none)));
    }
    fn get(&self, p: &str) -> Value {
        self.l().get("Backups", p)
    }
    fn word(&self, p: &str) -> String {
        text(&self.get(p))
    }
    fn number(&self, p: &str) -> f64 {
        num(&self.get(p))
    }
    fn list(&self, p: &str, f: &str) -> Vec<String> {
        match self.get(p) {
            Value::Model(m) => m.iter().map(|v| text(&field(&v, f))).collect(),
            _ => vec![],
        }
    }
    /// The id of the row in front.
    fn front(&self) -> String {
        let i = self.number("cursor");
        self.list("rows", "id")
            .get(i as usize)
            .cloned()
            .unwrap_or_default()
    }
    fn act(&self, what: &str) {
        self.l().backups_act(what);
    }
    fn hints(&self) -> Vec<String> {
        let l = self.l().backups_prompts().unwrap();
        l.into_iter().map(|h| h.1).collect()
    }
    /// What the worker was asked for since the last look.
    fn jobs(&self) -> Vec<Job> {
        self.l().saves.jobs.take()
    }
}

/// Every text a value holds.
fn texts(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(t) => out.push(t.to_string()),
        Value::Model(m) => m.iter().for_each(|v| texts(&v, out)),
        Value::Struct(x) => x.iter().for_each(|(_, v)| texts(v, out)),
        _ => {}
    }
}

#[test]
fn the_page_says_how_the_saves_stand_and_a_hidden_game_is_not_named() {
    let p = Page::new();
    assert_eq!(p.word("state"), "ok");
    // its games are asked about once, all of them: a hidden one is backed up like the others
    let Some(Job::Names(l)) = p.jobs().pop() else {
        panic!("the names were not asked for");
    };
    assert_eq!(l.len(), 4);
    p.all();
    assert_eq!(p.word("ring-text"), "1/2");
    assert_eq!(p.word("verdict-tone"), "warn");
    assert_eq!(p.word("progress-text"), "");
    for t in 0..2 {
        p.l().backups_tab(t);
        assert_eq!(p.number("tab"), f64::from(t));
        assert!(!p.list("rows", "id").is_empty());
        let mut l = vec![];
        let all = [
            "rows",
            "facts",
            "verdict-lines",
            "parts",
            "days",
            "note",
            "line",
            "detail-copies",
            "progress-text",
        ];
        for m in all {
            texts(&p.get(m), &mut l);
        }
        assert!(!l.iter().any(|t| t.contains("Secret")), "{l:#?}");
    }
    // the hidden game's own backup and its size are in no sum either
    assert_eq!(p.word("line"), "1 game \u{b7} 100 B");
    let tile = p.l().backups_tile().unwrap();
    assert!(!tile.is_empty() && !tile.contains("Secret"), "{tile}");
}

/// Whatever Ludusavi calls it, and also when it does not know it (any more): its backup is nobody's business here.
#[test]
fn a_hidden_game_s_backup_is_left_out_by_its_name_too() {
    let p = Page::new();
    let secret = |p: &Page| {
        let mut l = vec![];
        for m in ["rows", "parts", "facts", "line"] {
            texts(&p.get(m), &mut l);
        }
        l.iter().any(|t| t.contains("Secret"))
    };
    let all = |p: &Page| -> String {
        let l = p.list("rows", "id");
        let i = l.iter().position(|i| i == "all").unwrap();
        p.list("rows", "side-text")[i].clone()
    };
    // before it was asked, with a mark in the name the library has
    let name = |p: &Page, to: &str| {
        p.l().rows.borrow_mut()[3].name = to.into();
        p.l().backups_show();
    };
    name(&p, "SECRET Game™");
    assert!(!secret(&p));
    assert_eq!(p.word("line"), "1 game \u{b7} 100 B");
    // Ludusavi does not know it: it can't be backed up with the others, and its old backup is not told of either
    p.names();
    assert_eq!(all(&p), "3 + 1 hidden");
    let l = [
        ("1", "Alpha (2020)"),
        ("2", "Beta"),
        ("3", "Gamma"),
        ("4", ""),
    ];
    let l = l.map(|(k, t)| (k.to_string(), t.to_string()));
    p.say(Said::Names(Ok(l.into())));
    assert_eq!(all(&p), "3 games");
    assert!(!secret(&p));
    assert_eq!(p.word("line"), "1 game \u{b7} 100 B");
    // the same game a second time, and that one is not hidden: then it is told of
    let twin = Row {
        name: "SECRET Game™".into(),
        ..game(5, 5, false, false)
    };
    p.l().rows.borrow_mut().push(twin);
    p.l().backups_show();
    assert!(secret(&p));
    assert_eq!(p.word("line"), "2 games \u{b7} 200 B");
}

/// The user left out the folder of Beta, and that of the hidden game. Beta is not backed up with the others, and the page says so. The
/// hidden one is asked for: nobody looks at its saves before, and it may have some elsewhere.
#[test]
fn a_folder_that_is_left_out_leaves_its_game_out() {
    let p = Page::new();
    p.all();
    let all = |p: &Page| -> Option<String> {
        let i = p.list("rows", "id").iter().position(|i| i == "all")?;
        Some(p.list("rows", "side-text")[i].clone())
    };
    assert_eq!(all(&p).as_deref(), Some("3 + 1 hidden"));
    let looks = |p: &Page| p.l().backups.known.borrow().memory.seen.len();
    assert_eq!(looks(&p), 3);
    p.jobs();
    let out = |r: &mut Read| {
        r.places_out = "/p/Beta /p/hidden".into();
        r.far = [("2", "/p/Beta"), ("4", "/p/hidden")]
            .map(|(k, d)| (k.to_string(), d.into()))
            .into();
    };
    p.read_with(out);
    // the looks were made with other settings: they do not count any more
    assert_eq!(looks(&p), 0);
    assert_eq!(all(&p).as_deref(), Some("2 + 1 hidden"));
    p.act("row:2");
    assert!(p.word("detail-verdict").contains("folder of its saves out"));
    assert_eq!(p.word("detail-text"), "Left out: /p/Beta");
    // Ludusavi would pass its files over: there is nothing to press
    assert!(!p.hints().contains(&"Back up now".to_string()));
    p.act("close");
    p.jobs();
    p.act("all");
    let Some(Job::Several(l)) = p.jobs().pop() else {
        panic!("nothing is backed up");
    };
    let l: Vec<&str> = l.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(l, ["Gamma", "Alpha", SECRET]);
    // the same settings once more: what was seen stays
    p.say(Said::Done(Job::Several(vec![]), Ok(String::new())));
    let same = check("Alpha (2020)", Change::Same, 1);
    p.say(Said::Checked("1".into(), Ok(same)));
    p.read_with(out);
    assert_eq!(looks(&p), 1);
    // the hidden one itself is left out, by its title or by the name an older Foyer knew
    for name in [SECRET, "Its old name"] {
        p.l().rows.borrow_mut()[3].name = "Its old name".into();
        p.read_with(|r| {
            out(r);
            r.out = [name.to_string()].into();
        });
        assert_eq!(all(&p).as_deref(), Some("2 games"), "{name}");
        p.act("all");
        let Some(Job::Several(l)) = p.jobs().pop() else {
            panic!("nothing is backed up");
        };
        assert!(l.iter().all(|g| !g.hidden), "{name}");
        p.say(Said::Done(Job::Several(vec![]), Ok(String::new())));
    }
}

/// All games from Steam are left out, the hidden one among them: one row stands for them and opens, and they are not backed up with the
/// others.
#[test]
fn a_platform_that_is_left_out_is_one_row_that_opens() {
    let p = Page::new();
    p.all();
    for i in [0, 1, 3] {
        let r = &mut p.l().rows.borrow_mut()[i];
        (r.runner, r.service, r.appid) = ("steam".into(), "steam".into(), "10".into());
    }
    let settings = p.l().saves_cfg().unwrap().settings.clone();
    std::fs::write(&settings, "on = true\nleft-out = [\"steam\"]\n").unwrap();
    p.read();
    let side = |p: &Page, id: &str| -> Option<String> {
        let i = p.list("rows", "id").iter().position(|i| i == id)?;
        Some(p.list("rows", "side-text")[i].clone())
    };
    // only Gamma is left to be backed up, and it has no saves
    assert_eq!(side(&p, "all").as_deref(), Some("1 game"));
    p.jobs();
    p.act("all");
    let Some(Job::Several(l)) = p.jobs().pop() else {
        panic!("nothing is backed up");
    };
    let l: Vec<&str> = l.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(l, ["Gamma"]);
    p.say(Said::Done(Job::Several(vec![]), Ok(String::new())));

    p.l().backups_tab(1);
    assert_eq!(side(&p, "from:steam").as_deref(), Some("2 games"));
    assert_eq!(side(&p, "1"), None);
    let secret = |p: &Page| {
        let mut l = vec![];
        for m in ["rows", "detail-lines", "detail-facts", "detail-text"] {
            texts(&p.get(m), &mut l);
        }
        l.iter().any(|t| t.contains("Secret"))
    };
    let to = |p: &Page, id: &str| {
        let i = p.list("rows", "id").iter().position(|i| i == id);
        p.l().backups_select(i.unwrap() as i32);
        assert_eq!(p.front(), id);
    };
    to(&p, "from:steam");
    assert_eq!(p.word("detail-name"), "Steam games");
    assert_eq!(p.word("detail-initial"), "S");
    // (the one with a backup is told of, the hidden one's is not)
    assert_eq!(p.list("detail-facts", "value"), ["1", "100 B"]);
    assert_eq!(p.hints(), ["Show the games", "Back"]);
    assert!(!secret(&p));
    p.act("open");
    assert_eq!(p.front(), "from:steam");
    assert_eq!(p.hints(), ["Hide the games", "Back"]);
    assert!(side(&p, "1").is_some() && side(&p, "2").is_some() && side(&p, "4").is_none());
    assert!(!secret(&p));
    // one of them can still be opened, and backed up when it is asked for
    to(&p, "2");
    assert!(
        p.word("detail-verdict")
            .starts_with("Steam games are left out")
    );
    assert_eq!(p.hints(), ["Open", "Back up now", "Back"]);
    to(&p, "from:steam");
    p.act("open");
    assert_eq!(side(&p, "1"), None);
    assert_eq!(p.front(), "from:steam");
    // one of them is there a second time, from elsewhere and hidden: it is backed up then, and stands among the others again
    let again = Row {
        name: "Beta".into(),
        ..game(5, 5, false, true)
    };
    p.l().rows.borrow_mut().push(again);
    let l = [
        ("1", "Alpha (2020)"),
        ("2", "Beta"),
        ("3", ""),
        ("4", SECRET),
    ];
    let l = l.into_iter().chain([("5", "Beta")]);
    let l = l.map(|(k, t)| (k.to_string(), t.to_string())).collect();
    p.say(Said::Names(Ok(l)));
    p.read();
    assert_eq!(side(&p, "from:steam").as_deref(), Some("1 game"));
    assert!(side(&p, "2").is_some() && side(&p, "1").is_none());
    assert!(!secret(&p));
}

/// The page takes the games from the library and what is left out from Ludusavi's settings: before the first look it knows that a
/// game's whole Windows folder is left out.
#[test]
fn a_left_out_windows_folder_is_read_from_the_settings() {
    let r = rig();
    let d = std::fs::canonicalize(r.tmp.path()).unwrap();
    let own = d.join("ludu");
    let roots = Roots {
        home: d.join("home"),
        configs: d.join("games"),
    };
    for p in [&own, &roots.configs, &d.join("pfx/Beta/drive_c")] {
        std::fs::create_dir_all(p).unwrap();
    }
    let t = format!(
        "backup:\n  filter:\n    ignoredPaths: ['{}/pfx/Beta']\n",
        d.display()
    );
    std::fs::write(own.join("config.yaml"), t).unwrap();
    let t = format!("game:\n  prefix: {}/pfx/Beta\n", d.display());
    std::fs::write(roots.configs.join("beta-1.yml"), t).unwrap();
    {
        let mut l = r.live.rows.borrow_mut();
        (l[1].runner, l[1].config) = ("wine".into(), "beta-1".into());
    }
    let p = Page(r);
    p.l().step_go("home", "", "saves");
    let cfg = Cfg {
        ludu: Some(own),
        roots,
        ..p.l().saves_cfg().unwrap().clone()
    };
    let l = p.l();
    let read = read(Ask {
        dir: l.saves_dir(&l.saves_settings()),
        memory: None,
        folders: vec![],
        games: l.backups_places(),
        titles: BTreeMap::new(),
        set: l.saves_settings(),
        trial: true,
        cfg,
    });
    let far: Vec<_> = read.far.iter().collect();
    assert_eq!(far, [(&"2".to_string(), &d.join("pfx/Beta"))]);
    l.backups_were_read(read);
    p.names();
    p.act("row:2");
    assert!(p.word("detail-verdict").contains("folder of its saves out"));
}

/// Copies of a game that was in the library once are told of when its backups are gone, and those of a hidden game never.
#[test]
fn copies_from_before_a_restore_are_told_without_the_hidden_game_s() {
    let p = Page::new();
    let safe = safety(&p.l().saves_cfg().unwrap().data);
    let at = lco_base::clock::now() - D;
    for t in ["Old Game", SECRET] {
        backup(&safe, t, at);
    }
    p.read();
    p.all();
    p.l().backups_tab(1);
    let gone = |p: &Page| -> Vec<String> {
        let l = p.list("rows", "id").into_iter();
        l.filter(|i| i.starts_with("gone:")).collect()
    };
    assert_eq!(gone(&p), ["gone:Old Game"]);
    // also where Ludusavi does not know the hidden one
    let l = [
        ("1", "Alpha (2020)"),
        ("2", "Beta"),
        ("3", "Gamma"),
        ("4", ""),
    ];
    let l = l.map(|(k, t)| (k.to_string(), t.to_string()));
    p.say(Said::Names(Ok(l.into())));
    assert_eq!(gone(&p), ["gone:Old Game"]);
    p.act("row:gone:Old Game");
    assert_eq!(p.word("detail-name"), "Old Game");
    assert_eq!(p.list("copies", "kind"), ["head", "safety"]);
    // one of them is deleted among the copies, not among the backups, and nothing has to be looked at for that
    p.jobs();
    p.act("delete");
    p.l().answered(0);
    let Some(Job::Delete {
        title, ids, safe, ..
    }) = p.jobs().pop()
    else {
        panic!("nothing is deleted")
    };
    assert_eq!((title.as_str(), safe), ("Old Game", true));
    assert_eq!(ids, [(format!("backup-{at}"), at)]);
}

#[test]
fn the_windows_folder_of_a_game_says_whether_it_is_left_out() {
    let t = tempfile::tempdir().unwrap();
    let d = std::fs::canonicalize(t.path()).unwrap();
    let roots = Roots {
        home: d.join("home"),
        configs: d.join("games"),
    };
    let game = |key: &str, prefix: &str| {
        let p = d.join(prefix);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::create_dir_all(&roots.configs).unwrap();
        let f = roots.configs.join(format!("{key}.yml"));
        std::fs::write(f, format!("game:\n  prefix: {}\n", p.display())).unwrap();
        Where {
            key: key.into(),
            runner: "wine".into(),
            config: key.into(),
            ..Default::default()
        }
    };
    let l = [
        game("one", "pfx/One"),
        game("two", "pfx/Two"),
        game("more", "pfx/One more"),
    ];
    let one = d.join("pfx/One");
    let out = [one.display().to_string(), "**/nothing".into()];
    let f = far(&out, &l, &roots);
    assert_eq!(f.into_iter().collect::<Vec<_>>(), [("one".into(), one)]);
    assert!(far(&[], &l, &roots).is_empty());
    // the folder that holds them all
    let all = [d.join("pfx").display().to_string()];
    assert_eq!(far(&all, &l, &roots).len(), 3);
}

#[test]
fn the_looks_come_one_after_the_other_and_only_while_the_page_is_in_front() {
    let p = Page::new();
    p.jobs();
    p.names();
    let asked = |p: &Page| -> Vec<String> {
        let l = p.jobs();
        assert!(l.iter().all(|j| matches!(j, Job::Check(_))), "{l:?}");
        l.iter().map(|j| j.key().to_string()).collect()
    };
    assert_eq!(asked(&p), ["2"]);
    assert_eq!(
        p.word("progress-text"),
        "Looking at your saves \u{b7} 1 of 3"
    );
    // a look that failed is not tried again and again
    p.say(Said::Checked("2".into(), Err("no answer".into())));
    assert_eq!(asked(&p), ["3"]);
    assert_eq!(
        p.word("progress-text"),
        "Looking at your saves \u{b7} 2 of 3"
    );
    // away from the page nothing more is asked
    p.l().step_go("home", "", "profile");
    let none = check("Gamma", Change::Nothing, 0);
    p.say(Said::Checked("3".into(), Ok(none)));
    assert_eq!(asked(&p), [""; 0]);
    // back again it goes on where it was, and what failed is tried once more only when the page is opened anew
    p.l().back();
    assert_eq!(asked(&p), ["1"]);
    let same = check("Alpha (2020)", Change::Same, 1);
    p.say(Said::Checked("1".into(), Ok(same)));
    assert_eq!(asked(&p), [""; 0]);
    assert_eq!(p.word("progress-text"), "");
    // what was seen is known when the console starts the next time
    let m = Memory::read(&p.l().backups_memory().unwrap());
    assert_eq!(m.seen.keys().collect::<Vec<_>>(), ["1", "3"]);
}

/// Ludusavi says of each game that it is as in its backup, and none of Beta's can be read here: that answer does not count, but
/// it is not asked for again and again either.
#[test]
fn an_answer_that_does_not_fit_the_backups_is_not_asked_for_again() {
    let p = Page::new();
    p.names();
    let mut asked = vec![];
    for _ in 0..9 {
        for j in p.jobs() {
            if let Job::Check(g) = j {
                let c = check(&g.name, Change::Same, 1);
                asked.push(g.name);
                p.say(Said::Checked(g.key, Ok(c)));
            }
        }
    }
    asked.sort();
    assert_eq!(asked, ["Alpha", "Beta", "Gamma"]);
    assert_eq!(p.word("progress-text"), "");
    // after a backup of it the look is owed again
    let l = p.l();
    let beta = l.saves_game("2").unwrap();
    p.say(Said::Done(Job::BackUp(beta), Ok("done".into())));
    assert!(matches!(&p.jobs()[..], [Job::Check(g)] if g.name == "Beta"));
}

#[test]
fn the_cursor_steps_over_headings_and_stays_with_its_row() {
    let p = Page::new();
    p.all();
    p.l().backups_tab(1);
    let kinds = p.list("rows", "kind");
    assert_eq!(kinds[0], "head");
    // it never stands on a heading: not at first, not at the end of a long step, not in between
    let last = kinds.len() as i32 - 1;
    for to in [-5, 0, 1, 2, 3, last, last + 9, 2, 0] {
        p.l().backups_select(to);
        assert_ne!(kinds[p.number("cursor") as usize], "head", "after {to}");
    }
    let all = kinds.iter().filter(|k| *k != "head").count();
    assert_eq!(p.word("position-text"), format!("1 of {all}"));
    // the list is another one when a backup is made: the cursor is on the same game
    p.l().backups_act("row:2");
    p.act("close");
    let i = p.list("rows", "id").iter().position(|k| k == "2").unwrap();
    p.l().backups_select(i as i32);
    assert_eq!(p.front(), "2");
    let now = lco_base::clock::now();
    let shelf = p.l().saves_dir(&p.l().saves_settings()).unwrap();
    backup(&shelf, "Beta", now);
    p.say(Said::Checked(
        "2".into(),
        Ok(check("Beta", Change::Same, 3)),
    ));
    p.read();
    assert_eq!(p.front(), "2");
    assert_ne!(p.list("rows", "id").iter().position(|k| k == "2"), Some(i));
    assert_eq!(p.word("verdict-tone"), "good");
}

#[test]
fn a_game_gets_its_page_and_what_its_buttons_do_is_asked_for() {
    let p = Page::new();
    p.all();
    p.jobs();
    p.act("row:1");
    assert_eq!(p.get("game-open"), b(true));
    assert_eq!(p.word("detail-name"), "Alpha");
    assert_eq!(p.list("copies", "kind"), ["head", "backup"]);
    let id = p.list("copies", "id").remove(1);
    assert_eq!(
        p.hints(),
        [
            "Restore",
            "Keep for good",
            "Back up now",
            "Note",
            "Delete",
            "Back"
        ]
    );
    p.act("lock");
    let Some(Job::Mark {
        title,
        id: of,
        lock,
        comment,
    }) = p.jobs().pop()
    else {
        panic!("nothing was marked");
    };
    assert_eq!((title.as_str(), of.as_str()), ("Alpha (2020)", id.as_str()));
    assert_eq!((lock, comment), (Some(true), None));
    // a note is typed
    p.act("note");
    p.l().backups_noted("  before the boss ");
    let Some(Job::Mark { lock, comment, .. }) = p.jobs().pop() else {
        panic!("no note was written");
    };
    assert_eq!((lock, comment.as_deref()), (None, Some("before the boss")));
    p.l().close_layer();
    // two presses back it up once
    p.act("back-up");
    p.act("back-up");
    let l = p.jobs();
    assert!(
        matches!(&l[..], [Job::BackUp(g)] if g.name == "Alpha"),
        "{l:?}"
    );
    // all of that is done; a restore is asked about, and only a yes does it
    p.l().saves.left.set(0);
    p.act("open");
    assert!(p.jobs().is_empty());
    let q = p.l().layers.borrow().last().cloned().unwrap();
    assert_eq!(q.0, "dialog");
    p.l().close_layer();
    p.l().backups_restore();
    let l = p.jobs();
    assert!(
        matches!(&l[..], [Job::Restore(g, i)] if g.key == "1" && *i == id),
        "{l:?}"
    );
    // a second yes has nothing to do
    p.l().backups_restore();
    assert!(p.jobs().is_empty());
    p.act("close");
    assert_eq!(p.get("game-open"), b(false));
}

/// The question stands on "Cancel". Only what it named goes, a running game is no hindrance, and work under way is.
#[test]
fn a_backup_is_deleted_only_after_a_yes() {
    let p = Page::new();
    p.all();
    let shelf = p.l().saves_dir(&p.l().saves_settings()).unwrap();
    let list = shelf.join("Alpha (2020)/mapping.yaml");
    let one = std::fs::read_to_string(&list).unwrap();
    // (its time as it was written: the clock may have moved on since)
    let at = one.split("backup-").nth(1).and_then(|t| t.lines().next());
    let at: i64 = at.unwrap().parse().unwrap();
    p.act("row:1");
    p.jobs();
    let buttons = || {
        let v = p.l().get("Dialog", "spec");
        let mut l = vec![];
        texts(&field(&v, "buttons"), &mut l);
        (
            l,
            num(&field(&v, "default-index")),
            num(&field(&v, "cancel-index")),
        )
    };
    let asked = || {
        p.l()
            .layers
            .borrow()
            .last()
            .is_some_and(|l| l.0 == "dialog")
    };
    p.act("delete");
    assert!(asked() && p.jobs().is_empty());
    assert_eq!(
        buttons(),
        (vec!["Delete".to_string(), "Cancel".into()], 1.0, 1.0)
    );
    // "Cancel" and B do nothing, and a yes afterwards has nothing to do
    p.l().answered(1);
    assert!(!asked() && p.jobs().is_empty());
    p.l().backups_dropped(0);
    assert!(p.jobs().is_empty());
    // while something is worked on there is not even a question
    p.act("back-up");
    let made = p.jobs().pop().expect("a backup");
    p.act("delete");
    assert!(!asked());
    p.say(Said::Done(made, Ok("done".into())));
    // one more whole one, and a small one on top of the first
    let (whole, small, later) = (
        (format!("backup-{at}"), at),
        (format!("backup-{}-diff", at + 9), at + 9),
        (format!("backup-{}", at + 60), at + 60),
    );
    let entry = |w: &(String, i64)| {
        format!(
            "name: {}\n    when: \"{}\"\n    files: {{}}\n",
            w.0,
            iso(w.1)
        )
    };
    let on = format!(
        "children:\n      - {}",
        entry(&small).replace("\n    ", "\n        ")
    );
    let l = one.replace("children: []\n", &on) + "  - " + &entry(&later);
    std::fs::write(&list, l).unwrap();
    p.read();
    assert_eq!(
        p.list("copies", "id")[1..],
        [&later, &small, &whole].map(|w| w.0.clone())
    );
    // the first of them, with what was made on top of it
    p.l().backups_select(3);
    p.act("delete");
    let body = text(&field(&p.l().get("Dialog", "spec"), "body"));
    assert!(
        body.contains("A smaller one was made on top of it"),
        "{body}"
    );
    p.l().answered(0);
    let Some(Job::Delete { ids, safe, .. }) = p.jobs().pop() else {
        panic!("nothing is deleted")
    };
    assert_eq!(
        (&ids[..], safe),
        (&[whole.clone(), small.clone()][..], false)
    );
    p.say(Said::Done(Job::Several(vec![]), Ok(String::new())));
    p.l().backups_select(1);
    p.act("delete");
    assert_eq!(
        buttons(),
        (
            vec![
                "Delete this one".to_string(),
                "Delete all 3".into(),
                "Cancel".into()
            ],
            2.0,
            2.0
        )
    );
    p.l().answered(2);
    assert!(p.jobs().is_empty());
    p.act("delete");
    p.l().answered(1);
    let Some(Job::Delete {
        game,
        title,
        mut ids,
        safe,
    }) = p.jobs().pop()
    else {
        panic!("nothing is deleted")
    };
    ids.sort();
    assert_eq!((game.key.as_str(), title.as_str()), ("1", "Alpha (2020)"));
    assert_eq!(
        (&ids[..], safe),
        (&[whole.clone(), small, later][..], false)
    );
    // it is done: the page has none left, and the game is looked at again
    // (the thread that was asked deletes it, too: whoever comes first)
    let _ = std::fs::remove_dir_all(shelf.join("Alpha (2020)"));
    assert!(!shelf.join("Alpha (2020)").exists());
    let job = |ids: Vec<Which>| Job::Delete {
        game: game.clone(),
        title: title.clone(),
        ids,
        safe: false,
    };
    p.say(Said::Began(job(vec![whole])));
    assert_eq!(p.word("progress-text"), "Deleting a backup of Alpha");
    p.say(Said::Began(job(ids.clone())));
    assert_eq!(p.word("progress-text"), "Deleting 3 backups of Alpha");
    p.say(Said::Done(job(ids), Ok("done".into())));
    p.read();
    assert_eq!(p.get("game-open"), b(true));
    assert!(p.list("copies", "kind").is_empty());
    let again = |j: &Job| matches!(j, Job::Check(g) if g.key == "1");
    assert!(p.jobs().iter().any(again));
    p.act("delete");
    assert!(!asked() && p.jobs().is_empty());
}

/// Two games of the library are one for Ludusavi. The newest backup is deleted on the page of one of them: what was seen of the other
/// one's saves was beside that backup too.
#[test]
fn both_entries_of_a_game_are_looked_at_again_after_a_deletion() {
    let p = Page::new();
    let twin = Row {
        name: "Alpha again".into(),
        ..game(5, 5, false, false)
    };
    p.l().rows.borrow_mut().push(twin);
    p.names();
    let l = &p.l().backups.known;
    let titles = |t: &str| l.borrow_mut().memory.titles.insert("5".into(), t.into());
    titles("Alpha (2020)");
    let had = || l.borrow().memory.seen.keys().cloned().collect::<Vec<_>>();
    let look = || {
        for (key, title) in [("1", "Alpha (2020)"), ("5", "Alpha (2020)"), ("2", "Beta")] {
            let c = check(title, Change::Same, 1);
            p.say(Said::Checked(key.into(), Ok(c)));
        }
        assert_eq!(had(), ["1", "2", "5"]);
    };
    let g = p.l().saves_game("1").unwrap();
    let gone = |safe: bool| Job::Delete {
        game: g.clone(),
        title: "Alpha (2020)".into(),
        ids: vec![],
        safe,
    };
    look();
    // (the copies made before a restore say nothing of the saves)
    p.say(Said::Done(gone(true), Ok("done".into())));
    assert_eq!(had(), ["1", "2", "5"]);
    p.say(Said::Done(gone(false), Ok("done".into())));
    assert_eq!(had(), ["2"]);
    look();
    p.say(Said::Done(
        Job::Restore(g.clone(), "x".into()),
        Ok("done".into()),
    ));
    assert_eq!(had(), ["2"]);
}

/// The backups of a game that is not in the library any more can go too, and with the last of them its page closes.
#[test]
fn the_page_of_a_game_that_is_gone_closes_with_its_last_backup() {
    let p = Page::new();
    let shelf = p.l().saves_dir(&p.l().saves_settings()).unwrap();
    backup(&shelf, "Old Game", lco_base::clock::now() - 9 * D);
    p.read();
    p.all();
    p.jobs();
    p.act("row:gone:Old Game");
    assert_eq!(p.word("detail-name"), "Old Game");
    p.act("delete");
    p.l().answered(0);
    let Some(Job::Delete { game, title, .. }) = p.jobs().pop() else {
        panic!("nothing is deleted")
    };
    assert_eq!(
        (game.key.as_str(), title.as_str()),
        ("gone:Old Game", "Old Game")
    );
    // (the thread that was asked deletes it, too)
    let _ = std::fs::remove_dir_all(shelf.join("Old Game"));
    assert!(!shelf.join("Old Game").exists());
    p.read();
    assert_eq!(p.get("game-open"), b(false));
    // a game that left the library a moment ago is one of them, too
    let gone = |p: &Page| -> Vec<String> {
        p.l().backups_tab(1);
        let l = p.list("rows", "id").into_iter();
        l.filter(|i| i.starts_with("gone:")).collect()
    };
    assert!(gone(&p).is_empty());
    p.l().rows.borrow_mut().retain(|r| r.key != "1");
    assert_eq!(gone(&p), ["gone:Alpha (2020)"]);
}

/// Saves are put back at once or not at all: a restore that waits could meet a game that was started meanwhile, and a backup made
/// before it could push the chosen one out. And the game waits for it.
#[test]
fn a_restore_waits_for_nothing_and_the_game_waits_for_it() {
    let p = Page::new();
    p.all();
    p.act("row:1");
    p.jobs();
    // something is being backed up: there is not even a question
    p.act("back-up");
    let made = p.jobs().pop().expect("a backup");
    p.act("open");
    assert!(p.l().layers.borrow().is_empty());
    assert!(
        p.l()
            .saves_hold("1")
            .is_some_and(|t| t.contains("Try again"))
    );
    p.say(Said::Done(made, Ok("done".into())));
    assert_eq!(p.l().saves_hold("1"), None);
    // the question stands, and something else began before the yes
    p.act("open");
    assert_eq!(
        p.l().layers.borrow().last().expect("a question").0,
        "dialog"
    );
    p.l().close_layer();
    p.l().saves_ask(Job::All(vec![]));
    p.jobs();
    p.l().backups_restore();
    assert!(p.jobs().is_empty());
    p.say(Said::Done(Job::All(vec![]), Ok("done".into())));
    // it is put back: the game does not start until that is done, another one may
    p.act("open");
    p.l().close_layer();
    p.l().backups_restore();
    let back = p.jobs().pop().expect("a restore");
    assert!(p.l().saves_back("1") && !p.l().saves_back("2"));
    for (id, name) in [("1", "Alpha"), ("2", "Beta")] {
        let g = p.l().made("game", &[("key", s(id)), ("name", s(name))]);
        p.l().values.borrow_mut().insert(id.into(), g);
    }
    p.l().launch("1");
    assert!(p.l().launching.borrow().is_none());
    p.say(Said::Done(back, Ok("done".into())));
    assert!(!p.l().saves_back("1"));
    p.l().launch("1");
    assert!(p.l().launching.borrow().is_some());
}

#[test]
fn all_games_are_backed_up_with_the_hidden_one_and_it_is_not_named_meanwhile() {
    let p = Page::new();
    p.all();
    p.jobs();
    assert_eq!(p.list("rows", "id")[1], "all");
    p.act("row:all");
    p.act("row:all");
    let l = p.jobs();
    let [Job::Several(l)] = &l[..] else {
        panic!("{l:?}");
    };
    let names: Vec<&str> = l.iter().map(|g| g.name.as_str()).collect();
    // (those that need it first; Gamma had no saves at the last look, but may have some by now)
    assert_eq!(names, ["Beta", "Alpha", "Gamma", SECRET]);
    assert_eq!(p.word("progress-text"), "Backing up Beta \u{b7} 1 of 4");
    p.say(Said::Step(3, 4, SECRET.into()));
    assert_eq!(
        p.word("progress-text"),
        "Backing up a hidden game \u{b7} 4 of 4"
    );
    assert!(p.list("rows", "id").contains(&"stop".to_string()));
    p.say(Said::Done(Job::Several(vec![]), Ok("done".into())));
    assert_eq!(p.word("progress-text"), "");
    // it is the only one there is: it is not named before its turn comes either
    p.l().rows.borrow_mut().retain(|r| r.hidden);
    p.act("all");
    assert_eq!(
        p.word("progress-text"),
        "Backing up a hidden game \u{b7} 1 of 1"
    );
}

#[test]
fn switched_off_or_without_a_folder_it_says_so_and_asks_nothing() {
    let r = rig();
    let set = |t: &str| std::fs::write(r.tmp.path().join("saves.toml"), t).unwrap();
    set("on = false\n");
    let p = Page(r);
    p.l().step_go("home", "", "saves");
    p.read();
    assert_eq!(p.word("state"), "off");
    assert_eq!(
        p.list("rows", "id").iter().find(|i| *i == "on").unwrap(),
        "on"
    );
    p.act("row:1");
    p.act("back-up");
    p.act("open");
    assert!(p.jobs().is_empty());
    p.act("close");
    p.act("row:on");
    assert_eq!(p.word("state"), "ok");
    assert!(matches!(&p.jobs()[..], [Job::Names(_)]));
    std::fs::write(
        p.0.tmp.path().join("saves.toml"),
        "on = true\nplace = \"own\"\n",
    )
    .unwrap();
    p.l().backups_refresh();
    assert_eq!(p.word("state"), "nowhere");
}

#[test]
fn the_page_gives_back_what_it_held() {
    let p = Page::new();
    p.all();
    p.act("row:1");
    p.l().step_go("home", "", "profile");
    p.l().stack.borrow_mut().retain(|x| !is_page(x));
    p.l().backups_gate();
    p.l().backups_left();
    assert!(p.list("rows", "id").is_empty());
    assert_eq!(p.get("available"), b(true));
    assert_eq!(p.get("has-shot"), b(false));
    // a press that comes late does nothing
    p.jobs();
    p.act("back-up");
    p.act("row:all");
    assert!(p.jobs().is_empty());
}

/// Their settings open from this page: one page with all seven, what each is set to, and B back to the row it was opened from, then to this
/// page.
#[test]
fn the_settings_open_from_the_page_and_lead_back_to_it() {
    let p = Page::new();
    let l = p.l();
    p.act("settings");
    assert_eq!(
        (l.top().route.as_str(), l.form_now().0),
        ("settings", "saves")
    );
    let form = || l.get("Forms", "current");
    let list = |m: &str| crate::live::forms::items_of(&field(&form(), m));
    assert_eq!(text(&field(&form(), "title")), "Save backups");
    assert_eq!(text(&field(&form(), "level")), "rows");
    assert_eq!(list("pages").len(), 1);
    let rows = list("rows");
    let ids: Vec<String> = rows.iter().map(|r| text(&field(r, "id"))).collect();
    assert_eq!(ids.len(), 7, "{ids:?}");
    assert_eq!(text(&field(&rows[0], "text")), "When a game closes");
    let out = ids.iter().position(|i| i == "saves-games").unwrap();
    l.form_press(out as i32);
    assert_eq!(l.form_now().0, "saves-games");
    l.back();
    assert_eq!(l.form_now().0, "saves");
    assert_eq!(num(&l.get("Forms", "cursor-row")) as usize, out);
    l.back();
    assert_eq!(
        (l.top().route.as_str(), l.top().page.as_str()),
        ("home", "saves")
    );
}
