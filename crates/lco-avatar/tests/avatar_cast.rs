//! Which figure is the user's, what a theme may do about it (4.5 P), the Undo, the form, the
//! folder's files.
mod common;
use common::stage::*;
use lco_avatar::builtin;
use lco_avatar::cast::*;
use lco_avatar::choices::{FACE, LOOK_FILE, Look, PAST, SLOT, STAND, Saved, Use};
use lco_avatar::host::*;
use lco_avatar::loaded::FileKey;
use lco_avatar::presets;
use lco_avatar::refused::Refused;
use lco_avatar::still::Spec;
use serde_json::json;

fn file(n: u64) -> OwnFile {
    OwnFile {
        id: format!("{n:016x}"),
        label: format!("File {n}"),
        stamp: n * 7,
    }
}
fn says(n: &str) -> Result<FileSays, Refused> {
    Ok(FileSays {
        name: n.into(),
        credit: format!("{n} by somebody"),
    })
}
fn known() -> Cast {
    let mut c = Cast::new();
    c.folder(vec![], None);
    c.jobs.clear();
    c
}
fn id(n: u64) -> String {
    format!("file:{:016x}", n)
}
fn outline(s: &Option<Spec>) -> bool {
    s.as_ref().is_some_and(|s| s.outline)
}
/// what was written last
fn saved(c: &mut Cast) -> Vec<String> {
    std::mem::take(&mut c.jobs)
        .into_iter()
        .filter_map(|j| if let Job::Save(t) = j { Some(t) } else { None })
        .collect()
}

#[test]
fn avatar_press_is_needed_and_used_up() {
    let mut c = known();
    assert_eq!(
        c.choose("preset:2", 10.0),
        Chose::Nothing,
        "a theme alone chooses nothing"
    );
    assert!(!c.more(10.0) && !c.may(10.0));
    assert_eq!(c.source(), "none");
    c.press(20.0);
    assert_eq!(c.choose("preset:2", 20.1), Chose::Done);
    assert_eq!(c.source(), "builtin");
    assert_eq!(
        c.choose("preset:3", 20.2),
        Chose::Nothing,
        "one press, one thing"
    );
    assert_eq!(
        c.choose("preset:3", 20.1 + ONCE + 0.1),
        Chose::Nothing,
        "also when the second is over"
    );
    // a press is worth five seconds
    c.press(30.0);
    assert_eq!(c.choose("preset:3", 30.0 + PRESS + 0.1), Chose::Nothing);
    c.press(40.0);
    assert_eq!(c.choose("preset:3", 40.0 + PRESS - 0.1), Chose::Done);
}

#[test]
fn avatar_press_at_most_once_a_second() {
    let mut c = known();
    let mut done = 0;
    for i in 0..100 {
        let now = 50.0 + i as f64 * 0.1;
        c.press(now);
        done += c.more(now) as usize;
    }
    assert!((9..=10).contains(&done), "{done} in ten seconds");
    // and it is one limit for all of it
    c.press(100.0);
    assert!(c.may(100.0));
    c.press(100.2);
    assert_eq!(c.choose("preset:2", 100.3), Chose::Nothing);
}

#[test]
fn avatar_press_a_theme_that_tries_everything() {
    let mut w = World::new();
    let before = w.host.cast.look();
    w.show(MAIN, vec![el("x", "me", 500.0)]);
    for i in 0..600 {
        for id in [
            "preset:1",
            "preset:2",
            "file:0123456789abcdef",
            "newest",
            "me",
            "",
            "try:hair=bob",
            &"y".repeat(10_000),
        ] {
            assert_eq!(w.host.cast.choose(id, w.now), Chose::Nothing);
        }
        assert!(!w.host.cast.more(w.now) && !w.host.cast.may(w.now));
        for v in [f32::NAN, f32::INFINITY, 1e30, -1e30] {
            w.host.ask(
                &mut w.card,
                MAIN,
                &format!("p{}", i % 200),
                "preset:1",
                "body",
                v,
                w.now,
            );
            w.host.react(MAIN, "x", "wave", w.now);
            w.host.turn(MAIN, "x", v, w.now);
            w.host.look(MAIN, "x", v, v, w.now);
        }
        w.host.recast(&mut w.card);
        w.settle();
        w.run(0.02);
    }
    assert_eq!((w.host.cast.source(), w.saved.len()), ("none", 0));
    assert_eq!(w.host.cast.look(), before);
    let r = w.host.report();
    assert!(
        r.places <= PLACES && r.stills <= STILLS + PLACES && r.still_bytes <= STILL_BYTES,
        "{r:?}"
    );
}

#[test]
fn avatar_choose_asks_before_it_replaces() {
    // a ready-made figure is replaced without asking, one the user made himself and his own file
    // are not
    let mut c = known();
    assert_eq!(c.take("preset:2"), Chose::Done);
    assert_eq!(c.take("preset:3"), Chose::Done);
    c.form_open();
    assert!(c.form_set("height", "tall") && c.form_save());
    c.form_close();
    let mine = c.spec("me");
    assert_eq!(c.take("preset:4"), Chose::Ask);
    assert_eq!(
        c.spec("me"),
        mine,
        "nothing has changed while the question is open"
    );
    assert!(!c.answer(false));
    assert_eq!(c.spec("me"), mine);
    assert!(!c.answer(true), "the question is closed");
    assert_eq!(c.take("preset:4"), Chose::Ask);
    assert!(c.answer(true));
    assert_eq!(
        c.spec("me"),
        Some(Spec::look(
            presets::find(builtin::rows(), "4").expect("a preset").look
        ))
    );
    // a file
    let mut c = known();
    c.folder(vec![file(1)], None);
    c.checked(&file(1).id, says("A"));
    assert_eq!(c.source(), "file");
    assert_eq!(c.take("preset:2"), Chose::Ask);
}

#[test]
fn avatar_choose_undo_once() {
    let mut c = known();
    c.form_open();
    c.form_set("height", "tall");
    c.form_save();
    c.form_close();
    let mine = c.spec("me");
    assert_eq!(c.take("preset:4"), Chose::Ask);
    assert!(c.answer(true) && c.can_undo());
    assert_ne!(c.spec("me"), mine);
    c.jobs.clear();
    assert!(c.undo());
    assert_eq!(c.spec("me"), mine);
    let text = saved(&mut c).pop().expect("the Undo is kept too");
    let kept = Saved::parse(&text, builtin::rows());
    assert_eq!(mine, Some(Spec::look(kept.now.look)));
    assert!(!c.can_undo() && !c.undo(), "once");
    // it outlives the program: the figure before is in look.toml
    assert_eq!(c.take("preset:4"), Chose::Ask);
    c.answer(true);
    let text = saved(&mut c).pop().expect("it was written");
    let mut d = Cast::new();
    d.folder(vec![], Some(Saved::parse(&text, builtin::rows())));
    assert!(d.can_undo() && d.undo());
    assert_eq!(d.spec("me"), mine);
    assert_eq!(
        d.take("preset:1"),
        Chose::Ask,
        "and it is still the user's own"
    );
}

#[test]
fn avatar_past_looks_are_kept_and_taken_again() {
    let mut c = known();
    let ids = |c: &Cast| c.own().into_iter().map(|e| e.id).collect::<Vec<_>>();
    assert_eq!(ids(&c), ["me"], "nothing made yet");
    // two looks made and saved: the one in use is "me", the other one is in the list
    c.form_open();
    assert!(c.form_set("height", "tall") && c.form_save_at(1_764_720_000));
    c.form_close();
    let tall = c.spec("me");
    c.form_open();
    assert!(c.form_set("height", "small") && c.form_save_at(1_764_806_400));
    c.form_close();
    let short = c.spec("me");
    assert_ne!(tall, short);
    assert_eq!(ids(&c), ["me", "past:1"]);
    assert_eq!(c.own()[1].label, "3 Dec 2025");
    assert_eq!(c.spec("past:1"), tall);
    assert_eq!(c.spec("past:0"), short);
    assert_eq!(c.spec("past:9"), None);
    // a ready-made one in use: both are in the list, and one is taken again without a question
    assert_eq!(c.take("preset:2"), Chose::Ask);
    assert!(c.answer(true));
    assert_eq!(ids(&c), ["me", "past:0", "past:1"]);
    assert_eq!(c.take("past:1"), Chose::Done);
    assert_eq!(c.spec("me"), tall);
    assert_eq!(ids(&c), ["me", "past:0"]);
    // saving the same look again moves it to the front, once
    c.form_open();
    c.form_save_at(1_764_900_000);
    c.form_close();
    assert_eq!(c.spec("past:0"), tall);
    assert_eq!(c.spec("past:1"), short);
    // the list is in look.toml
    let text = saved(&mut c).pop().expect("it was written");
    let mut d = Cast::new();
    d.folder(vec![], Some(Saved::parse(&text, builtin::rows())));
    assert_eq!(ids(&d), ["me", "past:1"]);
    assert_eq!(d.spec("past:1"), short);
    assert_eq!(d.own()[1].label, "4 Dec 2025");
    // at most twelve
    let mut s = Saved::default();
    for n in 0..20u64 {
        let mut l = builtin::rows().usual();
        l.0.insert("x".into(), n.to_string());
        s.remember(&l, n);
    }
    assert_eq!(s.past.len(), PAST);
    assert_eq!(s.past[0].when, 19);
    // a look made before there was a list is the first in it
    let mut old = Saved::default();
    old.now.used = Use::Look;
    old.now.made = true;
    old.now.look = builtin::rows().usual();
    // (a file of then has no list at all; one emptied by the user has an empty one)
    let mut then: toml::Table = old.text().parse().expect("toml");
    then.remove("past");
    let back = Saved::parse(&then.to_string(), builtin::rows());
    assert_eq!(back.past.len(), 1);
    assert_eq!(back.past[0].when, 0);
    let mut emptied = back.clone();
    assert!(emptied.forget(0) && !emptied.forget(0));
    assert!(
        Saved::parse(&emptied.text(), builtin::rows())
            .past
            .is_empty()
    );
}

#[test]
fn avatar_past_looks_are_removed() {
    let mut c = known();
    for (n, h) in ["tall", "small"].iter().enumerate() {
        c.form_open();
        assert!(c.form_set("height", h) && c.form_save_at(1_764_720_000 + n as u64 * 86_400));
        c.form_close();
    }
    let short = c.spec("me");
    // the list of past creations has the one in use too
    assert_eq!(
        c.past().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        ["past:0", "past:1"]
    );
    c.jobs.clear();
    assert!(c.forget("past:1"));
    assert!(!c.forget("past:5") && !c.forget("preset:2") && !c.forget("me"));
    assert_eq!(c.past().len(), 1);
    assert_eq!(c.own().len(), 1);
    let text = saved(&mut c).pop().expect("it was written");
    assert!(Saved::parse(&text, builtin::rows()).past.len() == 1);
    // removing the one in use leaves the figure as it is
    assert!(c.forget("past:0"));
    assert!(c.past().is_empty());
    assert_eq!(c.spec("me"), short);
}

#[test]
fn avatar_choose_before_the_folder_was_read() {
    // what is kept on the disk is not known yet: nothing may be written over it
    let mut c = Cast::new();
    c.press(1.0);
    assert_eq!(c.choose("preset:2", 1.0), Chose::Nothing);
    c.form_open();
    c.form_random(1);
    assert!(!c.form_save());
    c.form_close();
    assert!(c.jobs.is_empty());
    assert!(outline(&c.spec("me")));
}

#[test]
fn avatar_choose_a_file_is_read_first() {
    let mut c = known();
    c.take("preset:2");
    c.folder(vec![file(1), file(2)], None);
    c.jobs.clear();
    let before = c.spec("me");
    assert_eq!(c.take(&id(2)), Chose::Later);
    assert_eq!(c.jobs, vec![Job::Check(file(2).id)]);
    assert_eq!(
        c.spec("me"),
        before,
        "the figure in use stays until the file is known to be good"
    );
    c.checked(&file(2).id, Err(Refused::Loop));
    assert_eq!(c.spec("me"), before);
    assert_eq!(
        c.messages(),
        vec![Message {
            label: "File 2".into(),
            text: Refused::Loop.sentence()
        }]
    );
    assert_eq!(c.take(&id(2)), Chose::Nothing, "a broken file is not taken");
    assert_eq!(c.messages().len(), 1, "and one sentence says why");
    assert_eq!(c.refused(&file(2).id), Some(Refused::Loop.sentence()));
    assert_eq!(c.take(&id(1)), Chose::Later);
    c.checked(&file(1).id, says("One"));
    assert_eq!(c.spec("me"), Some(Spec::file(&file(1).id, file(1).stamp)));
    assert_eq!((c.source(), c.says().name.as_str()), ("file", "One"));
    assert!(c.can_undo() && c.undo());
    assert_eq!(c.spec("me"), before);
    // choosing a file asks nothing, also when the figure was made by the user
    assert_eq!(c.take(&id(1)), Chose::Done);
    assert_eq!(c.take("file:ffffffffffffffff"), Chose::Nothing);
}

#[test]
fn avatar_files_newest_wins_until_somebody_chooses() {
    let mut c = known();
    assert!(outline(&c.spec("me")) && c.source() == "none");
    c.folder(vec![file(2), file(1)], None);
    assert_eq!(c.source(), "file");
    assert_eq!(std::mem::take(&mut c.jobs), vec![Job::Check(file(2).id)]);
    c.checked(&file(2).id, says("Two"));
    assert_eq!(c.spec("me"), Some(Spec::file(&file(2).id, file(2).stamp)));
    assert_eq!(c.says().credit, "Two by somebody");
    // a newer one comes
    c.folder(vec![file(3), file(2), file(1)], None);
    assert_eq!(c.spec("me"), Some(Spec::file(&file(3).id, file(3).stamp)));
    // it is broken: one sentence, and the one before is there again
    c.checked(&file(3).id, Err(Refused::Triangles));
    assert_eq!(c.messages().len(), 1);
    assert_eq!(c.spec("me"), Some(Spec::file(&file(2).id, file(2).stamp)));
    assert!(
        outline(&c.spec(&id(3))),
        "a broken file that is shown itself is the outline"
    );
    // once something is chosen a new file changes nothing
    c.take(&id(1));
    c.checked(&file(1).id, says("One"));
    c.folder(vec![file(4), file(3), file(2), file(1)], None);
    assert_eq!(c.spec("me"), Some(Spec::file(&file(1).id, file(1).stamp)));
    assert_eq!(c.take("newest"), Chose::Done);
    assert_eq!(c.spec("me"), Some(Spec::file(&file(4).id, file(4).stamp)));
}

#[test]
fn avatar_files_one_after_the_other_until_one_is_good() {
    let mut c = known();
    c.folder(vec![file(3), file(2), file(1)], None);
    for n in [3, 2] {
        assert_eq!(std::mem::take(&mut c.jobs), vec![Job::Check(file(n).id)]);
        c.checked(&file(n).id, Err(Refused::Broken));
        assert_eq!(c.messages().len(), 1, "one sentence for each");
        // the same answer once more (the figure was asked for twice) is no news
        c.checked(&file(n).id, Err(Refused::Broken));
        assert!(c.messages().is_empty());
    }
    assert_eq!(std::mem::take(&mut c.jobs), vec![Job::Check(file(1).id)]);
    c.checked(&file(1).id, says("One"));
    assert!(c.jobs.is_empty());
    assert_eq!(c.spec("me"), Some(Spec::file(&file(1).id, file(1).stamp)));
    // a file that the user has chosen stays his: what is wrong with it is said once, however often
    // it fails
    c.take(&id(1));
    let spec = c.spec("me").expect("a figure");
    for n in [1, 0, 0] {
        c.failed(&spec, Refused::Stopped);
        assert_eq!((c.messages().len(), c.source()), (n, "file"));
    }
    // of those that are nobody's figure nothing is said
    c.folder(vec![file(3), file(2), file(1), file(0)], None);
    c.checked(&file(0).id, Err(Refused::Broken));
    assert!(c.messages().is_empty());
}

#[test]
fn avatar_files_that_go_or_are_replaced() {
    let mut c = known();
    c.folder(vec![file(1)], None);
    c.checked(&file(1).id, says("One"));
    c.take(&id(1));
    let two = OwnFile {
        stamp: 99,
        ..file(1)
    };
    c.folder(vec![two.clone()], None);
    assert_eq!(
        c.spec("me"),
        Some(Spec::file(&two.id, 99)),
        "a replaced file is another figure"
    );
    assert!(
        c.jobs.contains(&Job::Check(two.id.clone())),
        "and is looked at again"
    );
    // an answer about the file that was there before says nothing about the new one
    c.failed(
        &Spec {
            file: FileKey::User(two.id.clone(), file(1).stamp),
            look: None,
            outline: false,
            turn: 0,
            phase: 0,
        },
        Refused::Broken,
    );
    assert_eq!(c.spec("me"), Some(Spec::file(&two.id, 99)));
    c.folder(vec![], None);
    assert!(
        outline(&c.spec("me")) && c.source() == "none",
        "the file has gone"
    );
    c.checked(&two.id, says("late"));
    assert_eq!(c.source(), "none");
}

#[test]
fn avatar_files_a_figure_that_cannot_be_drawn() {
    // the file was read, but drawing it failed (it took too long, say): the outline, and one
    // sentence
    let mut w = World::new();
    w.host.cast.folder(vec![file(1)], None);
    w.host.cast.checked(&file(1).id, says("One"));
    w.host.recast(&mut w.card);
    w.gate(Gate::Card, false);
    w.refuse = Some(Refused::Stopped);
    w.show(MAIN, vec![el("x", "me", 300.0)]);
    w.run(0.04);
    assert_eq!(
        w.host.cast.refused(&file(1).id),
        Some(Refused::Stopped.sentence())
    );
    assert!(outline(&w.host.cast.spec("me")));
    assert_eq!(w.host.cast.messages().len(), 1);
    w.refuse = None;
    w.run(1.0);
    assert!(matches!(w.image(MAIN, "x"), Shown::Still(_)));
    assert!(w.stills_made.last().is_some_and(|s| s.0.outline));
    // an answer that was under way says that it can be read: it still cannot be drawn
    w.host.cast.checked(&file(1).id, says("One"));
    w.host.recast(&mut w.card);
    assert!(outline(&w.host.cast.spec("me")));
    assert_eq!(
        w.host.cast.refused(&file(1).id),
        Some(Refused::Stopped.sentence())
    );
    // until somebody puts another file in its place
    let mut f = file(1);
    f.stamp += 1;
    w.host.cast.folder(vec![f], None);
    w.host.cast.checked(&file(1).id, says("One"));
    assert!(!outline(&w.host.cast.spec("me")));
}

#[test]
fn avatar_files_at_most_twelve() {
    let mut c = known();
    c.folder((0..40).map(file).collect(), None);
    // the newest is his figure while he has chosen none, and stands there once
    assert_eq!(c.own().len(), FILES);
    assert_eq!(
        (c.own()[0].id.as_str(), &c.own()[0].label),
        ("me", &file(0).label)
    );
    assert!(c.own().iter().all(|e| e.id != id(0)));
    // with another one it is one of them
    assert_eq!(c.take(&id(3)), Chose::Later);
    c.checked(&file(3).id, says("Three"));
    assert_eq!(c.own().len(), FILES);
    assert_eq!(c.own()[0].label, file(3).label);
    assert!(c.own().iter().any(|e| e.id == id(0)) && c.own().iter().all(|e| e.id != id(3)));
    // and beside a figure of the form all of them are
    assert_eq!(c.take("preset:2"), Chose::Ask);
    assert!(c.answer(true));
    assert_eq!(c.own().len(), 1 + FILES);
    assert_eq!(
        (c.own()[0].id.as_str(), c.own()[0].label.as_str()),
        ("me", "")
    );
    assert!(
        c.own()[1..]
            .iter()
            .all(|e| e.id.starts_with("file:") && c.spec(&e.id).is_some())
    );
    assert_eq!(c.take(&id(30)), Chose::Nothing);
}

#[test]
fn avatar_form_draws_the_draft() {
    let mut c = known();
    c.take("preset:2");
    let kept = c.spec("me");
    c.form_open();
    assert_eq!(c.spec("me"), kept);
    assert!(!c.form_changed());
    for r in c.form() {
        // a colour of the figure's own stands nowhere in the row
        let k = r.chosen.map_or(0, |k| k + 1);
        let next = &r.choices[k % r.choices.len()].id;
        assert!(c.form_set(&r.id, next), "{}", r.id);
    }
    assert!(c.form_changed());
    assert_ne!(c.spec("me"), kept);
    assert!(!c.form_set("hair", "nothing") && !c.form_set("nothing", "x"));
    assert!(
        c.form_set("hair-color", "#12ab9f"),
        "a colour row takes a colour of one's own"
    );
    assert_eq!(
        c.form()
            .iter()
            .find(|r| r.id == "hair-color")
            .expect("the row")
            .chosen,
        None
    );
    assert!(!c.form_set("hair-color", "#12ab9"));
    assert!(!c.form_set("top", "#12ab9f"));
    // Back without saving
    c.form_close();
    assert_eq!(c.spec("me"), kept);
    // Reset and Random
    c.form_open();
    c.form_random(7);
    let a = c.look();
    c.form_random(7);
    assert_eq!(c.look(), a);
    c.form_random(8);
    assert_ne!(c.look(), a);
    c.form_reset();
    assert_eq!(c.look(), builtin::rows().usual());
    c.form_random(7);
    assert!(c.form_save());
    c.form_close();
    assert_eq!(c.spec("me"), Some(Spec::look(a)));
    // try: begins with the user's figure
    let Some(Spec { look: Some(l), .. }) = c.spec("try:height=small") else {
        panic!("a look")
    };
    assert_eq!(l.0["height"], "small");
    assert_eq!(l.0["skin"], c.look().0["skin"]);
}

/// Hair and glasses are tried on without the hat, which would hide most of them; nothing else is taken off, and the look
/// keeps the hat.
#[test]
fn avatar_look_hair_and_glasses_are_tried_without_the_hat() {
    let mut c = known();
    c.form_open();
    assert!(c.form_set("hat", "beanie") && c.form_set("glasses", "glasses"));
    let tried = |f: &str| c.spec(f).and_then(|s| s.look).expect("a look").0;
    for f in ["try:hair=bob", "try:hair-color=black"] {
        let l = tried(f);
        assert_eq!(
            (l["hat"].as_str(), l["glasses"].as_str()),
            ("none", "glasses"),
            "{f}"
        );
    }
    assert_eq!(tried("try:hair=bob")["hair"], "bob");
    for on in ["none", "headphones", "both"] {
        let l = tried(&format!("try:glasses={on}"));
        assert_eq!((l["hat"].as_str(), l["glasses"].as_str()), ("none", on));
    }
    assert_eq!(tried("try:eyes=calm")["hat"], "beanie");
    assert_eq!(c.look().0["hat"], "beanie");
}

/// A figure from a file has no look of its own: the form starts from the usual one. Only to look at the form is no
/// change; after one it is as with every other figure, and to save it puts the look in the file's place.
#[test]
fn avatar_form_only_looked_at_keeps_the_file() {
    let mut c = known();
    c.folder(vec![file(1)], None);
    c.checked(&file(1).id, says("One"));
    c.take(&id(1));
    let mine = c.spec("me");
    assert_eq!(c.source(), "file");
    c.jobs.clear();
    // opened and left; opened twice, as a page that comes back does it
    c.form_open();
    assert!(!c.form_changed());
    c.form_open();
    assert!(!c.form_changed());
    c.form_close();
    assert!(!c.form_changed());
    assert_eq!((c.spec("me"), c.source()), (mine.clone(), "file"));
    assert!(saved(&mut c).is_empty(), "nothing is written");
    // a change, and back to what it was
    c.form_open();
    assert!(c.form_set("hat", "cap") && c.form_changed());
    assert!(c.form_set("hat", "none") && !c.form_changed());
    // a change that is not kept
    assert!(c.form_set("hat", "cap"));
    c.form_close();
    assert_eq!((c.spec("me"), c.source()), (mine.clone(), "file"));
    // one that is
    c.form_open();
    assert!(!c.form_changed());
    assert!(c.form_set("hat", "cap") && c.form_changed() && c.form_save());
    assert!(!c.form_changed(), "it is kept");
    c.form_close();
    assert_eq!(c.source(), "builtin");
    assert_eq!(c.look().0["hat"], "cap");
    let t = saved(&mut c).pop().expect("written");
    let s = Saved::parse(&t, builtin::rows());
    assert_eq!(s.now.used, Use::Look);
    assert_eq!(s.before.map(|b| b.used), Some(Use::File(file(1).id)));
    // the same without any figure: nothing to ask about before something was changed
    let mut c = known();
    c.form_open();
    assert!(!c.form_changed());
    c.form_random(7);
    assert!(c.form_changed());
}

#[test]
fn avatar_look_file_comes_back() {
    let mut c = known();
    c.folder(vec![file(1)], None);
    c.checked(&file(1).id, says("One"));
    c.take(&id(1));
    c.form_open();
    c.form_random(3);
    c.form_set("top-color", "#123456");
    c.form_save();
    c.form_close();
    let text = saved(&mut c).pop().expect("written");
    let s = Saved::parse(&text, builtin::rows());
    assert_eq!((s.now.used.clone(), s.now.made), (Use::Look, true));
    assert_eq!(
        s.before.as_ref().map(|b| b.used.clone()),
        Some(Use::File(file(1).id))
    );
    assert_eq!(s.now.look.0["top-color"], "#123456");
    assert_eq!(
        Saved::parse(&s.text(), builtin::rows()),
        s,
        "the same again"
    );
    for u in [Use::None, Use::Newest, Use::Look, Use::File("00ff".into())] {
        let mut s = Saved::default();
        s.now.look = builtin::rows().usual();
        s.now.used = u;
        assert_eq!(Saved::parse(&s.text(), builtin::rows()), s);
    }
}

#[test]
fn avatar_look_file_from_anywhere() {
    let rows = builtin::rows();
    let fine = |s: &Saved| {
        assert!(s.now.look.0.len() <= rows.rows.len() + 2 + rows.slots.len());
        let mut c = Cast::new();
        c.folder(vec![], Some(Saved::parse(&s.text(), rows)));
        c.spec("me").expect("there is always a figure");
        c.form();
    };
    for t in [
        "",
        "not toml at all [[[",
        "use = 3",
        "use = \"file:../../../etc/passwd\"",
        "use = \"file:\"",
        "use = \"look\"\nlook = 5",
        "use = \"look\"\n[look]\nhair = 7\nskin = \"nothing\"\nunknown = \"x\"\n\"hair-color\" = \"#zzzzzz\"",
        "use = \"look\"\nmade = \"yes\"\n[before]\nuse = []\n[before.look]\nhair = {}",
    ] {
        let s = Saved::parse(t, rows);
        assert!(!matches!(&s.now.used, Use::File(f) if f.contains('/')));
        fine(&s);
    }
    // the name of a file is a short number
    let of = |id: String| Saved::parse(&format!("use = \"file:{id}\""), rows).now.used;
    assert_eq!(of("0a".repeat(16)), Use::File("0a".repeat(16)));
    assert_eq!(of("0a".repeat(17)), Use::None);
    assert_eq!(of("a".repeat(30_000)), Use::None);
    // what does not exist (any more) is the row's usual choice
    let s = Saved::parse("use = \"look\"\n[look]\nhair = \"nothing\"\n", rows);
    assert_eq!(s.now.look.0["hair"], rows.usual().0["hair"]);
    // a huge one, and one with a hundred thousand lines, are not read
    let big = format!("use = \"look\"\n# {}", "x".repeat(LOOK_FILE));
    assert_eq!(Saved::parse(&big, rows), Saved::default());
    let deep = format!("x = {}{}", "[".repeat(20_000), "]".repeat(20_000));
    fine(&Saved::parse(&deep, rows));
}

/// What a player has to earn first (the program's own list, `lco-core/src/avatar_unlocks.rs`): a ready-made figure that
/// wore it would give it away.
const EARNED: [(&str, &str); 5] = [
    ("top", "fan"),
    ("scarf-color", "gold"),
    ("hat", "crown"),
    ("hat", "party"),
    ("prop-color", "gold"),
];

#[test]
fn avatar_presets_wear_nothing_that_is_earned() {
    let rows = builtin::rows();
    for (row, choice) in EARNED {
        let r = rows.row(row).expect("a row of the form");
        assert!(r.at(choice).is_some(), "{row} has no {choice} any more");
        for p in builtin::presets() {
            let has = p.look.0.get(row).map(String::as_str);
            assert_ne!(has, Some(choice), "{} {}: {row}", p.id, p.label);
        }
    }
}

#[test]
fn avatar_presets_and_more() {
    let rows = builtin::rows();
    // the ten first made, four that wear the newer rows (hats, scarf, bag), and sixteen for the clothes after that
    assert_eq!(builtin::presets().len(), 30);
    let mut c = known();
    let first = c.presets();
    assert_eq!(first.len(), presets::SET);
    c.press(1.0);
    assert!(c.more(1.0));
    let second = c.presets();
    assert_eq!(second.len(), presets::SET);
    assert!(first.iter().all(|a| second.iter().all(|b| a.id != b.id)));
    // all of them can be shown and chosen, whichever set is on the screen
    for e in first.iter().chain(&second) {
        let Some(Spec {
            look: Some(l),
            outline: false,
            ..
        }) = c.spec(&e.id)
        else {
            panic!("{}", e.id)
        };
        assert_eq!(rows.clean(&l), l, "{}", e.id);
        assert!(!e.label.is_empty());
    }
    for n in [0, 1, 2, 3, 4, 999_999] {
        for p in presets::set(rows, n) {
            assert_eq!(presets::find(rows, &p.id), Some(p));
        }
    }
    for id in [
        "", "0", "31", "r0-1", "r1-10", "r1-", "r-1", "r1-1-1", "r1-+1", "x1-1",
    ] {
        assert_eq!(presets::find(rows, id), None, "{id}");
    }
    assert_eq!(presets::find(rows, &format!("r{}-1", "9".repeat(40))), None);
    // two sets of the same number are the same, and no two figures of a set are
    for n in [0, 1, 2, 3, 4, 999_999] {
        let (a, b) = (presets::set(rows, n), presets::set(rows, n));
        assert_eq!(a, b);
        assert!(
            a.iter()
                .enumerate()
                .all(|(i, x)| a[..i].iter().all(|y| y.look != x.look))
        );
        assert!(
            a.iter().any(|p| p.look.0["body"] == "a") && a.iter().any(|p| p.look.0["body"] == "b")
        );
    }
    let looks = |n| presets::set(rows, n).into_iter().map(|p| p.look);
    assert!(
        looks(3).all(|a| looks(4).all(|b| a != b)),
        "other figures in every set"
    );
    // a ready-made figure stands as it was made; whoever is one looks straight ahead
    let turned: Vec<i16> = builtin::presets().iter().map(|p| p.turn).collect();
    assert!(turned.iter().any(|t| *t != 0) && turned.iter().all(|t| t.abs() <= 45));
    for p in builtin::presets().iter().chain(&presets::set(rows, 3)) {
        let spec = c.spec(&format!("preset:{}", p.id)).expect("a figure");
        assert_eq!((spec.turn, spec.look.as_ref()), (p.turn, Some(&p.look)));
        assert_eq!(spec, p.clone().spec());
    }
    c.press(5.0);
    c.choose("preset:2", 5.0);
    assert_eq!(c.spec("me").map(|s| s.turn), Some(0));
    let made: Vec<i16> = (3..11)
        .flat_map(|n| presets::set(rows, n))
        .map(|p| p.turn)
        .collect();
    assert!(made.iter().all(|t| t.abs() <= 12));
    let some = |f: fn(&&i16) -> bool| made.iter().filter(f).count();
    assert!(
        some(|t| **t > 2) > 20 && some(|t| **t < -2) > 20,
        "{made:?}"
    );
    // it goes on for ever without growing
    for i in 0..1000 {
        let now = 10.0 + i as f64 * 2.0;
        c.press(now);
        assert!(c.more(now));
    }
    assert_eq!(c.presets().len(), presets::SET);
}

/// Who presses X from the start sees every hand-made figure, ten at a time, before the first one out of a seed.
#[test]
fn avatar_presets_come_ten_by_ten() {
    let rows = builtin::rows();
    let mut c = known();
    let mut seen = c.presets();
    for i in 1..6 {
        let now = i as f64 * 2.0;
        c.press(now);
        assert!(c.more(now));
        let ten = c.presets();
        assert_eq!(ten.len(), presets::SET, "press {i}");
        seen.extend(ten);
    }
    assert_eq!(seen.len(), 60);
    let ids: Vec<&str> = seen
        .iter()
        .map(|e| e.id.strip_prefix("preset:").expect("a ready-made one"))
        .collect();
    let hand: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
    assert_eq!(ids[..30], hand);
    assert!(ids[30..].iter().all(|i| i.starts_with('r')), "{ids:?}");
    let once = |of: Vec<&str>| of.iter().enumerate().all(|(i, x)| !of[..i].contains(x));
    assert!(once(ids.clone()), "{ids:?}");
    // the numbers of the made ones go on after the hand-made ones, and none comes twice
    let labels: Vec<&str> = seen[30..].iter().map(|e| e.label.as_str()).collect();
    let numbers: Vec<String> = (31..=60).map(|n| format!("Figure {n}")).collect();
    assert_eq!(labels, numbers);
    // a made one whose place a hand-made one has now is still there for whoever kept its id
    for id in ["r1-0", "r2-3"] {
        let p = presets::find(rows, id).expect("a figure");
        assert_eq!(p.id, id);
        assert!(!ids.contains(&id) && !labels.contains(&p.label.as_str()));
        assert!(c.spec(&format!("preset:{id}")).is_some());
    }
}

/// Where the hand-made ones end in the middle of a set, made ones fill it up.
#[test]
fn avatar_presets_short_set_is_filled_up() {
    let rows = builtin::rows();
    let hand = &builtin::presets()[..14];
    let sets: Vec<_> = (0..6).map(|n| presets::set_of(hand, rows, n)).collect();
    assert!(sets.iter().all(|s| s.len() == presets::SET));
    let all: Vec<_> = sets.concat();
    assert_eq!(all[..14], *hand);
    for (i, p) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|q| q.id != p.id && q.label != p.label));
        assert_eq!(presets::find(rows, &p.id).as_ref(), Some(p));
    }
    assert_eq!(
        (all[14].id.as_str(), all[14].label.as_str()),
        ("r1-4", "Figure 15")
    );
    // and a list that ends with a set has none to fill
    let ten = &builtin::presets()[..10];
    assert_eq!(presets::set_of(ten, rows, 0), ten);
    assert_eq!(presets::set_of(ten, rows, 1)[0].id, "r1-0");
}

#[test]
fn avatar_rows_all_present() {
    let rows = builtin::rows();
    let ids: Vec<&str> = rows.rows.iter().map(|r| r.id.as_str()).collect();
    // a figure whose head has bones for it can have rows for its shape besides
    let more = ["nose", "ears", "face-shape"];
    let rest: Vec<&str> = ids.iter().copied().filter(|i| !more.contains(i)).collect();
    assert_eq!(
        rest,
        [
            "body",
            "height",
            "width",
            "head",
            "skin",
            "hair",
            "hair-color",
            "hat",
            "hat-color",
            "hat-trim",
            "eyes",
            "brows",
            "mouth",
            "marks",
            "outfit",
            "outfit-color",
            "outfit-trim",
            "top",
            "top-color",
            "top-trim",
            "top-pattern",
            "print",
            "bottom",
            "bottom-color",
            "bottom-trim",
            "bottom-pattern",
            "shoes",
            "shoe-color",
            "scarf",
            "scarf-color",
            "scarf-trim",
            "bag",
            "bag-color",
            "bag-trim",
            "prop",
            "prop-color",
            "glasses"
        ]
    );
    let usual = rows.usual();
    for r in &rows.rows {
        assert!(r.choices.len() >= 2, "{}", r.id);
        let mut seen: Vec<&str> = r.choices.iter().map(|c| c.id.as_str()).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(
            seen.len(),
            r.choices.len(),
            "{}: two choices of one name",
            r.id
        );
        assert!(
            r.choices
                .iter()
                .all(|c| !c.label.is_empty() && c.id.len() <= 32)
        );
        assert_eq!(usual.0[&r.id], r.choices[r.usual].id);
    }
    assert_eq!(rows.clean(&usual), usual);
    // a look that says nothing has the usual choices and no face of its own
    let mut plain = usual.clone();
    plain.0.remove(FACE);
    assert_eq!(rows.clean(&Look::default()), plain);
    // what a look can hold beside its rows is called like none of them
    assert!(!ids.contains(&FACE) && !ids.contains(&STAND));
    assert!(ids.iter().all(|i| !i.starts_with(SLOT)));
}

#[test]
fn avatar_look_beside_the_rows() {
    let rows = builtin::rows();
    let last = rows.stands.last().expect("a clip to stand in");
    assert!(rows.faces.len() >= 3 && rows.stands.len() >= 2 && last != "idle");
    assert_eq!(usual_face(), "smile");
    let with = |k: &str, v: &str| {
        let mut l = rows.usual();
        l.0.insert(k.into(), v.into());
        rows.clean(&l)
    };
    for (k, v) in [
        (FACE, "grin"),
        (STAND, last),
        ("slot:shoe", "#12ab9f"),
        ("slot:top2", "#ffffff"),
    ] {
        let l = with(k, v);
        assert_eq!(l.0.get(k).map(|s| s.as_str()), Some(v));
        // and it outlives the program
        let mut s = Saved::default();
        s.now.used = Use::Look;
        s.now.look = l.clone();
        assert_eq!(Saved::parse(&s.text(), rows).now.look, l);
    }
    for (k, v) in [
        (FACE, "nothing"),
        (FACE, ""),
        (STAND, "wave"),
        ("slot:shoe", "red"),
        ("slot:shoe", "#12ab9"),
        ("slot:nothing", "#12ab9f"),
        ("slot:", "#12ab9f"),
        ("hat", "red"),
    ] {
        let l = with(k, v);
        assert!(
            !l.0.contains_key(k) || l.0.get(k) == rows.usual().0.get(k),
            "{k} = {v}: {:?}",
            l.0.get(k)
        );
        assert!(with(k, v).0.len() <= rows.rows.len() + 1, "{k} = {v}");
    }
}

fn usual_face() -> String {
    builtin::rows().usual().0[FACE].clone()
}

#[test]
fn avatar_look_a_colour_that_is_chosen_wins() {
    // the ready-made figure has colours of its own; what is chosen in the form takes their place,
    // and nothing else does
    let rows = builtin::rows();
    let p = presets::find(rows, "2").expect("a preset").look;
    for s in ["top", "top2", "shoe", "eyes", "hair"] {
        let own = &p.0[&format!("{SLOT}{s}")];
        assert_eq!(&rows.worn(&p).colors[s], own, "{s}");
    }
    let l = rows.with(&p, "top-color", "red").expect("a choice");
    let r = rows.row("top-color").expect("a row");
    let red = &r.choices[r.at("red").expect("red")].set.colors;
    let worn = rows.worn(&l);
    assert_eq!(
        (&worn.colors["top"], &worn.colors["top2"]),
        (&red["top"], &red["top2"])
    );
    for s in ["shoe", "eyes", "hair", "bottom"] {
        assert_eq!(worn.colors[s], rows.worn(&p).colors[s], "{s}");
    }
    let own = |k: &str| p.0.get(k).cloned();
    assert!(own(FACE).is_some() && own(STAND).is_some());
    assert_eq!((worn.face, worn.stand), (own(FACE), own(STAND)));
    // a colour of one's own too
    let l = rows.with(&p, "top-color", "#010203").expect("a colour");
    assert_eq!(rows.worn(&l).colors["top"], "#010203");
    // another shirt does not change the colour
    let l = rows.with(&p, "top", "tee").expect("a choice");
    assert_eq!(rows.worn(&l).colors["top"], rows.worn(&p).colors["top"]);
}

#[test]
fn avatar_look_random_has_all_of_it() {
    let rows = builtin::rows();
    let mut seen = std::collections::BTreeSet::new();
    // (so many because of the prints: 21 of them, drawn by four in ten of the few tops that take one)
    for seed in 0..2400 {
        let l = rows.random(seed);
        assert_eq!(rows.clean(&l), l);
        assert_eq!(l, rows.random(seed));
        seen.extend(l.0.into_iter().map(|(k, v)| format!("{k}={v}")));
    }
    let has = |k: &str, v: &str| assert!(seen.contains(&format!("{k}={v}")), "never {k}={v}");
    rows.faces.iter().for_each(|f| has(FACE, f));
    rows.stands.iter().for_each(|s| has(STAND, s));
    for (s, c) in rows.kits.iter().flatten().flatten() {
        has(&format!("{SLOT}{s}"), c);
    }
    for r in &rows.rows {
        r.choices.iter().for_each(|c| has(&r.id, &c.id));
    }
}

/// Most figures of a crowd wear no glasses, have no beard and are as tall as usual.
#[test]
fn avatar_look_random_is_calm() {
    let rows = builtin::rows();
    let looks: Vec<Look> = (0..2000).map(|seed| rows.random(seed)).collect();
    let share = |row: &str, choice: &str| {
        let n = looks.iter().filter(|l| l.0[row] == choice).count();
        n as f64 / looks.len() as f64
    };
    let n = |row: &str| rows.row(row).expect("a row").choices.len() as f64;
    let half = |n: f64| 0.5 + 0.5 / n;
    // what a body can have of the marks
    let marks = |body: &str| {
        let of = rows.row("marks").expect("a row").choices.iter();
        of.filter(|c| c.with.as_deref().is_none_or(|w| w == body))
            .count() as f64
    };
    for (row, choice, want) in [
        ("glasses", "none", half(n("glasses"))),
        ("height", "usual", half(n("height"))),
        ("width", "usual", half(n("width"))),
        ("head", "usual", half(n("head"))),
        ("marks", "none", (half(marks("a")) + half(marks("b"))) / 2.0),
        ("body", "a", 1.0 / n("body")),
        ("skin", "3", 1.0 / n("skin")),
        // a colour is no "nothing": the shoes' own is one of them all
        ("shoe-color", "usual", 1.0 / n("shoe-color")),
    ] {
        let is = share(row, choice);
        assert!((is - want).abs() < 0.04, "{row}={choice}: {is} of {want}");
    }
}

/// Random and the sets give a beard to one body and the skirts to the other, the form gives all to
/// both.
#[test]
fn avatar_look_random_goes_with_the_body() {
    let rows = builtin::rows();
    let mut seen = std::collections::BTreeMap::new();
    let mut check = |l: &Look| {
        let worn = rows.worn(l);
        for r in &rows.rows {
            let c = &r.choices[rows.chosen(l, &r.id).expect("a choice")];
            if let Some(b) = &c.with {
                assert_eq!(worn.body, *b, "{}={}", r.id, c.id);
                *seen.entry((r.id.clone(), c.id.clone())).or_insert(0) += 1;
            }
        }
    };
    // (one figure in twelve wears a costume, and one of the six is for one body: that takes many of them)
    for seed in 0..2000 {
        check(&rows.random(seed));
        for b in ["a", "b"] {
            let l = rows.random_as(seed, Some(b));
            assert_eq!(rows.worn(&l).body, b);
            check(&l);
        }
        let l = rows.random_as(seed, Some("c"));
        assert_eq!(l, rows.random(seed), "no such body is no wish");
    }
    // (the sets before the third are made by hand: they may have colours that no row has)
    for n in 3..32 {
        presets::set(rows, n).iter().for_each(|p| check(&p.look));
    }
    let only = |r: &str, c: &str| {
        let r = rows.row(r).expect("a row");
        r.choices[r.at(c).expect("a choice")].with.clone()
    };
    assert_eq!(only("marks", "beard").as_deref(), Some("a"));
    assert_eq!(only("bottom", "skirt").as_deref(), Some("b"));
    assert_eq!(only("bottom", "longskirt").as_deref(), Some("b"));
    assert_eq!(only("bottom", "overalls"), None);
    assert_eq!(only("marks", "freckles"), None);
    for (r, c) in rows
        .rows
        .iter()
        .flat_map(|r| r.choices.iter().map(move |c| (r, c)))
        .filter(|(_, c)| c.with.is_some())
    {
        let n = seen.get(&(r.id.clone(), c.id.clone()));
        assert!(n.is_some_and(|n| *n > 20), "{}={}: {n:?}", r.id, c.id);
        for b in ["a", "b"] {
            let l = rows.with(&rows.usual(), "body", b).expect("a body");
            let l = rows.with(&l, &r.id, &c.id).expect("the form offers it");
            let worn = rows.worn(&rows.clean(&l));
            assert_eq!(worn.body, b);
            assert!(c.set.parts.iter().all(|p| worn.parts.contains(p)));
        }
    }
}

#[test]
fn avatar_revision_counts_changes_of_the_users_figure() {
    let mut w = World::new();
    w.host.recast(&mut w.card);
    let r = w.host.revision();
    w.host.cast.press(w.now);
    w.host.cast.more(w.now);
    w.host.recast(&mut w.card);
    assert_eq!(
        w.host.revision(),
        r,
        "other ready-made figures are not another figure of the user's"
    );
    w.host.cast.take("preset:2");
    w.host.recast(&mut w.card);
    assert!(w.host.revision() > r);
}

#[test]
fn avatar_chosen_figure_cheers() {
    let mut w = World::new();
    w.show(
        MAIN,
        vec![el("me", "me", 500.0), el("other", "preset:3", 500.0)],
    );
    w.run(0.5);
    assert!(
        matches!(w.image(MAIN, "me"), Shown::Still(_)),
        "the outline does not move"
    );
    w.host.cast.press(w.now);
    assert_eq!(w.host.cast.choose("preset:2", w.now), Chose::Done);
    w.host.recast(&mut w.card);
    w.settle();
    w.run(0.6);
    let runs = |w: &World, n: &str| {
        let p = w.live(MAIN, n).unwrap_or_else(|| panic!("{n} is live"));
        let d = w
            .card
            .drawn
            .iter()
            .rev()
            .find(|d| d.1 == p)
            .expect("a picture");
        d.2.layers
            .iter()
            .map(|l| clips()[l.clip].name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(runs(&w, "me"), ["cheer"]);
    assert_ne!(runs(&w, "other"), ["cheer"]);
    // a game starts, the user comes back: only his own figure answers
    w.run(5.0);
    w.host.say(Say::GameStarts, w.now);
    w.run(0.5);
    assert_eq!(runs(&w, "me"), ["thumb"]);
    w.run(5.0);
    w.host.say(Say::BackFromLongGame, w.now);
    w.run(0.5);
    assert_eq!(runs(&w, "me"), ["stretch"]);
}

#[test]
fn avatar_presets_are_read() {
    let rows = builtin::rows();
    let read = |turn: serde_json::Value| {
        let one = json!({ "id": "x", "label": "X", "look": {}, "turn": turn });
        let list = json!({ "presets": [one] }).to_string();
        presets::parse(&list, rows).expect("a list")[0].turn
    };
    for (turn, want) in [
        (json!(0), 0),
        (json!(12), 12),
        (json!(-11), -11),
        (json!(90), 45),
        (json!(-9_000_000_000i64), -45),
        (json!(7.5), 0),
        (json!("7"), 0),
        (json!(null), 0),
    ] {
        assert_eq!(read(turn.clone()), want, "{turn}");
    }
    let read = |phase: serde_json::Value| {
        let one = json!({ "id": "x", "label": "X", "look": {}, "phase": phase });
        let list = json!({ "presets": [one] }).to_string();
        presets::parse(&list, rows).expect("a list")[0].phase
    };
    for (phase, want) in [
        (json!(0), 0),
        (json!(3.1), 310),
        (json!(-2.5), 0),
        (json!(1e300), 6000),
        (json!("7"), 0),
        (json!(null), 0),
    ] {
        assert_eq!(read(phase.clone()), want, "{phase}");
    }
    for bad in ["", "[]", "{}", "{\"presets\": [{}]}", "{\"presets\": 1}"] {
        assert_eq!(presets::parse(bad, rows), None, "{bad}");
    }
}
