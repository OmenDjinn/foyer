//! A theme of the Theme API is shown with what lies in its own folder, and its settings are kept apart from NXE's; NXE is as it
//! always was. SPDX-License-Identifier: GPL-3.0-only

use super::*;
use slint_interpreter::ComponentInstance;

pub(super) struct Rig {
    pub(super) live: Rc<Live>,
    c: ComponentInstance,
    tmp: tempfile::TempDir,
}

/// A `Live` on a golden theme's screens. `theme`: with the folder this test wrote (`theme/`), else as NXE.
pub(super) fn rig(theme: bool) -> Rig {
    rig_with(theme, "")
}

/// [`rig`]; the theme's theme.toml has these lines, too: what stands before their first table goes to the top of it.
pub(super) fn rig_with(theme: bool, more: &str) -> Rig {
    rig_of(theme, more, vec![])
}

/// [`rig`] on a console that has these themes beside NXE, each named "The <id>" (the one of this test is `theme`).
pub(super) fn rig_beside(theme: bool, ids: &[&str]) -> Rig {
    let row = |id: &&str| crate::ThemeRow {
        id: id.to_string(),
        name: format!("The {id}"),
        author: String::new(),
        version: "1".into(),
        license: String::new(),
        user: false,
        preview: None,
    };
    rig_of(theme, "", ids.iter().map(row).collect())
}

fn rig_of(theme: bool, more: &str, themes: Vec<crate::ThemeRow>) -> Rig {
    let (def, c) = crate::apitheme::golden("_golden-api139");
    let globals: Vec<(String, Vec<String>)> = def
        .globals()
        .map(|g| {
            let cb = def.global_callbacks(&g);
            let cb = cb.map(|l| l.collect()).unwrap_or_default();
            (g, cb)
        })
        .collect();
    let tmp = tempfile::tempdir().unwrap();
    let d = |n: &str| tmp.path().join(n);
    std::fs::create_dir_all(d("lutris-console/nxe")).unwrap();
    write_theme(&d("theme"), more);
    let live = Live::attach(
        &c,
        &globals,
        &crate::live::Start {
            home: d("lutris-console/nxe"),
            files: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe"),
            themes,
            nxe: None,
            theme_id: theme.then(|| "theme".into()),
            theme_dir: theme.then(|| d("theme")),
            version: "0".into(),
            trial: true,
            writer: None,
            heroes: d("heroes"),
            covers: d("covers"),
            logos: d("logos"),
            wide: d("wide"),
            choose: d("choose"),
            helper_cache: d("helper"),
            facts: d("facts"),
            config: d("config.toml"),
            launch: None,
        },
        1280.0,
        720.0,
    );
    Rig { live, c, tmp }
}

pub(super) fn picture(p: &Path, w: u32, h: u32) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    image::RgbImage::from_pixel(w, h, image::Rgb([1, 2, 3]))
        .save(p)
        .unwrap();
}
fn empty(p: &Path) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, "").unwrap();
}

/// `more`: keys for the top, then tables; the lines of a first table that is there already (`[motion]`) are added to that one.
fn write_theme(d: &Path, more: &str) {
    for f in [
        "overlay/overlay.slint",
        "assets/calm.ogg",
        "assets/game.ogg",
        "assets/many/1.ogg",
        "assets/many/2.ogg",
        "assets/many/3.ogg",
        "assets/accept.wav",
    ] {
        empty(&d.join(f));
    }
    picture(&d.join("assets/hero.png"), 7, 5);
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="11" height="13"><path fill="#fff" d="M0 0h9v9z"/></svg>"##;
    std::fs::create_dir_all(d.join("icons")).unwrap();
    std::fs::write(d.join("icons/star.svg"), svg).unwrap();
    let toml = r##"
        id = "theme"
        name = "Theme"
        summary = "Of this test"
        version = "4.5.6"
        api = "1.39"
        entry = "theme.slint"
        [screens]
        implemented = ["home"]
        [design]
        width = 1920
        height = 1080
        [tokens]
        accent = "#102030"
        [motion]
        focus_ms = 77
        [overlay]
        file = "overlay/overlay.slint"
        dim = false
        cards = true
        [overlay.pictures]
        wide = [300, 150]
        notice = [64, 64]
        [gallery]
        columns = 3
        rows = 4
        picture = [504, 284]
        latest = true
        [assets]
        hero = "assets/hero.png"
        [sounds]
        accept = "assets/accept.wav"
        toast = "assets/accept.wav"
        favourite = "assets/accept.wav"
        [[slot]]
        id = "capture"
        kind = "sound"
        label = "A capture"
        fallback = "assets/accept.wav"
        [audio]
        fade_in_ms = 2500
        duck_to = 0.4
        one_each = true
        crossfade = true
        [audio.music]
        splash = ""
        default = "assets/calm.ogg"
        game = "assets/game.ogg"
        details = "assets/many"
        "home/primary" = "assets/many"
        "home/top" = ""
        "library/grid" = "assets/game.ogg"
        [[channel]]
        id = "recent"
        items = ["running", "latest:3"]
        [[channel]]
        id = "board"
        items = ["last", "themes", "tip:one", "tip:two", "page:library"]
        arrange = true
        [[tip]]
        id = "one"
        label = "One"
        [[tip]]
        id = "two"
        label = "Two"
        [[param]]
        key = "glow"
        label = "Glow"
        kind = "select"
        default = "soft"
        options = [{ id = "soft", label = "Soft" }, { id = "off", label = "Off" }]
        [[param]]
        key = "game-art"
        label = "Art"
        kind = "select"
        default = "rows"
        options = [{ id = "rows", label = "Rows" }, { id = "none", label = "None" }]
        "##;
    let table = |head: &str| head.starts_with('[') && !head.starts_with("[[");
    let there = |head: &str| table(head) && toml.lines().any(|l| l.trim() == head);
    let (toml, more) = match more.split_once('\n') {
        Some((head, rest)) if there(head) => {
            let end = rest.find("\n[").map_or(rest.len(), |i| i + 1);
            let (own, rest) = rest.split_at(end);
            (toml.replacen(head, &format!("{head}\n{own}"), 1), rest)
        }
        _ => (toml.to_string(), more),
    };
    // where its first table begins (its lines may stand further in)
    let first = more
        .split_inclusive('\n')
        .take_while(|l| !l.trim_start().starts_with('['))
        .map(str::len)
        .sum();
    let (top, tables) = more.split_at(first);
    let all = format!("{top}\n{toml}\n{tables}\n");
    // (the console takes one it cannot read for an empty one, and NXE's words stand in)
    toml::from_str::<toml::Table>(&all).expect("the theme.toml of the test");
    std::fs::write(d.join("theme.toml"), all).unwrap();
}

impl Rig {
    /// Every member of every global the screens have.
    pub(super) fn members(&self) -> Vec<(String, String)> {
        let def = self.c.definition();
        let of = |g: String| {
            let l = def.global_properties(&g).unwrap();
            l.map(|(p, _)| (g.clone(), p)).collect::<Vec<_>>()
        };
        def.globals().flat_map(of).collect()
    }
    /// In the folder of this test.
    pub(super) fn path(&self, n: &str) -> PathBuf {
        self.tmp.path().join(n)
    }
    pub(super) fn get(&self, g: &str, p: &str) -> Value {
        self.c.get_global_property(g, p).unwrap()
    }
    pub(super) fn ask(&self, g: &str, f: &str, k: &str) -> Value {
        self.c.invoke_global(g, f, &[s(k)]).unwrap()
    }
    fn size_of(&self, f: &str, k: &str) -> (u32, u32) {
        match self.ask("Lco", f, k) {
            Value::Image(i) => (i.size().width, i.size().height),
            _ => (0, 0),
        }
    }
    pub(super) fn say(&self, g: &str, f: &str, a: &[&str]) {
        let a: Vec<Value> = a.iter().map(|k| s(k)).collect();
        self.c.invoke_global(g, f, &a).unwrap();
    }
    pub(super) fn settings(&self) -> toml::Table {
        let p = self.tmp.path().join("lutris-console/nxe/settings.toml");
        toml::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }
    fn params(&self) -> Vec<String> {
        let Value::Model(m) = self.get("Params", "items") else {
            return vec![];
        };
        m.iter().map(|p| text(&field(&p, "key"))).collect()
    }
    fn after(&self, arg: &str) -> Option<PathBuf> {
        let a = self.live.overlay_args();
        let i = a.iter().position(|x| x == arg)?;
        a.get(i + 1).map(PathBuf::from)
    }
}

#[test]
fn a_theme_is_seen_and_heard_with_its_own_files() {
    let r = rig(true);
    let own = r.tmp.path().join("theme");
    // its numbers and colours, and nothing of NXE's where it has none
    assert_eq!(num(&r.get("Lco", "design-width")), 1920.0);
    assert_eq!(num(&r.get("Lco", "design-height")), 1080.0);
    assert_eq!(num(&r.get("Motion", "focus-ms")), 77.0);
    assert_eq!(num(&r.get("Motion", "leave-ms")), 0.0);
    assert_eq!(
        r.get("Tokens", "accent"),
        Value::Brush(color("#102030").into())
    );
    // its pictures and signs; a sign it has none of is NXE's
    assert_eq!(r.size_of("asset", "hero"), (7, 5));
    assert_eq!(r.size_of("icon", "star"), (11, 13));
    let nxe = r.size_of("icon", "power");
    assert!(nxe.0 > 13, "{nxe:?}");
    assert_eq!(text(&r.ask("Lco", "asset-source", "hero")), "theme");
    // the user's own in place of it, where the guide says
    let mine = r.tmp.path().join("lutris-console/user-assets/theme");
    picture(&mine.join("hero.png"), 3, 2);
    r.live.pictures.borrow_mut().clear();
    assert_eq!(r.size_of("asset", "hero"), (3, 2));
    assert_eq!(text(&r.ask("Lco", "asset-source", "hero")), "user");

    // its music, by the page in front, and the user's in place of it
    let l = &r.live;
    assert_eq!(l.music_of_theme(), Some(own.join("assets/calm.ogg")));
    l.stack.borrow_mut().last_mut().unwrap().route = "game".into();
    assert_eq!(l.music_of_theme(), Some(own.join("assets/game.ogg")));
    empty(&mine.join("music/a.ogg"));
    assert_eq!(l.music_of_theme(), Some(own.join("assets/game.ogg")));
    // "" is silence there, also for what the user put in the place of all the theme's music
    l.stack.borrow_mut().last_mut().unwrap().route = "splash".into();
    assert_eq!(l.music_of_theme(), None);
    l.stack.borrow_mut().last_mut().unwrap().route = "home".into();
    assert_eq!(l.music_of_theme(), Some(mine.join("music")));
    let req = l.music_req(lco_audio::chain::Source::File(own.clone()));
    assert_eq!(req.fade_in, Duration::from_millis(2500));
    assert_eq!(req.fade_out, lco_audio::engine::FADE_OUT);
    assert!(req.keep && req.crossfade);

    // what the user put in place of NXE's music is NXE's
    std::fs::remove_dir_all(mine.join("music")).unwrap();
    empty(&l.home.join("my-files/music/home.ogg"));
    l.music_play();
    assert_eq!(l.music_asked(), Some(own.join("assets/calm.ogg")));

    // a tune of the game goes first, but where the theme wants silence
    let tune = r.path("tune.ogg");
    l.music_of("7");
    l.music_told(&crate::facts::Said::Tune {
        key: "7".into(),
        file: Some(tune.clone()),
    });
    assert_eq!(l.music_asked(), Some(tune.clone()));
    l.stack.borrow_mut().last_mut().unwrap().route = "splash".into();
    l.music_play();
    assert_eq!(l.music_asked(), None);
    l.stack.borrow_mut().last_mut().unwrap().route = "home".into();
    l.music_play();
    assert_eq!(l.music_asked(), Some(tune));

    // its guide over a game, with the console's library
    assert_eq!(r.after("--style"), Some(own.join("overlay/overlay.slint")));
    assert!(r.after("--lib").unwrap().join("api.slint").is_file());
}

/// The app's UI thread fails a debug assertion where it looks for a sound file (`lco_ui::uithread`); the theme's music is asked
/// for on that thread, once a second.
#[test]
fn the_theme_music_is_asked_for_without_a_look_from_the_ui_thread() {
    let r = rig(true);
    let l = &r.live;
    lco_audio::chain::ban_lookups_here();
    assert!(l.music_of_theme().is_some());
    l.music_play();
    assert!(l.music_asked().is_some());
}

/// Music switched off, volume 0, another player: silence, and the same piece comes back after each.
#[test]
fn the_theme_music_stops_and_comes_back() {
    let r = rig(true);
    let l = &r.live;
    let set = |k: &str, v: toml::Value| {
        l.set.borrow_mut().insert(k.into(), v);
        l.music_play();
        l.music_asked()
    };
    l.music_play();
    let piece = l.music_asked();
    assert!(piece.is_some());
    assert_eq!(set("music", false.into()), None);
    assert_eq!(set("music", true.into()), piece);
    assert_eq!(set("music-volume", 0.into()), None);
    assert_eq!(set("music-volume", 40.into()), piece);
    l.music_other(true);
    assert_eq!(l.music_asked(), None);
    l.music_other(false);
    assert_eq!(l.music_asked(), piece);
}

/// 1.49: of a folder each game has one piece, the same each time; and the music steps back while something lies over the page.
#[test]
fn a_game_keeps_its_piece_and_the_music_steps_back_under_the_guide() {
    let r = rig(true);
    let l = &r.live;
    l.stack.borrow_mut().last_mut().unwrap().route = "details".into();
    let of = |key: &str| {
        l.music_of(key);
        l.music_of_theme().unwrap()
    };
    let games: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let first: Vec<PathBuf> = games.iter().map(|g| of(g)).collect();
    let again: Vec<PathBuf> = games.iter().map(|g| of(g)).collect();
    assert_eq!(first, again);
    let mut all = first.clone();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 3, "all of them are heard");

    let req = l.music_req(lco_audio::chain::Source::File(first[0].clone()));
    assert_eq!(req.duck_to, 0.4);
    let under = |r: &Rig| r.live.music_is_under();
    assert!(!under(&r));
    for (layer, steps_back) in [
        ("main-menu", true),
        ("power", true),
        ("context-menu", false),
    ] {
        l.layers.borrow_mut().push((layer.into(), String::new()));
        l.push_layer();
        assert_eq!(under(&r), steps_back, "{layer}");
        l.close_layers();
        assert!(!under(&r));
    }
    drop(r);
    // NXE's stays as it is
    let r = rig(false);
    r.live
        .layers
        .borrow_mut()
        .push(("dialog".into(), String::new()));
    r.live.push_layer();
    assert!(!under(&r));
}

/// 1.49: a place on a page may have music of its own (`route/zone`). It begins once the cursor stays there; what was heard before goes
/// on until then, and comes back after.
#[test]
fn a_place_on_a_page_has_its_own_music() {
    let r = rig(true);
    let own = r.tmp.path().join("theme/assets");
    let l = &r.live;
    let calm = Some(own.join("calm.ogg"));
    let settled = |place: &str| {
        l.music_at(place);
        l.music_settle();
        l.music_asked()
    };
    l.music_of("7");
    assert_eq!(settled("home/shelf"), calm);
    // on the way: nothing changes, and who goes back at once heard nothing of it
    l.music_at("home/primary");
    l.music_play();
    assert_eq!(l.music_asked(), calm);
    assert_eq!(settled("home/shelf"), calm);
    // each game has its piece of the folder there, the same each time
    let of = |key: &str| {
        l.music_of(key);
        l.music_play();
        l.music_asked().unwrap()
    };
    settled("home/primary");
    let games: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let first: Vec<PathBuf> = games.iter().map(|g| of(g)).collect();
    assert_eq!(first, games.iter().map(|g| of(g)).collect::<Vec<_>>());
    let mut all = first.clone();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 3, "all of them are heard");
    // without a game in front it is the page's music, and "" is silence there
    l.music_of("");
    l.music_play();
    assert_eq!(l.music_asked(), calm);
    assert_eq!(settled("home/top"), None);
    // on the way out of the silence it stays silent, until it is clear where to
    l.music_at("home/primary");
    l.music_play();
    assert_eq!(l.music_asked(), None);
    assert_eq!(settled("home/shelf"), calm);

    // another page: a place of the one that is gone does not count, and what was heard goes on until the page has found its own
    l.stack.borrow_mut().last_mut().unwrap().route = "library".into();
    l.music_play();
    assert_eq!(l.music_asked(), calm);
    l.music_at("library/list");
    l.music_at("library/grid");
    l.music_play();
    assert_eq!(l.music_asked(), calm);
    l.music_settle();
    assert_eq!(l.music_asked(), Some(own.join("game.ogg")));
    l.stack.borrow_mut().last_mut().unwrap().route = "home".into();
    l.music_play();
    assert_eq!(l.music_asked(), calm);

    // the user's own folder for that place
    let mine = r.path("lutris-console/user-assets/theme/music/home/primary/mine.ogg");
    empty(&mine);
    l.music_of("7");
    assert_eq!(settled("home/primary"), Some(mine));
    // a tune of the game goes first, as everywhere
    let tune = r.path("tune.ogg");
    l.music_told(&crate::facts::Said::Tune {
        key: "7".into(),
        file: Some(tune.clone()),
    });
    assert_eq!(l.music_asked(), Some(tune));

    // NXE has no such places
    let r = rig(false);
    r.live.music_at("home/primary");
    assert!(r.live.music_asked().is_none());
}

/// `Library.selected-section` and its kin, whoever made the groups: the group a game was chosen in, else the first that has it.
#[test]
fn the_selected_game_has_its_place_in_the_groups() {
    let r = rig(true);
    let l = &r.live;
    let place = |key: &str| {
        l.place_in_groups(key);
        let at = |p: &str| num(&r.get("Library", p)) as i64;
        let id = text(&r.get("Library", "selected-section"));
        (id, at("selected-section-index"), at("selected-in-section"))
    };
    let nowhere = (String::new(), -1, -1);
    assert_eq!(place("7"), nowhere, "no groups");
    let game = |key: &&str| l.made("game", &[("key", s(key))]);
    let group = |id: &str, games: &[&str]| {
        let games = rows(games.iter().map(game).collect());
        l.made("section", &[("id", s(id)), ("games", games)])
    };
    let two = vec![group("rpg", &["5", "7"]), group("co-op", &["9", "4", "7"])];
    l.put("Library", "groups", rows(two));
    assert_eq!(place("4"), ("co-op".into(), 1, 1));
    // in both of them
    assert_eq!(place("7"), ("rpg".into(), 0, 1));
    l.group_at.set(Some((1, 2)));
    assert_eq!(place("7"), ("co-op".into(), 1, 2));
    // another game stands there
    assert_eq!(place("9"), ("co-op".into(), 1, 0));
    // the list was sorted again: the game keeps the group it was chosen in, at its new place there
    l.group_at.set(Some((1, 0)));
    assert_eq!(place("7"), ("co-op".into(), 1, 2));
    assert_eq!(place("8"), nowhere);
    l.put("Library", "groups", rows(vec![]));
    assert_eq!(place("7"), nowhere, "the groups are gone");
}

/// 1.49: `Gallery.latest`, with the game each is of.
#[test]
fn the_newest_captures_know_their_game() {
    let r = rig(true);
    let l = &r.live;
    let mut own = unlocks::tests::game(7, 0, false, false);
    own.name = "Blue: Harbor".into();
    *l.rows.borrow_mut() = vec![own];
    let pictures = r.path("Pictures");
    for (game, name) in [("Blue: Harbor", "a"), ("Nobody", "b")] {
        picture(&pictures.join(format!("Foyer/{game}/{name}.png")), 64, 36);
    }
    let (start, _) = lco_core::share_tab::script::scripted();
    let t = lco_core::share_tab::ShareTab::new(pictures, r.path("Videos"), start)
        .with_dirs(r.path("cache"), r.path("trash"));
    let mut t = l.gallery_wall(t);
    t.peek();
    *l.gallery.tab.borrow_mut() = Some(t);
    let told = |r: &Rig| -> Vec<(String, String, Value)> {
        let l = crate::live::forms::items_of(&r.get("Gallery", "latest"));
        let of = |v: &Value, k: &str| text(&field(v, k));
        let mut l: Vec<_> = l
            .iter()
            .map(|v| (of(v, "title"), of(v, "key"), field(v, "has-thumb")))
            .collect();
        l.sort_by(|a, b| a.0.cmp(&b.0));
        l
    };
    let end = Instant::now() + Duration::from_secs(20);
    let yes = Value::Bool(true);
    let want = [
        ("Blue: Harbor".to_string(), "7".to_string(), yes.clone()),
        ("Nobody".to_string(), String::new(), yes),
    ];
    while told(&r) != want {
        assert!(Instant::now() < end, "{:?}", told(&r));
        std::thread::sleep(Duration::from_millis(5));
        l.gallery_tick();
    }
}

/// 1.49: the wall of captures has the shape the theme draws, and its pictures are as large as its cards are on this screen.
#[test]
fn the_wall_of_captures_is_the_themes_own() {
    let wall = |r: &Rig| {
        let (start, _) = lco_core::share_tab::script::scripted();
        let t = lco_core::share_tab::ShareTab::new("none".into(), "none".into(), start);
        let v = r.live.gallery_wall(t).wall_view(std::time::UNIX_EPOCH);
        ((v.columns, v.rows), r.live.gallery_picture())
    };
    let r = rig(true);
    r.live.size(1280.0, 720.0);
    assert_eq!(wall(&r), ((3, 4), Some((336, 189))));
    r.live.size(2560.0, 1440.0);
    assert_eq!(wall(&r), ((3, 4), Some((672, 379))));
    drop(r);
    let nxe = rig(false);
    assert_eq!(wall(&nxe), ((4, 2), None));
}

/// 1.49: the overlay is told what is set in the theme, defaults too; of NXE's settings its guide has never asked for any.
#[test]
fn the_overlay_is_told_the_settings_of_the_theme() {
    let told = |r: &Rig| {
        let l = r.live.own_settings().values;
        let l: Vec<String> = l.iter().map(|(k, v)| format!("{k}={v}")).collect();
        l.join(" ")
    };
    let r = rig(true);
    assert_eq!(told(&r), "game-art=rows glow=soft");
    r.say("Params", "set", &["glow", "off"]);
    r.say("Params", "set", &["attract-wait", "off"]);
    assert_eq!(told(&r), "game-art=rows glow=off");
    drop(r);
    assert_eq!(told(&rig(false)), "");
}

/// A refusal names NXE only where NXE is what one sees.
#[test]
fn a_refusal_does_not_call_a_theme_nxe() {
    let said = |r: &Rig| {
        r.live.refuse("This page does not work in NXE yet.");
        let Value::Model(m) = r.get("Toasts", "items") else {
            return String::new();
        };
        m.iter()
            .last()
            .map_or(String::new(), |t| text(&field(&t, "text")))
    };
    let r = rig(true);
    assert_eq!(said(&r), "This page does not work yet.");
    drop(r);
    assert_eq!(said(&rig(false)), "This page does not work in NXE yet.");
}

#[test]
fn what_is_set_in_a_theme_stays_in_it() {
    let r = rig(true);
    let keys = r.params();
    assert_eq!(keys[..2], ["glow", "game-art"]);
    assert!(keys.iter().any(|k| k == "attract-wait"), "{keys:?}");
    assert!(!keys.iter().any(|k| k == "backdrop" || k == "corner"));

    r.say("Params", "set", &["glow", "off"]);
    r.say("Params", "set", &["game-art", "none"]);
    r.say("Params", "set", &["attract-wait", "off"]);
    r.say("ThemeStore", "set", &["tab", "2"]);
    assert_eq!(text(&r.ask("Params", "text-of", "glow")), "off");
    assert_eq!(text(&r.ask("ThemeStore", "get", "tab")), "2");
    let t = r.settings();
    let own = &t["themes"]["theme"];
    assert_eq!(own["params"]["glow"].as_str(), Some("off"));
    assert_eq!(own["params"]["game-art"].as_str(), Some("none"));
    assert_eq!(own["store"]["tab"].as_str(), Some("2"));
    // what the console does is the same in every theme
    assert_eq!(
        t["params"].as_table().unwrap().keys().collect::<Vec<_>>(),
        ["attract-wait"]
    );
    assert!(!t.contains_key("store"));
}

/// 1.56: a theme made a setting of what it kept by itself until then. What was chosen there stays chosen, until something is set.
#[test]
fn a_new_setting_begins_with_what_the_theme_kept() {
    let more = r#"
        [[param]]
        key = "wall"
        label = "Wall"
        kind = "select"
        default = "a"
        options = [{ id = "a", label = "A" }, { id = "b", label = "B" }, { id = "c", label = "C" }]
        [[param]]
        key = "steps"
        label = "Steps"
        kind = "number"
        default = 3
    "#;
    let r = rig_with(true, more);
    let is = |k: &str| text(&r.ask("Params", "text-of", k));
    assert_eq!(is("wall"), "a");
    r.say("ThemeStore", "set", &["wall", "b"]);
    r.say("ThemeStore", "set", &["steps", "5"]);
    assert_eq!((is("wall"), is("steps")), ("b".into(), "3".into()));
    // the theme counted them
    r.say("ThemeStore", "set", &["wall", "2"]);
    assert_eq!(is("wall"), "c");
    // one it does not offer is nothing
    for none in ["z", "3", ""] {
        r.say("ThemeStore", "set", &["wall", none]);
        assert_eq!(is("wall"), "a");
    }
    // from then on it is a setting as all are
    r.say("ThemeStore", "set", &["wall", "b"]);
    r.say("Params", "set", &["wall", "a"]);
    assert_eq!(is("wall"), "a");
    r.say("ThemeStore", "set", &["wall", "c"]);
    assert_eq!(is("wall"), "a");
}

/// The picker opens the settings of the theme in front: a page that lists them, also where the theme names no section.
#[test]
fn the_settings_of_a_theme_have_a_page() {
    let r = rig(true);
    assert_eq!(r.live.own_params_page(), Some("dashboard"));
    r.live.form.set(form_at("dashboard").unwrap());
    r.live.show_form();
    let rows = forms::items_of(&field(&r.get("Forms", "current"), "rows"));
    let ids: Vec<String> = rows.iter().map(|x| text(&field(x, "id"))).collect();
    assert_eq!(ids[..2], ["glow", "game-art"], "{ids:?}");
    assert_eq!(rig(false).live.own_params_page(), None);
}

/// 1.53: a setting of a theme with the section "Movement" stands under the speed of everything, and its choice is its own.
#[test]
fn a_setting_of_the_section_movement_stands_on_that_page() {
    let r = rig(false);
    r.live.form.set(form_at("motion").unwrap());
    r.live.show_form();
    let rows = forms::items_of(&field(&r.get("Forms", "current"), "rows"));
    let ids: Vec<String> = rows.iter().map(|x| text(&field(x, "id"))).collect();
    assert_eq!(ids[..2], ["motion", "page-turns"], "{ids:?}");
    let speed = r.live.motion();
    r.live.form_choose("page-turns", 1);
    assert_eq!(text(&r.ask("Params", "text-of", "page-turns")), "original");
    assert_eq!(r.live.motion(), speed);
}

/// what the list of settings calls its last page
fn about_page(r: &Rig) -> String {
    r.live.show_form();
    let form = r.get("Forms", "current");
    let ids = forms::items_of(&field(&form, "page-ids"));
    let at = ids.iter().position(|i| text(i) == "about").unwrap();
    text(&forms::items_of(&field(&form, "pages"))[at])
}

#[test]
fn the_page_about_the_theme_has_its_name() {
    assert_eq!(about_page(&rig(true)), "About Theme");
    assert_eq!(about_page(&rig(false)), "About NXE");
}

/// The licence asks the program to say who made it and that it has no warranty: that does not go with the theme.
#[test]
fn the_page_about_another_theme_names_the_program_too() {
    let page = |own: bool| {
        let r = rig(own);
        r.live.form.set(form_at("about").unwrap());
        r.live.show_form();
        let here = r.live.updates.here().to_string();
        (r.get("Forms", "current"), here)
    };
    let ((own, here), (nxe, _)) = (page(true), page(false));
    let foot = text(&field(&own, "footer"));
    assert!(
        foot.contains("GNU GPL 3") && foot.contains("no warranty"),
        "{foot}"
    );
    assert_eq!(foot, text(&field(&nxe, "footer")));
    let says = |form: &Value, label: &str| {
        let rows = forms::items_of(&field(form, "rows"));
        let row = rows.iter().find(|x| text(&field(x, "label")) == label);
        row.map(|x| text(&field(x, "text"))).unwrap_or_default()
    };
    let app = says(&own, "Foyer");
    assert!(
        app.contains(&here) && app.contains("2026 OmenDjinn"),
        "{app}"
    );
    assert!(says(&own, "Affiliation").contains("Lutris"));
    // NXE's page has the program in its own rows
    assert_eq!(says(&nxe, "Foyer"), "");
}

#[test]
fn nxe_is_as_it_was() {
    let r = rig(false);
    let l = &r.live;
    let nxe = l.files.join("nxe");
    assert_eq!(l.look, nxe);
    assert_eq!(l.mine, l.home.join("my-files"));
    assert_eq!(l.music_of_theme(), Some(nxe.join("assets/music/home.ogg")));
    let own = l.home.join("my-files/music/home.mp3");
    empty(&own);
    assert_eq!(l.music_of_theme(), Some(own.clone()));
    std::fs::remove_file(&own).unwrap();
    let req = l.music_req(lco_audio::chain::Source::File(nxe.clone()));
    assert_eq!(req.fade_in, Duration::from_millis(1600));
    assert_eq!(req.fade_out, Duration::from_millis(700));
    assert!(!req.crossfade);
    assert_eq!(r.after("--style"), Some(nxe.join("overlay/overlay.slint")));
    assert!(r.params().iter().any(|k| k == "backdrop"));
    r.say("Params", "set", &["game-art", "none"]);
    r.say("Params", "set", &["corner", "round"]);
    r.say("ThemeStore", "set", &["tab", "2"]);
    let t = r.settings();
    assert_eq!(t["params"]["game-art"].as_str(), Some("none"));
    assert_eq!(t["params"]["corner"].as_str(), Some("round"));
    assert_eq!(t["store"]["tab"].as_str(), Some("2"));
    assert!(!t.contains_key("themes"));
}

/// four games, two of them played
pub(super) fn games() -> Vec<Row> {
    let one = |id: i64, name: &str, last: Option<i64>| Row {
        name: name.into(),
        sort_name: name.to_lowercase(),
        last,
        ..crate::live::unlocks::tests::game(id, 1, false, false)
    };
    vec![
        one(1, "Alpha", None),
        one(2, "Bravo", Some(100)),
        one(3, "Charlie", None),
        one(4, "Delta", Some(300)),
    ]
}

/// 1.49: the first row of a game's menu says what its button says; NXE, which has no such button, says Play as ever.
#[test]
fn the_menu_of_a_game_says_what_its_button_says() {
    for (own, words) in [(true, ["Play", "Continue"]), (false, ["Play", "Play"])] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = games();
        l.remake();
        for (key, word) in ["1", "2"].into_iter().zip(words) {
            assert!(l.context_menu(key));
            let first = forms::items_of(&r.get("Actions", "menu")).remove(0);
            assert_eq!(text(&field(&first, "id")), "game.play");
            assert_eq!(text(&field(&first, "label")), word, "{own} {key}");
        }
    }
}

/// 1.49: a row of games is full before anything was played, and in the order of the last time after that.
#[test]
fn the_row_latest_has_the_games_played_last_and_then_the_others() {
    let r = rig(true);
    *r.live.rows.borrow_mut() = games();
    r.live.remake();
    r.live.channels();
    let Value::Model(m) = r.get("Channels", "list") else {
        panic!("no channels")
    };
    let Value::Model(it) = field(&m.row_data(0).unwrap(), "items") else {
        panic!("no items")
    };
    let names: Vec<String> = it.iter().map(|x| text(&field(&x, "label"))).collect();
    assert_eq!(names, ["Delta", "Bravo", "Alpha"]);
}

/// A game that ends is the one played last at once: Lutris writes it down up to two seconds later, when Home is there already.
#[test]
fn a_game_that_has_just_ended_leads_the_row() {
    let r = rig(true);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    l.channels();
    let names = || {
        let Value::Model(m) = r.get("Channels", "list") else {
            panic!("no channels")
        };
        let items = crate::live::forms::items_of(&field(&m.row_data(0).unwrap(), "items"));
        items
            .iter()
            .map(|x| text(&field(x, "label")))
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(names(), "Delta Bravo Alpha");
    // (an app runs beside it: nothing is read anew from the library of this computer)
    let app = lco_core::tracker::RunningGame {
        uuid: "app:youtube".into(),
        ..Default::default()
    };
    let game = lco_core::tracker::RunningGame {
        uuid: "bravo".into(),
        game_id: Some(2),
        ..Default::default()
    };
    l.tracked(vec![app.clone(), game]);
    l.tracked(vec![app]);
    assert_eq!(names(), "Bravo Delta Alpha");
    // and what is read from Lutris too early changes nothing about that
    let mut early = games();
    l.played_into(&mut early);
    assert!(early[1].last > early[3].last);
}

/// 1.54: `enabled = false` takes a row of Home, a card or a slot away and leaves it in theme.toml.
#[test]
fn what_is_switched_off_in_the_theme_file_is_nowhere() {
    let ids = |r: &Rig, g: &str, p: &str| -> Vec<String> {
        let l = forms::items_of(&r.get(g, p)).into_iter();
        l.map(|v| text(&field(&v, "id"))).collect()
    };
    for on in [true, false] {
        let more = format!(
            "\n[[channel]]\nid = \"more\"\nlabel = \"More\"\nitems = [\"page:downloads\", \"tip:three\"]\nenabled = {on}
            [[tip]]\nid = \"three\"\nlabel = \"Three\"\nenabled = false
            [[slot]]\nid = \"sky\"\nkind = \"picture\"\nlabel = \"Sky\"\nenabled = {on}"
        );
        let r = rig_with(true, &more);
        let l = &r.live;
        l.channels();
        let has = |g: &str, p: &str, id: &str| ids(&r, g, p).iter().any(|i| i == id);
        assert_eq!(has("Channels", "list", "more"), on);
        assert_eq!(has("Themes", "slots", "sky"), on);
        assert!(has("Channels", "list", "board"));
        assert!(has("Themes", "slots", "capture"));
        // a page that stands in no other row stands in none
        assert_eq!(l.row_with("downloads"), if on { "More" } else { "" });
        if on {
            assert_eq!(row_of(&r, "more"), "page:downloads | ");
        }
    }

    // NXE's own System is switched off: it is still written down, all of it can be found elsewhere
    let r = rig(false);
    r.live.channels();
    let shown = ids(&r, "Channels", "list");
    assert_eq!(
        shown,
        ["welcome", "mine", "games", "apps", "tools", "categories"]
    );
    let all = r.live.toml["channel"].as_array().unwrap().iter();
    let off: Vec<&str> = all
        // (the friends on Steam are not switched off: a test has no Steam)
        .filter(|t| t.get("enabled").and_then(|v| v.as_bool()) == Some(false))
        .flat_map(|t| t["items"].as_array().unwrap())
        .filter_map(|i| i.as_str())
        .collect();
    assert!(!off.is_empty());
    let home: Vec<String> = (r.live.list("channel").iter())
        .filter(|t| str_of(t, "id") == "mine")
        .flat_map(|t| t["items"].as_array().unwrap().clone())
        .map(|i| i.as_str().unwrap().to_string())
        .collect();
    for i in off {
        let elsewhere = home.iter().any(|h| h == i)
            || crate::live::FORMS
                .iter()
                .any(|f| i == format!("page:{}", f.0));
        assert!(elsewhere, "{i} is lost");
    }
    assert!(!ids(&r, "Themes", "slots").contains(&"background-system".to_string()));
}

/// What a channel shows, and behind the line what the user took out of it.
fn row_of(r: &Rig, channel: &str) -> String {
    let Value::Model(m) = r.get("Channels", "list") else {
        panic!("no channels")
    };
    let ch = m
        .iter()
        .find(|c| text(&field(c, "id")) == channel)
        .expect("the channel");
    let ids = |k: &str| match field(&ch, k) {
        Value::Model(l) => l
            .iter()
            // (the game played last: whichever the library of this computer has)
            .map(|i| lco_core::arrange::name_of(&text(&field(&i, "id"))).to_string())
            .collect::<Vec<_>>()
            .join(" "),
        _ => "?".into(),
    };
    assert_eq!(
        num(&field(&ch, "count")) as usize,
        ids("items").split_whitespace().count()
    );
    format!("{} | {}", ids("items"), ids("left-out"))
}

/// 1.49: a channel with `arrange = true` is the user's to arrange, and it stays so after a restart.
#[test]
fn the_user_arranges_a_channel_that_allows_it() {
    let r = rig(true);
    r.live.channels();
    let all = "last themes tip:one tip:two page:library | ";
    assert_eq!(row_of(&r, "board"), all);
    let l = &r.live;
    l.channel_place("board", "tip:two", 0);
    l.channel_leave_out("board", "themes");
    let mine = "tip:two last tip:one page:library | themes";
    assert_eq!(row_of(&r, "board"), mine);
    // it is kept for this theme, and built anew from there
    let kept = &r.settings()["themes"]["theme"]["channels"]["board"];
    assert_eq!(kept["out"].as_array().unwrap().len(), 1);
    l.channels();
    assert_eq!(row_of(&r, "board"), mine);
    // what was taken out comes back where it is put
    l.channel_place("board", "themes", 1);
    assert_eq!(
        row_of(&r, "board"),
        "tip:two themes last tip:one page:library | "
    );
    l.channel_put_back("board");
    assert_eq!(row_of(&r, "board"), all);
    assert!(
        !r.settings()["themes"]["theme"]["channels"]
            .as_table()
            .unwrap()
            .contains_key("board")
    );
    // a row that does not allow it, or does not exist, stays as it is
    let recent = row_of(&r, "recent");
    l.channel_place("recent", "game:1", 0);
    l.channel_leave_out("nothing", "game:1");
    assert_eq!(row_of(&r, "recent"), recent);
}

/// 1.49, `GamePage.look`: what is known of a game while Home stays in front.
#[test]
fn home_shows_the_page_of_the_game_it_rests_on() {
    let r = rig(true);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    l.channels();
    let of = || text(&r.get("Online", "game-key"));
    r.say("GamePage", "look", &["2"]);
    assert_eq!((l.page_key(), of()), ("2".into(), "2".into()));
    assert_eq!(text(&r.get("Nav", "route")), "home");
    assert!(l.page_seen("2") && !l.page_seen("4"));
    r.say("GamePage", "look", &["4"]);
    assert_eq!((l.page_key(), of()), ("4".into(), "4".into()));
    // a trailer there only for who asks, and for the game that is looked at
    assert_eq!(l.film_slot("4"), None);
    r.say("Video", "request", &["hub", "2"]);
    assert_eq!(l.film_slot("4"), None);
    r.say("Video", "request", &["hub", "4"]);
    assert_eq!(l.film_slot("4"), Some("hub".into()));
    // its page has it already, and Home on the way back too
    l.go("game", "4", "");
    assert_eq!(l.page_key(), "4");
    assert_eq!(l.film_slot("4"), Some("game".into()));
    l.back();
    assert_eq!(l.page_key(), "4");
    r.say("Video", "release", &["hub"]);
    assert_eq!(l.film_slot("4"), None);
    // another place lets go, and Home takes it up again
    l.go("library", "", "");
    assert_eq!(l.page_key(), "");
    l.back();
    assert_eq!(l.page_key(), "4");
    // a tile that is no game
    r.say("GamePage", "look", &[""]);
    assert_eq!(l.page_key(), "");
    r.say("GamePage", "look", &["nobody"]);
    assert_eq!((l.page_key(), l.page_place()), (String::new(), None));
}

/// The page of another game was opened over the one of the first (from the guide): B leads back to the first game, on its page and in
/// the list behind it. In NXE too.
#[test]
fn back_on_the_page_of_a_game_it_is_about_that_game() {
    for own in [true, false] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = games();
        l.remake();
        l.go("library", "", "");
        l.go("game", "2", "");
        l.go("game", "4", "");
        let at = || {
            let d = field(&r.get("Library", "selected"), "game");
            [l.top().params, l.page_key(), text(&field(&d, "key"))].join(" ")
        };
        assert_eq!(at(), "4 4 4", "{own}");
        l.back();
        assert_eq!(at(), "2 2 2", "{own}");
        l.back();
        assert_eq!(l.top().route, "library", "{own}");
        assert_eq!(l.selected.borrow().as_str(), "2", "{own}");
    }
}

/// The menu of another game is opened from the guide: it chooses that game, and gives back the one of the place behind it, however it
/// goes. In NXE too.
#[test]
fn the_menu_of_a_game_gives_back_what_was_chosen() {
    for own in [true, false] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = games();
        l.remake();
        let chosen = || {
            let d = field(&r.get("Library", "selected"), "game");
            let key = text(&field(&d, "key"));
            assert_eq!(*l.selected.borrow(), key);
            key
        };
        let menu = |key: &str| {
            l.open_layer("main-menu", "");
            l.open_layer("context-menu", key);
            assert_eq!(chosen(), key, "{own}");
        };
        let layer = || text(&r.get("Nav", "layer"));
        l.go("game", "2", "");
        // B: the guide stands there again, and the page behind it is the one it was
        menu("4");
        l.back_pressed();
        assert_eq!((layer().as_str(), chosen().as_str()), ("main-menu", "2"));
        // a menu in the menu goes back to it first
        menu("4");
        l.open_layer("submenu", "4");
        l.back_pressed();
        assert_eq!((layer().as_str(), chosen().as_str()), ("context-menu", "4"));
        l.back_pressed();
        assert_eq!(chosen(), "2");
        // the Guide button, or a row of the menu that stays on the page: all at once
        menu("4");
        l.close_layers();
        assert_eq!((layer().as_str(), chosen().as_str()), ("none", "2"));
        // its own menu
        l.open_layer("context-menu", "2");
        l.back_pressed();
        assert_eq!(chosen(), "2");
        // a page that is opened from the menu keeps what it chose, and nothing of the menu comes later
        menu("4");
        l.go("details", "4", "");
        assert_eq!((layer().as_str(), chosen().as_str()), ("none", "4"));
        l.open_layer("main-menu", "");
        l.back_pressed();
        assert_eq!(chosen(), "4");
        l.back();
        assert_eq!((l.top().params.as_str(), chosen().as_str()), ("2", "2"));
    }
}

/// The list of collections lies over the menu of its game: B leads back to that menu, with its rows as they are by then. A list
/// that is about no game ("Games in ...") leaves the menu under it as it was.
#[test]
fn back_in_the_list_of_collections_leads_to_the_menu_of_the_game() {
    for own in [true, false] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = games();
        l.remake();
        let menu = || forms::items_of(&r.get("Actions", "menu"));
        for (params, comes) in [("4", true), ("", false)] {
            l.open_layer("context-menu", "4");
            assert!(!menu().is_empty());
            l.open_layer("add-to-category", params);
            l.put("Actions", "menu", rows(vec![]));
            l.back_pressed();
            assert_eq!(text(&r.get("Nav", "layer")), "context-menu", "{own}");
            assert_eq!(!menu().is_empty(), comes, "{own} {params:?}");
            l.back_pressed();
            assert_eq!(text(&r.get("Nav", "layer")), "none", "{own}");
        }
    }
}

/// The library was left on a collection for the page of the collections (Lumen's round button): with its new name it is still the one
/// that is open, and when it is gone the library shows all games.
#[test]
fn the_library_never_comes_back_to_a_collection_that_is_gone() {
    let r = rig(true);
    let l = &r.live;
    let put = |c: &str| {
        let mut g = games();
        for row in &mut g[..2] {
            row.categories = if c.is_empty() { vec![] } else { vec![c.into()] };
        }
        *l.rows.borrow_mut() = g;
        l.remake();
    };
    let seen = || {
        let at = |m: &str| text(&r.get("Library", m));
        (at("view-id"), num(&r.get("Library", "active-tab")) as i64)
    };
    put("Bench");
    l.go("library", "", "");
    l.show_tab("cat:Bench");
    assert_eq!(seen(), ("cat:Bench".into(), 3));
    l.coll_open();
    l.coll_follow("Another", "No");
    l.coll_follow("Bench", "Couch");
    put("Couch");
    l.back();
    assert_eq!(seen(), ("cat:Couch".into(), 3));
    l.coll_open();
    put("");
    l.back();
    assert_eq!(l.top().route, "library");
    assert_eq!(seen(), ("all".into(), 0));
}

/// Each theme has its own pictures: it begins with those that NXE has, and then neither gets what the other one does.
#[test]
fn every_theme_has_pictures_of_its_own() {
    use super::own_pictures::{Folders, forget};
    let tmp = tempfile::tempdir().unwrap();
    let d = |n: &str| tmp.path().join(n);
    let start = |id: Option<&str>| crate::live::Start {
        home: d("home"),
        files: d("files"),
        themes: vec![],
        nxe: None,
        theme_id: id.map(Into::into),
        theme_dir: None,
        version: "0".into(),
        trial: true,
        writer: None,
        heroes: d("heroes"),
        covers: d("covers"),
        logos: d("logos"),
        wide: d("wide"),
        choose: d("choose"),
        helper_cache: d("helper"),
        facts: d("facts"),
        config: d("config.toml"),
        launch: None,
    };
    let put = |p: &Path, t: &str| {
        // as the mod does: another file in its place
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p.with_extension("new"), t).unwrap();
        std::fs::rename(p.with_extension("new"), p).unwrap();
    };
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    put(&d("heroes/1-a.jpg"), "one");
    put(&d("heroes/.tmp-x"), "half");
    put(&d("logos/1-a.none"), "");
    put(&d("squares/1-a.jpg"), "square");

    let nxe = Folders::of(&start(None), false, false);
    assert_eq!((&nxe.heroes, &nxe.logos), (&d("heroes"), &d("logos")));
    assert_eq!(
        (nxe.covers, nxe.squares, nxe.look),
        (d("covers"), d("squares"), None)
    );

    let own = Folders::of(&start(Some("lumen")), true, false);
    assert_eq!(own.heroes, d("themes/lumen/heroes"));
    assert_eq!(own.covers, d("themes/lumen/covers"));
    assert_eq!(own.squares, d("themes/lumen/squares"));
    assert_eq!(read(&own.squares.join("1-a.jpg")), "square");
    assert_eq!(own.look.as_deref(), Some("lumen"));
    let mine = own.heroes.join("1-a.jpg");
    assert_eq!(read(&mine), "one");
    assert!(own.logos.join("1-a.none").is_file() && !own.heroes.join(".tmp-x").exists());

    put(&d("heroes/1-a.jpg"), "two");
    put(&d("heroes/2-b.jpg"), "new");
    Folders::of(&start(Some("lumen")), true, false);
    assert_eq!(read(&mine), "one");
    assert!(!own.heroes.join("2-b.jpg").exists());
    put(&mine, "three");
    assert_eq!(read(&d("heroes/1-a.jpg")), "two");
    // another one begins with what NXE has now, and one that draws Lutris' covers has the same as NXE
    let other = Folders::of(&start(Some("other")), false, false);
    assert_eq!(read(&other.heroes.join("1-a.jpg")), "two");
    assert_eq!(other.covers, d("covers"));
    assert_eq!(other.squares, d("themes/other/squares"));

    for n in ["1-a-m1.jpg", "1-a-m2.none", "11-b-m1.jpg"] {
        put(&own.covers.join(n), "");
    }
    forget(&own.covers, 1);
    let left: Vec<_> = std::fs::read_dir(&own.covers).unwrap().flatten().collect();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].file_name(), "11-b-m1.jpg");

    // 1.56: it shows the upright one of the game in front. What the mod said before that ("none is like the square") is asked again,
    // once; what it says from then on stays
    let note = own.covers.join("12-c-m1.none");
    let there = || (note.exists(), own.covers.join("11-b-m1.jpg").exists());
    put(&note, "");
    Folders::of(&start(Some("lumen")), true, false);
    assert_eq!(there(), (true, true));
    Folders::of(&start(Some("lumen")), true, true);
    assert_eq!(there(), (false, true));
    put(&note, "");
    Folders::of(&start(Some("lumen")), true, true);
    assert_eq!(there(), (true, true));
    // the covers of Lutris are not a theme's to change
    put(&d("covers/12-c-m1.none"), "");
    Folders::of(&start(Some("other")), false, true);
    assert!(d("covers/12-c-m1.none").exists() && !d("covers/.front").exists());
}

/// Each theme lays its pages out in its own way: the logo places of NXE are none of another theme, and the other way round.
#[test]
fn every_theme_has_logo_places_of_its_own() {
    let was = r#"
        [logo-all]
        ax = 0.5
        ay = 0.5
        size = 0.6
        x = 0.9446
        y = 0.3557
        [logos.2]
        size = 0.5
        slug = "SLUG"
        x = 0.1
        y = 0.2
    "#;
    for own in [true, false] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = games();
        l.remake();
        let slug = l.rows.borrow()[1].slug.clone();
        let nxe: toml::Table = was.replace("SLUG", &slug).parse().unwrap();
        let theirs: toml::Table = "[theme.places.logo-all]\nsize = 1.5\n[other.params]\na = \"b\""
            .parse()
            .unwrap();
        l.set.borrow_mut().extend(nxe.clone());
        l.set
            .borrow_mut()
            .insert("themes".into(), theirs.clone().into());
        // own, set, across, size
        let at = |key: &str| {
            let p = l.logo_place_of(key);
            let f = |k: &str| num(&field(&p, k));
            let on = |k: &str| field(&p, k) == b(true);
            (on("own"), on("set"), f("x"), f("size"))
        };
        let near = |a: (bool, bool, f64, f64), b: (bool, bool, f64, f64)| {
            let same = (a.0, a.1) == (b.0, b.1);
            assert!(
                same && (a.2 - b.2).abs() + (a.3 - b.3).abs() < 1e-3,
                "{own}: {a:?} {b:?}"
            );
        };
        if own {
            for key in ["", "2", "4"] {
                near(at(key), (false, false, 0.5, 1.5));
            }
        } else {
            near(at(""), (false, true, 0.9446, 0.6));
            near(at("2"), (true, true, 0.1, 0.5));
            near(at("4"), (false, true, 0.9446, 0.6));
        }
        // a new place for all, one for a game
        l.logo_set_at("", 0, 0.3, 0.4, 0.5, 0.5, 1.2);
        l.logo_set_at("4", 0, 0.6, 0.5, 0.5, 0.5, 0.8);
        near(at(""), (false, true, 0.3, 1.2));
        near(at("4"), (true, true, 0.6, 0.8));
        let f = r.settings();
        let mine = |f: &toml::Table| match own {
            true => f["themes"]["theme"]["places"].as_table().unwrap().clone(),
            false => f.clone(),
        };
        assert_eq!(mine(&f)["logo-all"]["x"].as_float(), Some(0.3));
        assert!(mine(&f)["logos"].get("4").is_some());
        if own {
            assert_eq!(
                (&f["logo-all"], &f["logos"]),
                (&nxe["logo-all"], &nxe["logos"])
            );
        } else {
            assert_eq!(f["themes"].as_table(), Some(&theirs));
        }
        // the usual ones again: nothing of them stays in the file, and what is not theirs does
        for key in ["4", "2", ""] {
            l.logo_reset(key);
            assert!(!at(key).0);
        }
        near(at(""), (false, false, 0.5, 1.0));
        let f = r.settings();
        assert_eq!(f["themes"]["other"]["params"]["a"].as_str(), Some("b"));
        if own {
            assert!(f["themes"]["theme"].get("places").is_none());
            assert_eq!(
                (&f["logo-all"], &f["logos"]),
                (&nxe["logo-all"], &nxe["logos"])
            );
        } else {
            assert!(!f.contains_key("logo-all") && !f.contains_key("logos"));
            assert_eq!(f["themes"].as_table(), Some(&theirs));
        }
    }
}

/// Home comes back from another page: the picture of the game in front is there at once. In NXE it comes up a moment later.
#[test]
fn home_has_its_picture_at_once_when_it_comes_back() {
    let img = || Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(70, 30));
    for own in [true, false] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = games();
        l.remake();
        l.channels();
        let Value::Model(all) = r.get("Channels", "list") else {
            panic!("no channels")
        };
        let ids: Vec<String> = all.iter().map(|c| text(&field(&c, "id"))).collect();
        let c = ids.iter().position(|id| id == "recent" || id == "games");
        l.select(c.unwrap_or_else(|| panic!("no games in {ids:?}")) as i64, 0);
        l.hero_look();
        let there = || r.get("Scenery", "has-art") == b(true);
        let id = l.hero.get();
        assert!(id > 0 && !there(), "{id} {ids:?} {:?}", l.value("game-art"));
        l.hero_show(id, img());
        assert!(there());
        l.go("library", "", "");
        assert!(!there());
        l.back();
        assert_eq!((l.hero.get(), there()), (id, own));
        // the picture that was up last is of another game: nothing wrong is shown on the way
        l.go("library", "", "");
        l.hero_shown.set(id + 100);
        l.back();
        assert_eq!((l.hero.get(), there()), (id, false));
    }
}

/// A game has ended: Home comes back, and what is known of the game it still rests on.
#[test]
fn home_knows_its_game_again_after_a_game() {
    let r = rig(true);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    l.channels();
    r.say("GamePage", "look", &["2"]);
    // another one is played, from its own page
    l.go("game", "4", "");
    assert_eq!(l.page_key(), "4");
    l.go("splash", "4", "");
    l.returned();
    assert_eq!((l.top().route, l.page_key()), ("home".into(), "2".into()));
}

/// What the console plays itself where the theme has a sound for it: a game that becomes a favourite, a notice that comes by itself,
/// a capture. NXE has no sound for a notice.
#[test]
fn a_favourite_a_notice_and_a_capture_are_heard() {
    let of = |theme: bool| {
        let r = rig(theme);
        let l = &r.live;
        l.quiet.set(false);
        let mut all = vec![];
        let mut heard = |what: &dyn Fn()| {
            *l.heard.borrow_mut() = None;
            what();
            let h = l.heard.borrow().as_ref().map(|h| h.0.clone());
            all.push(h.unwrap_or_default());
        };
        heard(&|| l.toast("A pad came"));
        // not with a press that was heard, not for a song, not behind a game
        heard(&|| {
            l.sound("accept");
            l.toast("Saved");
        });
        heard(&|| l.toast_as("A song", "music"));
        heard(&|| {
            l.focused.set(false);
            l.toast("Downloaded");
            l.focused.set(true);
        });
        heard(&|| l.capture_sound());
        // on, and off again
        heard(&|| l.flag_sound(Flag::Favorite, true));
        heard(&|| l.flag_sound(Flag::Favorite, false));
        heard(&|| l.flag_sound(Flag::Hidden, true));
        all.join(" ")
    };
    assert_eq!(of(true), "toast accept   capture favourite accept accept");
    assert_eq!(of(false), " accept   capture favourite accept accept");
}

/// NXE's own sounds for a key of the keyboard, a launch and a capture are what is heard at those moments. A capture by a
/// chord is heard over the game, where the console itself is silent.
#[test]
fn nxe_hears_its_own_sounds_at_their_moments() {
    let r = rig(false);
    let l = &r.live;
    l.quiet.set(false);
    *l.rows.borrow_mut() = games();
    l.remake();
    let heard = |what: &dyn Fn()| {
        *l.heard.borrow_mut() = None;
        what();
        let h = l.heard.borrow().as_ref().map(|h| h.0.clone());
        h.unwrap_or_default()
    };
    assert_eq!(heard(&|| l.press("a")), "key");
    assert_eq!(heard(&|| l.launch("2")), "launch");
    assert_eq!(l.quick_sound(true), ("capture", true));
    assert_eq!(l.quick_sound(false), ("error", false));
}

/// The console steps the tabs of the mods page itself: with the theme's sound for a tab, where it has one.
#[test]
fn another_tab_has_the_sound_of_the_theme() {
    let of = |r: Rig| {
        r.live.quiet.set(false);
        r.live.tab_sound();
        r.live.heard.borrow().as_ref().map(|h| h.0.clone()).unwrap()
    };
    let slot = "[[slot]]\nid = \"tab\"\nkind = \"sound\"\nlabel = \"A tab\"\nfallback = \"assets/accept.wav\"\n";
    assert_eq!(of(rig_with(true, slot)), "tab");
    assert_eq!(of(rig(true)), "list-click");
    assert_eq!(of(rig(false)), "list-click");
}

/// A list that closes because something was chosen in it, or a page that comes with the choice: one press, one sound. B is heard as ever, and so is the next press. NXE's
/// lists sound as they always did.
#[test]
fn a_choice_that_closes_its_list_is_heard_once() {
    let of = |theme: bool| {
        let r = rig(theme);
        let l = &r.live;
        l.quiet.set(false);
        let last = || l.heard.borrow().as_ref().map(|h| h.0.clone()).unwrap();
        let mut all = vec![];
        for (first, then) in [
            ("accept", "close"),
            ("move", "close"),
            ("close", "accept"),
            ("accept", "page-in"),
            ("move", "page-in"),
        ] {
            l.sound(first);
            l.sound(then);
            all.push(last());
        }
        l.sound("accept");
        // the next press
        l.heard.borrow_mut().as_mut().unwrap().1 -= ONE_PRESS;
        l.sound("back");
        all.push(last());
        all.join(" ")
    };
    assert_eq!(of(true), "accept close accept accept page-in back");
    assert_eq!(of(false), "close close accept page-in page-in back");
}

/// 1.57: what has a voice of its own (`voice-…`) is heard with that alone, also when its page is asked for a moment later; and the
/// page that comes with it is not heard either. The next press sounds as ever, and so does everything in NXE.
#[test]
fn a_voice_is_the_whole_sound_of_its_press() {
    let of = |theme: bool, first: &str, later: Duration| {
        let r = rig(theme);
        let l = &r.live;
        l.quiet.set(false);
        l.sound(first);
        l.heard.borrow_mut().as_mut().unwrap().1 -= later;
        let silent = l.voiced("accept");
        assert!(!l.voiced("move") && !l.voiced("error"));
        l.accept();
        l.sound("page-in");
        let last = l.heard.borrow().as_ref().map(|h| h.0.clone()).unwrap();
        (silent, last)
    };
    let soon = Duration::from_millis(230);
    let accept = |silent| (silent, "accept".to_string());
    assert_eq!(of(true, "voice-search", soon), accept(true));
    assert_eq!(of(true, "voice-search", WITH_A_PRESS), accept(false));
    assert_eq!(of(true, "move", soon), accept(false));
    assert_eq!(of(false, "voice-search", soon), (false, "page-in".into()));
    // the power page opens over the page, with no `accept` before it
    for (theme, first, silent) in [
        (true, "voice-power", true),
        (true, "move", false),
        (false, "voice-power", false),
    ] {
        let r = rig(theme);
        let l = &r.live;
        l.quiet.set(false);
        l.sound(first);
        l.heard.borrow_mut().as_mut().unwrap().1 -= soon;
        assert_eq!(l.voiced("open"), silent, "{first}");
        l.open_layer("power", "");
        assert_eq!(l.heard.borrow().as_ref().unwrap().0, "open");
        assert!(!l.voiced("open"), "the next one is heard");
    }
}

/// A row that leads to another list, and the way back out of it (`Form.up`): a theme that sounds for them itself is not talked
/// over. NXE's rows sound as they always did.
#[test]
fn a_row_that_leads_on_is_heard_once() {
    for (theme, said, heard) in [
        (true, "page-in", "page-in"),
        (true, "back", "back"),
        (true, "move", "accept"),
        (false, "page-in", "accept"),
    ] {
        let r = rig(theme);
        let l = &r.live;
        l.quiet.set(false);
        l.sound(said);
        l.form_pressed("vm:back");
        let last = l.heard.borrow().as_ref().map(|h| h.0.clone());
        assert_eq!(last.as_deref(), Some(heard), "{theme} {said}");
    }
}

/// `Library.tabs`: a library page turns through its lists without leaving its place.
#[test]
fn a_library_page_turns_its_tabs_in_place() {
    let r = rig(true);
    let l = &r.live;
    *l.rows.borrow_mut() = games();
    l.remake();
    l.go("library", "", "");
    let depth = l.stack.borrow().len();
    let ids = l.tabs.borrow().clone();
    assert_eq!(&ids[..3], ["all", "recent", "favourites"]);
    assert!(
        ids.iter()
            .all(|i| i != "hidden" && !i.starts_with("source:")),
        "{ids:?}"
    );
    let at = || {
        (
            text(&r.get("Library", "view-id")),
            num(&r.get("Library", "active-tab")) as i64,
        )
    };
    assert_eq!(at(), ("all".into(), 0));
    r.say("Library", "select-tab-id", &["recent"]);
    assert_eq!(at(), ("recent".into(), 1));
    // an id that is no tab does nothing, and neither does the one that is open
    r.say("Library", "select-tab-id", &["hidden"]);
    r.say("Library", "select-tab-id", &["recent"]);
    assert_eq!(at(), ("recent".into(), 1));
    assert_eq!(
        (text(&r.get("Nav", "route")), l.stack.borrow().len()),
        ("library".into(), depth)
    );
    // the hidden games are a page of their own: no tab is open there, and a tab leads out of their list
    l.go("hidden", "", "");
    assert_eq!(at(), ("hidden".into(), -1));
    r.say("Library", "select-tab-id", &["all"]);
    assert_eq!(at(), ("all".into(), 0));
    // it begins on all games each time it is opened, and keeps its list while the user only comes back to it
    r.say("Library", "select-tab-id", &["favourites"]);
    l.go("game", "2", "");
    l.back();
    assert_eq!(at(), ("favourites".into(), 2));
    l.go("home", "", "");
    l.go("library", "", "");
    assert_eq!(at(), ("all".into(), 0));
}

/// 1.49: an app's item says what can be done with it, and has the program's own icon where the desktop has one; NXE's say neither.
#[test]
fn an_app_of_a_theme_of_its_own_has_its_actions() {
    let apps =
        "[[channel]]\nid = \"media\"\nlabel = \"Media\"\nitems = [\"app:youtube\", \"spotify\"]\n";
    let item = |r: &Rig, id: &str| {
        let Value::Model(all) = r.get("Channels", "list") else {
            panic!("no channels")
        };
        all.iter()
            .filter_map(|c| match field(&c, "items") {
                Value::Model(items) => items.iter().find(|i| text(&field(i, "id")) == id),
                _ => None,
            })
            .next()
    };
    let ids = |v: &Value| match field(v, "actions") {
        Value::Model(a) => a.iter().map(|a| text(&field(&a, "id"))).collect::<Vec<_>>(),
        _ => vec![],
    };
    let r = rig_with(true, apps);
    r.live.channels();
    let youtube = item(&r, "app:youtube").expect("the app");
    let expected: &[&str] = match text(&field(&youtube, "state")).as_str() {
        "ready" => &["game.controllers"],
        "running" => &["game.stop"],
        _ => &[],
    };
    assert_eq!(ids(&youtube), expected);
    // the icon is this computer's: with one the face says so, without one the item is as it was
    let pictured = field(&youtube, "has-art") == b(true);
    assert_eq!(text(&field(&youtube, "face")) == "icon", pictured);
    // no song, nothing to ask of the player
    assert!(ids(&item(&r, "spotify").expect("spotify")).is_empty());

    let r = rig(false);
    r.live.channels();
    let youtube = item(&r, "app:youtube").expect("NXE has the app");
    assert!(ids(&youtube).is_empty());
    assert_ne!(text(&field(&youtube, "face")), "icon");
    assert_eq!(field(&youtube, "has-art"), b(false));
}

/// 1.49: the page of a start has the pictures of the game that starts, those that are there and those that come; NXE's page is as it was.
#[test]
fn the_page_of_a_start_has_the_pictures_of_its_game() {
    let pixels = |w: u32, h: u32| slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
    // NXE (no theme of its own) draws them too since 1.53
    for own in [true, false] {
        let r = rig(own);
        let l = &r.live;
        *l.rows.borrow_mut() = [7, 8]
            .map(|id| crate::live::unlocks::tests::game(id, 0, false, false))
            .into();
        for key in ["7", "8"] {
            let game = l.made("game", &[("key", s(key)), ("name", s("Blue"))]);
            l.values.borrow_mut().insert(key.into(), game);
        }
        // `art` and `logo` of the page: how wide each is, 0 = none
        let at = || {
            let page = r.get("Session", "splash");
            [("has-art", "art"), ("has-logo", "logo")].map(|(has, what)| match field(&page, what) {
                Value::Image(i) if field(&page, has) == b(true) => i.size().width,
                _ => 0,
            })
        };
        // the wide picture was unpacked before, the logo comes a moment later, and what comes of another game is not for this page
        l.hero_keep(7, &Image::from_rgba8(pixels(70, 30)));
        l.launch("7");
        assert_eq!(text(&field(&r.get("Session", "splash"), "key")), "7");
        assert_eq!(at(), [70, 0]);
        l.hero_said(8, Said::Picture(pixels(80, 30)));
        l.logo_said(8, Said::Picture(pixels(18, 9)));
        assert_eq!(at(), [70, 0]);
        l.logo_said(7, Said::Picture(pixels(17, 9)));
        assert_eq!(at(), [70, 17]);
        // what is said on it later leaves them alone
        l.lutris_ended("7", Some(1));
        assert_eq!(field(&r.get("Session", "splash"), "failed"), b(true));
        assert_eq!(at(), [70, 17]);

        // called off: nothing of it stays, and a picture that comes now is for nobody
        r.say("Session", "cancel-launch", &[]);
        l.hero_said(7, Said::Picture(pixels(70, 30)));
        assert_eq!(at(), [0, 0]);
    }
}

/// What a settings page tells names a place that is there: NXE's Media channel, or a row of the Home of the look that is shown.
#[test]
fn a_page_names_the_places_of_the_look_that_is_shown() {
    use crate::live::forms::items_of;
    let media =
        "[[channel]]\nid = \"media\"\nlabel = \"Media\"\nitems = [\"last\", \"page:downloads\"]";
    for (r, queue, name) in [
        (
            rig(false),
            "The queue is on the Media channel, under Downloads.",
            "Stands at the top right of the dashboard.",
        ),
        (
            rig(true),
            "The queue is on the page Downloads.",
            "What the console calls you.",
        ),
        (
            rig_with(true, media),
            "The queue is under Media, Downloads.",
            "What the console calls you.",
        ),
    ] {
        r.live.form_set_page_id("downloads");
        assert_eq!(text(&r.live.get("Forms", "facts-foot")), queue);
        r.live.form_set_page_id("profile");
        let rows = items_of(&field(&r.live.get("Forms", "current"), "rows"));
        let own = rows.iter().find(|v| text(&field(v, "id")) == "name");
        assert_eq!(text(&field(own.unwrap(), "help")), name);
        assert_eq!(text(&r.live.get("Forms", "facts-foot")), "");
    }
}

/// 1.49: `hidden` in a row of Home is the way to the hidden games while there is one; `page:hidden` stands there always. 1.54: what
/// is said after hiding a game names the settings page, which every look has.
#[test]
fn a_hidden_game_is_found_again_in_every_look() {
    let row = |items: &str| {
        format!("[[channel]]\nid = \"way\"\nlabel = \"Welcome\"\nitems = [\"themes\", {items}]")
    };
    let words = "Alpha hidden. Find it in Settings, under Hidden games.";
    for (items, none, one) in [
        ("\"hidden\"", "themes | ", "themes page:hidden | "),
        (
            "\"page:hidden\"",
            "themes page:hidden | ",
            "themes page:hidden | ",
        ),
        ("\"tip:one\"", "themes tip:one | ", "themes tip:one | "),
    ] {
        let r = rig_with(true, &row(items));
        let l = &r.live;
        let shows = |hidden: bool, want: &str| {
            let mut g = games();
            g[0].hidden = hidden;
            *l.rows.borrow_mut() = g;
            l.remake();
            l.channels();
            assert_eq!(row_of(&r, "way"), want, "{items}");
        };
        shows(false, none);
        shows(true, one);
        assert_eq!(l.hidden_words("Alpha"), words, "{items}");
    }
    assert_eq!(rig(false).live.hidden_words("Alpha"), words);
}

/// A card the user has taken out of its row is not where a notice sends them.
#[test]
fn a_card_that_was_taken_out_is_not_named() {
    let row = "[[channel]]\nid = \"way\"\nlabel = \"Welcome\"\narrange = true\nitems = [\"themes\", \"page:downloads\", \"hidden\"]";
    let r = rig_with(true, row);
    let l = &r.live;
    let mut g = games();
    g[0].hidden = true;
    *l.rows.borrow_mut() = g;
    l.remake();
    l.channels();
    let there = "The queue is under Welcome, Downloads.";
    assert_eq!(l.queue_where(), there);
    l.channel_leave_out("way", "page:hidden");
    l.channel_leave_out("way", "page:downloads");
    assert_eq!(row_of(&r, "way"), "themes | page:downloads page:hidden");
    assert_eq!(l.queue_where(), "The queue is on the page Downloads.");
    l.channel_put_back("way");
    assert_eq!(l.queue_where(), there);
}

#[test]
fn a_chosen_options_times_stand_in_for_the_themes() {
    let r = rig(false);
    let ms = |p: &str| r.get("Motion", p);
    let both = || (ms("page-ms"), ms("leave-ms"));
    let n = |a: f64, b: f64| (Value::Number(a), Value::Number(b));
    assert_eq!(both(), n(500.0, 250.0));
    r.say("Params", "set", &["page-turns", "original"]);
    assert_eq!(both(), n(1500.0, 750.0));
    assert_eq!(
        ms("panel-ms"),
        Value::Number(333.0),
        "not named by the option"
    );
    r.say("Params", "set", &["page-turns", "quick"]);
    assert_eq!(both(), n(500.0, 250.0));
}
