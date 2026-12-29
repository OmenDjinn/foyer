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
    assert!(l.saves.cfg.set(cfg).is_ok());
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
        let l = self.l();
        let k = l.backups.known.borrow().memory.folder.clone();
        let r = read(Ask {
            cfg: l.saves_cfg().unwrap().clone(),
            dir: l.saves_dir(&l.saves_settings()),
            memory: l
                .backups_memory()
                .filter(|_| k.as_os_str().is_empty() && !l.backups.read.get()),
            folders: vec![],
            trial: true,
        });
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
    p.say(Said::Done(Job::BackUp(beta, false), Ok("done".into())));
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
        ["Restore", "Keep for good", "Back up now", "Note", "Back"]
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
        matches!(&l[..], [Job::BackUp(g, false)] if g.name == "Alpha"),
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
    p.l().saves_ask(Job::All);
    p.jobs();
    p.l().backups_restore();
    assert!(p.jobs().is_empty());
    p.say(Said::Done(Job::All, Ok("done".into())));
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
    p.say(Said::Step(3, 4, SECRET.into()));
    assert_eq!(
        p.word("progress-text"),
        "Backing up a hidden game \u{b7} 4 of 4"
    );
    assert!(p.list("rows", "id").contains(&"stop".to_string()));
    p.say(Said::Done(Job::Several(vec![]), Ok("done".into())));
    assert_eq!(p.word("progress-text"), "");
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
