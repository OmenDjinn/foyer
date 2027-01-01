//! The parts of Foyer on their pages: in Settings › Updates and among the extensions, on a golden theme. What downloads, checks and
//! exchanges them is tried in `lco-parts`; here it is what the theme gets, what a press does, and what waits for a game.

use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::forms::items_of;

fn rig_of(theme: &str, route: &str, params: &str) -> Rig {
    let r = rig_on(theme);
    r.live.go(route, params, "");
    r
}

/// On a theme that has the forms and the dialogs.
fn rig(route: &str, params: &str) -> Rig {
    rig_of("_golden-api134", route, params)
}

/// The rows of the form in front: id, label, what stands at the right, can be pressed.
fn rows_of(l: &Live) -> Vec<(String, String, String, bool)> {
    items_of(&field(&l.get("Forms", "current"), "rows"))
        .iter()
        .map(|r| {
            let t = |k| text(&field(r, k));
            (
                t("id"),
                t("label"),
                t("text"),
                field(r, "enabled") == b(true),
            )
        })
        .collect()
}

fn ids(l: &Live) -> Vec<String> {
    rows_of(l).into_iter().map(|r| r.0).collect()
}

fn facts_of(l: &Live) -> Vec<(String, String)> {
    items_of(&l.get("Forms", "facts"))
        .iter()
        .map(|f| (text(&field(f, "label")), text(&field(f, "value"))))
        .collect()
}

fn dialog(l: &Live) -> Option<String> {
    let open = l.layers.borrow().iter().any(|x| x.0 == "dialog");
    open.then(|| text(&field(&l.get("Dialog", "spec"), "title")))
}

#[test]
fn updates_lists_foyer_and_its_parts() {
    let r = rig("settings", LIST);
    let l = &r.live;
    l.step_parts("new");
    let rows = rows_of(l);
    let of = |id: &str| {
        rows.iter()
            .find(|r| r.0 == id)
            .unwrap_or_else(|| panic!("{id}: {rows:?}"))
    };
    assert_eq!(of("updates-foyer").1, "Foyer");
    let part = of("part-recorder");
    assert_eq!(part.1, "Recorder");
    // every part that belongs to Foyer has its row and its page
    for k in KNOWN.iter().filter(|k| k.section == Section::Core) {
        let row = of(&format!("{PAGE}{}", k.id));
        assert_eq!((row.1.as_str(), row.3), (k.name, true));
        assert!(row.2.ends_with("is available"), "{row:?}");
        l.go("settings", &format!("{PAGE}{}", k.id), "");
        assert_eq!(rows_of(l)[0].0, "part:get", "{}", k.id);
        l.back();
    }
    // an extension is not in this list
    assert!(!rows.iter().any(|r| r.0.contains("presentmon")), "{rows:?}");
    for id in [LOOK, AUTO, RESET, COPY] {
        assert!(of(id).3, "{id}");
    }
    // they go into their pages
    l.go("settings", "part-recorder", "");
    assert_eq!(l.form_now().0, "part-recorder");
    assert_eq!(rows_of(l)[0].0, "part:get");
}

#[test]
fn the_page_of_a_part_follows_what_happens() {
    let r = rig("settings", "part-recorder");
    let l = &r.live;
    let now = |l: &Live| rows_of(l)[0].1.clone();
    assert_eq!(now(l), "Up to date");
    assert!(!rows_of(l)[0].3);
    l.step_parts("new");
    assert!(now(l).starts_with("Update to "), "{}", now(l));
    let f = facts_of(l);
    for want in ["Installed", "Newest", "From", "Status"] {
        assert!(f.iter().any(|f| f.0 == want), "{want}: {f:?}");
    }
    l.step_parts("back");
    assert!(ids(l).contains(&"part:back".into()), "{:?}", ids(l));
    l.step_parts("damaged");
    assert_eq!(now(l), "Repair it");
    // it belongs to Foyer
    for what in ["", "new", "back", "damaged"] {
        l.step_parts(what);
        assert!(!ids(l).contains(&"part:remove".into()), "{what}");
    }
}

#[test]
fn a_press_puts_the_right_thing_on_the_list() {
    let r = rig("settings", "part-recorder");
    let l = &r.live;
    let todo = |l: &Live| -> Vec<Todo> { l.parts.todo.borrow().iter().cloned().collect() };
    l.step_parts("new");
    let version = l.parts.views.borrow()[RECORDER]
        .newer()
        .unwrap()
        .version
        .clone();
    l.form_activate("part:get");
    assert_eq!(
        todo(l),
        [Todo::Get {
            id: RECORDER,
            version
        }]
    );
    // twice is once
    l.form_activate("part:get");
    assert_eq!(todo(l).len(), 1);
    // and it can be taken back while it waits
    l.form_activate("part:stop");
    assert_eq!(todo(l), []);
    l.step_parts("back");
    l.form_activate("part:back");
    assert_eq!(todo(l), [Todo::Back(RECORDER)]);
    l.step_parts("");
    l.form_activate("part:check");
    assert_eq!(todo(l), [Todo::Check(Some(RECORDER))]);
    // a row that is not there does nothing
    l.step_parts("");
    l.form_activate("part:get");
    l.form_activate("part:remove");
    assert_eq!(todo(l), []);
    // what is new, in words
    l.form_activate("part:news");
    assert!(dialog(l).unwrap().starts_with("New in Recorder "));
}

#[test]
fn going_back_to_what_came_with_foyer_asks_first() {
    let r = rig("settings", LIST);
    let l = &r.live;
    l.form_activate(RESET);
    assert_eq!(
        dialog(l).as_deref(),
        Some("Use the parts that came with Foyer?")
    );
    assert!(l.parts.todo.borrow().is_empty());
    l.parts_answered(ASK_RESET, false);
    assert!(l.parts.todo.borrow().is_empty());
    l.parts_answered(ASK_RESET, true);
    assert_eq!(l.parts.todo.borrow()[0], Todo::Reset);
}

#[test]
fn updates_by_themselves_are_off_until_they_are_wanted() {
    let r = rig("settings", LIST);
    let l = &r.live;
    assert!(!l.shared.share_config().component_auto);
    l.step_parts("new");
    l.form_set(AUTO, "true");
    assert!(l.shared.share_config().component_auto);
    let ids: Vec<_> = l.parts.todo.borrow().iter().filter_map(Todo::id).collect();
    // the service of the controllers takes the password, so it is never among them
    assert_eq!(ids.len(), KNOWN.len() - 1, "{ids:?}");
    assert!(!ids.contains(&CONTROLLERS));
    // one that is not installed is never brought by that
    l.step_parts("missing");
    l.parts_all();
    let ids: Vec<_> = l.parts.todo.borrow().iter().filter_map(Todo::id).collect();
    let core = KNOWN.iter().filter(|k| k.section == Section::Core);
    let core: Vec<_> = core.map(|k| k.id).filter(|id| *id != CONTROLLERS).collect();
    assert!(ids.len() == core.len() && core.iter().all(|id| ids.contains(id)));
}

#[test]
fn an_official_extension_is_always_in_the_list() {
    let r = rig_of("_golden-api162", "extensions", "");
    let l = &r.live;
    let of = |l: &Live| {
        let e = items_of(&l.get("Extensions", "installed"))[0].clone();
        let t = |k| text(&field(&e, k));
        (
            t("id"),
            t("action"),
            t("second-line"),
            field(&e, "official") == b(true),
            field(&e, "removable") == b(true),
        )
    };
    for (what, line) in [
        ("", "0."),
        ("missing", "Not installed"),
        ("fetching", "Downloading, 47 %"),
    ] {
        l.step_parts(what);
        let e = of(l);
        assert_eq!(
            (e.0.as_str(), e.1.as_str(), e.3),
            ("official:presentmon", "open", true),
            "{what}"
        );
        assert!(e.2.starts_with(line), "{what}: {}", e.2);
        assert_eq!(e.4, what != "missing", "{what}");
    }
}

/// The service of the controllers belongs to the system: its page says what comes before the desktop asks.
#[test]
fn the_password_is_announced_before_it_is_asked_for() {
    let r = rig("settings", "part-controllers");
    let l = &r.live;
    l.step_parts("new");
    let todo = |l: &Live| l.parts.todo.borrow().iter().cloned().collect::<Vec<_>>();
    l.form_activate("part:get");
    assert_eq!(dialog(l).as_deref(), Some("Change the controller service?"));
    assert_eq!(todo(l), []);
    l.parts_answered(ASK_ROOT, false);
    assert_eq!(todo(l), []);
    l.form_activate("part:get");
    l.parts_answered(ASK_ROOT, true);
    assert!(matches!(
        &todo(l)[..],
        [Todo::Get {
            id: CONTROLLERS,
            ..
        }]
    ));
}

/// The official ones and those of the community are two tabs.
#[test]
fn each_kind_of_extension_has_its_tab() {
    let r = rig("extensions", "");
    let l = &r.live;
    l.step_parts("missing");
    let one = |id: &str, official| lco_api::mirror::ExtensionInfo {
        id: id.into(),
        name: format!("The {id}"),
        official,
        ..Default::default()
    };
    // (one that comes with Foyer is official too, and has the switch of the others)
    *l.ext.rows.borrow_mut() = vec![one("a.b", false), one("ours", true)];
    l.ext_put();
    let ids = |k: &str| -> Vec<String> {
        let all = items_of(&l.get("Extensions", k));
        all.iter().map(|e| text(&field(e, "id"))).collect()
    };
    let tab = || l.get("Extensions", "tab");
    assert_eq!(items_of(&l.get("Extensions", "tabs")).len(), 2);
    // it opens with the official ones
    assert_eq!(tab(), n(0.0));
    assert_eq!(
        ids("shown"),
        [
            "official:presentmon",
            "official:scskiller",
            "official:ludusavi",
            "official:spotify",
            "official:steam-addon",
            "ours"
        ]
    );
    l.ext_set_tab(1);
    assert_eq!(tab(), n(1.0));
    assert_eq!(ids("shown"), ["a.b"]);
    // the list of all is the same on both, for a theme without tabs
    assert_eq!(
        ids("installed"),
        [
            "official:presentmon",
            "official:scskiller",
            "official:ludusavi",
            "official:spotify",
            "official:steam-addon",
            "ours",
            "a.b"
        ]
    );
    // what is read again changes no tab; the page opened again begins at the first one, unless one of the other is named
    l.step_parts("");
    assert_eq!(tab(), n(1.0));
    l.go("home", "", "");
    l.go("extensions", "", "");
    assert_eq!(tab(), n(0.0));
    l.go("home", "", "");
    l.go("extensions", "The a.b", "");
    assert_eq!(tab(), n(1.0));
}

#[test]
fn its_page_installs_and_removes_it() {
    let r = rig("extensions", "");
    let l = &r.live;
    l.step_parts("missing");
    l.ext_activate("official:presentmon");
    assert_eq!(l.on_part_ext(), Some(PRESENTMON));
    let rows = rows_of(l);
    assert_eq!(rows[0].0, "part:get");
    assert!(rows[0].1.starts_with("Install "), "{rows:?}");
    l.step_parts("");
    assert_eq!(ids(l).last().unwrap(), "part:remove");
    l.form_activate("part:remove");
    assert_eq!(dialog(l).as_deref(), Some("Remove PresentMon?"));
    l.parts_answered(ASK_REMOVE, false);
    assert!(l.parts.todo.borrow().is_empty());
    l.part_ask_remove(PRESENTMON);
    l.parts_answered(ASK_REMOVE, true);
    assert_eq!(l.parts.todo.borrow()[0], Todo::Remove(PRESENTMON));
}

/// An older theme has only the switch: it must not turn off something that has no switch.
#[test]
fn the_switch_of_an_older_theme_opens_its_page() {
    let r = rig("extensions", "");
    let l = &r.live;
    l.ext_set_enabled("official:presentmon", false);
    assert_eq!(l.on_part_ext(), Some(PRESENTMON));
}

#[test]
fn a_page_there_is_not_is_none() {
    for p in [
        "ext:official:nothing",
        "ext:official:recorder",
        "ext:presentmon",
        "official:presentmon",
        "",
    ] {
        assert_eq!(ext_params(p), None, "{p}");
    }
    assert_eq!(ext_params("ext:official:presentmon"), Some(PRESENTMON));
    assert!(part_of("part-nothing").is_none());
}

#[test]
fn while_a_game_runs_nothing_is_fetched_or_exchanged() {
    let p = Parts::default();
    let get = Todo::Get {
        id: RECORDER,
        version: "1".into(),
    };
    for t in [
        get.clone(),
        Todo::Reset,
        Todo::Bring,
        Todo::Look { asked: false },
        Todo::Worked(RECORDER),
    ] {
        p.add(t);
    }
    assert_eq!(p.busy_with(RECORDER, true), Busy::Waiting(For::Game));
    // only a note is taken
    assert_eq!(p.next(true), Some(Todo::Worked(RECORDER)));
    assert_eq!(p.next(true), None);
    assert_eq!(p.next(false), Some(get));
    assert_eq!(p.next(false), Some(Todo::Reset));
    assert_eq!(p.next(false), Some(Todo::Bring));
}

/// A test run and the tests read none of the user's parts.
#[test]
fn a_test_run_touches_nothing() {
    let p = Parts::new("0.3.0", true);
    assert!(p.dirs.is_none());
    assert_eq!(p.views.borrow().len(), KNOWN.len());
}

/// Without the add-on in Steam what needs it is off, and says where to get it. What was set is kept.
#[test]
fn without_the_steam_addon_its_rows_are_off_and_point_to_it() {
    let r = rig("settings", "steam-friends");
    let l = &r.live;
    let row = |id: &str| {
        let f = l.get("Forms", "current");
        items_of(&field(&f, "rows"))
            .into_iter()
            .find(|r| text(&field(r, "id")) == id)
    };
    assert!(l.has_addon() && row(NEEDS_ADDON).is_none());
    l.step_parts("missing");
    l.show_form();
    assert!(!l.has_addon() && !l.friends_there());
    let first = row(NEEDS_ADDON).expect("the row that points to it");
    assert_eq!(text(&field(&first, "label")), "Needs the Steam add-on");
    for id in ["steam-friends", "steam-notices"] {
        let x = row(id).expect(id);
        assert_eq!(
            (field(&x, "enabled"), field(&x, "flag")),
            (b(false), b(false)),
            "{id}"
        );
    }
    // the wish itself is not touched
    assert!(l.shared.steam_friends());
    l.form_activate(NEEDS_ADDON);
    assert_eq!(l.on_part_ext(), Some(STEAM_ADDON));
    l.back();
    assert_eq!(l.form_now().0, "steam-friends");
    l.step_parts("");
    l.show_form();
    assert!(row(NEEDS_ADDON).is_none());
}

/// Its page while Steam runs: nothing is closed before somebody said so.
#[test]
fn steam_is_restarted_only_after_a_question() {
    use lco_parts::check::Word;
    let r = rig("extensions", "");
    let l = &r.live;
    let word = Word::Later(lco_parts::steam::RUNS.into());
    l.parts
        .views
        .borrow_mut()
        .get_mut(STEAM_ADDON)
        .unwrap()
        .report
        .word = word;
    l.parts_point_to(STEAM_ADDON);
    let todo = |l: &Live| l.parts.todo.borrow().iter().cloned().collect::<Vec<_>>();
    l.form_activate("part:restart");
    assert_eq!(dialog(l).as_deref(), Some("Restart Steam?"));
    l.parts_answered(ASK_STEAM, false);
    assert_eq!(todo(l), []);
    l.parts_answered(ASK_STEAM, true);
    assert_eq!(todo(l), [Todo::Restart(STEAM_ADDON)]);
    // never under a game
    assert!(todo(l)[0].waits());
}

/// The launch options of a game that Steam starts are handed on by the add-on: no other game's are touched by that.
#[test]
fn launch_options_of_steam_games_wait_for_the_addon() {
    let r = rig("home", "");
    let l = &r.live;
    let (steam, other) = {
        let mut rows = l.rows.borrow_mut();
        rows[0].runner = "steam".into();
        rows[1].runner = "wine".into();
        (rows[0].id.to_string(), rows[1].id.to_string())
    };
    assert!(!l.launch_needs_addon(&steam));
    l.step_parts("missing");
    assert!(l.launch_needs_addon(&steam));
    assert!(!l.launch_needs_addon(&other));
    // the page for all games stays on: it is for the others, too
    assert!(!l.launch_needs_addon("global"));
}

/// The themes are parts, too. A new version of one that is on the screen is used from the next start on, and that is said.
#[test]
fn a_theme_that_was_updated_waits_for_the_next_start() {
    use lco_parts::check::Word;
    use lco_parts::parts::{LUMEN, NXE, THEME_API};
    use lco_themes::vocab::{API_MAJOR, API_MINOR};
    assert_eq!(THEME_API, (API_MAJOR, API_MINOR));
    let r = rig("settings", LIST);
    let l = &r.live;
    // they stand together under a heading
    let all = ids(l);
    let at = all.iter().position(|i| i == "themes").expect("a heading");
    assert_eq!(all[at + 1..at + 4], ["part-nxe", "part-lumen", "part-iris"]);
    let t = tempfile::tempdir().unwrap();
    let mut v = sample("");
    for id in [NXE, LUMEN] {
        let dir = t.path().join(id);
        std::fs::create_dir(&dir).unwrap();
        v.get_mut(id).unwrap().report.path = Some(dir.join("theme.toml"));
    }
    l.themes_still_old(&mut v);
    // Lumen is not on the screen (this is a theme of the tests), the files of NXE are always read
    assert_eq!(v[LUMEN].report.word, Word::Ready);
    assert_eq!(v[NXE].report.word, Word::StillOld);
    *l.parts.views.borrow_mut() = v;
    l.go("settings", FIRST_THEME, "");
    assert!(ids(l).contains(&"part:restart".to_string()), "{:?}", ids(l));
}

/// Without the extension there is no tile, and the page of its notices says where to get it.
#[test]
fn without_the_spotify_extension_its_tile_is_gone_and_its_page_points_to_it() {
    let r = rig("settings", "sound-spotify");
    let l = &r.live;
    let row = |id: &str| {
        let f = l.get("Forms", "current");
        items_of(&field(&f, "rows"))
            .into_iter()
            .any(|r| text(&field(&r, "id")) == id)
    };
    assert!(l.spotify_there() && row("song-notice") && !row(NEEDS_SPOTIFY));
    l.step_parts("missing");
    l.show_form();
    assert!(!l.spotify_there() && !row("song-notice"));
    l.form_activate(NEEDS_SPOTIFY);
    assert_eq!(l.on_part_ext(), Some(SPOTIFY));
    // the one that came with Foyer is used: nothing is downloaded
    assert_eq!(rows_of(l)[0].0, "part:aside");
    l.form_activate("part:aside");
    assert_eq!(l.parts.todo.borrow()[0], Todo::Aside(SPOTIFY));
}

/// "Lutris base: Not installed" looked like a fault on a PC with a Lutris of its own.
#[test]
fn what_our_lutris_runs_on_is_listed_only_where_it_is_used() {
    use lco_parts::check::Word;
    use lco_parts::outside::Origin;
    let r = rig("settings", LIST);
    let l = &r.live;
    let listed = || ids(l).iter().any(|i| i == LUTRIS_BASE_PAGE);
    assert!(listed());
    let set = |base: Word, lutris: Option<Origin>| {
        let mut v = l.parts.views.borrow_mut();
        v.get_mut(LUTRIS_BASE).unwrap().report.word = base;
        v.get_mut(LUTRIS).unwrap().report.origin = lutris;
        drop(v);
        l.show_form();
    };
    set(Word::Missing, Some(Origin::Own));
    assert!(!listed());
    assert!(ids(l).iter().any(|i| i == "part-lutris"));
    // our Lutris without it is a fault, and is seen
    set(Word::Missing, None);
    assert!(listed());
    set(Word::Ready, Some(Origin::Own));
    assert!(listed());
}

/// "One restart is left" stood there after every restart: an old recorder that runs on is nothing that Foyer's restart changes.
#[test]
fn only_a_theme_waits_for_a_restart_of_foyer() {
    use lco_parts::check::Word;
    use lco_parts::parts::{LUMEN, RECORDER};
    let r = rig("settings", LIST);
    let l = &r.live;
    let old = |id: &str| {
        let mut v = l.parts.views.borrow_mut();
        v.get_mut(id).unwrap().report.word = Word::StillOld;
    };
    old(RECORDER);
    assert_eq!(l.parts_told().old, []);
    old(LUMEN);
    let told = l.parts_told().old;
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].name, "Lumen");
    assert!(!told[0].version.is_empty() && !told[0].notes.is_empty());
}
