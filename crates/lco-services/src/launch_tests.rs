use super::*;
use serde_json::json;

fn raw(l: &[(&str, &str)]) -> BTreeMap<String, Json> {
    l.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()
}
fn none() -> BTreeMap<String, String> {
    BTreeMap::new()
}
fn above(l: &[(&str, &str)]) -> BTreeMap<String, InheritedValue> {
    l.iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                InheritedValue {
                    value: json!(v),
                    source: "system".into(),
                },
            )
        })
        .collect()
}
fn at<'a>(l: &'a mut [Var], name: &str) -> &'a mut Var {
    l.iter_mut().find(|v| v.name == name).unwrap()
}

#[test]
fn what_is_untouched_stays_untouched() {
    let mut r = raw(&[("A", "1"), ("B", ""), ("DXVK_HUD", "1"), ("T", "fps")]);
    r.insert("N".into(), json!(1));
    let l = vars(&r, &above(&[("B", "x"), ("C", "0")]), &none());
    let got: Vec<_> = l
        .iter()
        .map(|v| (v.name.as_str(), v.switch, v.on(), v.value.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("A", true, true, "1"),
            ("B", false, false, ""),
            ("C", true, false, "0"),
            ("DXVK_HUD", false, true, "1"),
            ("N", true, true, "1"),
            ("T", false, true, "fps"),
        ]
    );
    assert_eq!(env_now(&l, &r), None, "a number stays a number");
}
#[test]
fn a_switch_writes_one_or_zero() {
    let r = raw(&[("A", "1"), ("B", "2")]);
    let mut l = vars(&r, &above(&[]), &none());
    at(&mut l, "A").flip(false);
    assert_eq!(env_now(&l, &r), Some(raw(&[("A", "0"), ("B", "2")])));
    at(&mut l, "A").flip(true);
    assert_eq!(env_now(&l, &r), None, "back as it was");
}
#[test]
fn a_switch_over_one_from_above() {
    // global sets 1: the game switches it off, its file gets 0
    let r = raw(&[]);
    let mut l = vars(&r, &above(&[("C", "1")]), &none());
    assert!(l[0].on() && l[0].from_above());
    at(&mut l, "C").flip(false);
    assert_eq!(env_now(&l, &r), Some(raw(&[("C", "0")])));
    // and on again: as it is above, the file needs nothing
    at(&mut l, "C").flip(true);
    assert_eq!(env_now(&l, &r), None);
    // the file has 0 over the 1 above: on is the one above, so the file loses it
    let r = raw(&[("C", "0")]);
    let mut l = vars(&r, &above(&[("C", "1")]), &none());
    at(&mut l, "C").flip(true);
    assert!(l[0].goes());
    assert_eq!(env_now(&l, &r), Some(raw(&[])));
}
#[test]
fn a_value_is_typed() {
    let r = raw(&[("DXVK_HUD", "fps")]);
    let mut l = vars(&r, &above(&[("WINEDEBUG", "-all")]), &none());
    at(&mut l, "DXVK_HUD").value = "fps,gpuload".into();
    at(&mut l, "WINEDEBUG").value = "+seh".into();
    assert_eq!(
        env_now(&l, &r),
        Some(raw(&[("DXVK_HUD", "fps,gpuload"), ("WINEDEBUG", "+seh")]))
    );
}
#[test]
fn emptied_goes_or_takes_the_one_above() {
    let r = raw(&[("A", "x"), ("B", "y")]);
    let mut l = vars(&r, &above(&[("B", "z")]), &none());
    var_put(&mut l, "A", None);
    var_put(&mut l, "B", Some("z"));
    assert!(l.iter().all(Var::goes));
    assert_eq!(env_now(&l, &r), Some(raw(&[])));
    var_back(&mut l, "A");
    assert_eq!(env_now(&l, &r), Some(raw(&[("A", "x")])));
}
#[test]
fn what_is_typed_must_be_a_variable() {
    let l = vars(&raw(&[("A", "1")]), &above(&[]), &none());
    assert_eq!(new_var(" X=a=b ", &l), Ok(("X".into(), "a=b".into())));
    assert_eq!(
        new_var("PROTON_LOG", &l),
        Ok(("PROTON_LOG".into(), "1".into()))
    );
    for t in ["", "=1", "X=", "X Y=1", "A=2", "A"] {
        assert!(new_var(t, &l).is_err(), "{t}");
    }
    assert!(Var::new("PROTON_LOG", "1").switch);
    assert!(!Var::new("DXVK_HUD", "1").switch);
    assert!(!Var::new("X", "fps").switch);
}
#[test]
fn text_like_names() {
    for n in [
        "DXVK_HUD",
        "MANGOHUD_CONFIG",
        "VKD3D_FEATURE_LEVEL",
        "DXVK_FRAME_RATE",
        "X_PATH",
    ] {
        assert!(text_like(n), "{n}");
    }
    for n in [
        "PROTON_LOG",
        "PROTON_ENABLE_NVAPI",
        "DXVK_ASYNC",
        "WINE_DEBUG_X",
    ] {
        assert!(!text_like(n), "{n}");
    }
}
#[test]
fn wine_s_own_value_is_noted() {
    let mut over = none();
    over.insert("A".into(), "".into());
    let l = vars(&raw(&[("A", "1")]), &above(&[]), &over);
    assert_eq!(l[0].over.as_deref(), Some(""));
}
#[test]
fn the_help_is_plain() {
    assert_eq!(plain("a <b>big</b> &lt;one&gt;"), "a big <one>");
}
#[test]
fn the_dlss_switch_adds_the_variable_and_takes_it_away() {
    let r = raw(&[("B", "2")]);
    let mut l = vars(&r, &above(&[]), &none());
    assert!(!dlss_up(&l));
    dlss_up_set(&mut l, true);
    assert!(dlss_up(&l));
    assert_eq!(env_now(&l, &r), Some(raw(&[("B", "2"), (DLSS_UP, "1")])));
    // new here and off again: nothing is left of it
    dlss_up_set(&mut l, false);
    assert_eq!(env_now(&l, &r), None);
    assert!(l.iter().all(|v| v.name != DLSS_UP));
}
#[test]
fn an_own_dlss_version_is_kept_through_the_switch() {
    let r = raw(&[(DLSS_UP, "310.2")]);
    let mut l = vars(&r, &above(&[]), &none());
    assert!(dlss_up(&l));
    dlss_up_set(&mut l, false);
    assert_eq!(env_now(&l, &r), Some(raw(&[])));
    dlss_up_set(&mut l, true);
    assert_eq!(env_now(&l, &r), None);
    // "0" is off
    let r = raw(&[(DLSS_UP, "0")]);
    let mut l = vars(&r, &above(&[]), &none());
    assert!(!dlss_up(&l));
    dlss_up_set(&mut l, true);
    assert_eq!(env_now(&l, &r), Some(raw(&[(DLSS_UP, "1")])));
}
#[test]
fn a_dlss_model_sets_both_variables() {
    let r = raw(&[]);
    let mut l = vars(&r, &above(&[]), &none());
    assert_eq!(dlss_model(&l), Ok(0));
    let k = DLSS_MODELS
        .iter()
        .position(|m| m.0 == "render_preset_k")
        .unwrap();
    dlss_model_set(&mut l, k);
    assert_eq!(dlss_model(&l), Ok(k));
    assert_eq!(
        env_now(&l, &r),
        Some(raw(&[
            (DLSS_OVERRIDE, "on"),
            (DLSS_MODEL, "render_preset_k")
        ]))
    );
    // as the game has it: both go
    dlss_model_set(&mut l, 0);
    assert_eq!(env_now(&l, &r), None);
    assert!(l.is_empty());
    dlss_model_set(&mut l, 99);
    assert!(l.is_empty());
}
#[test]
fn a_dlss_model_from_the_file_is_read_back() {
    let r = raw(&[(DLSS_OVERRIDE, "On"), (DLSS_MODEL, "RENDER_PRESET_L")]);
    let l = vars(&r, &above(&[]), &none());
    assert_eq!(
        dlss_model(&l).map(|i| DLSS_MODELS[i].0),
        Ok("render_preset_l")
    );
    let r = raw(&[(DLSS_OVERRIDE, "on"), (DLSS_MODEL, "render_preset_c")]);
    assert_eq!(
        dlss_model(&vars(&r, &above(&[]), &none())),
        Err("render_preset_c".into())
    );
    let r = raw(&[(DLSS_MODEL, "render_preset_k")]);
    assert_eq!(dlss_model(&vars(&r, &above(&[]), &none())), Ok(0));
    let r = raw(&[(DLSS_OVERRIDE, "on"), (DLSS_MODEL, "render_preset_k")]);
    let mut l = vars(&r, &above(&[]), &none());
    dlss_model_set(&mut l, 0);
    assert_eq!(env_now(&l, &r), Some(raw(&[])));
    var_back(&mut l, DLSS_OVERRIDE);
    var_back(&mut l, DLSS_MODEL);
    assert_eq!(env_now(&l, &r), None);
}
#[test]
fn a_dlss_variable_set_above_is_emptied_not_removed() {
    let r = raw(&[]);
    let mut l = vars(&r, &above(&[(DLSS_UP, "1")]), &none());
    assert!(dlss_up(&l));
    dlss_up_set(&mut l, false);
    assert_eq!(env_now(&l, &r), Some(raw(&[(DLSS_UP, "")])));
}

fn schema(runner: &str, global: bool) -> Schema {
    let opt = |section: &str, key: &str, group: &str, kind: &str| {
        json!({"key": key, "section": section, "type": kind, "label": key, "group": group,
               "value": null, "available": true, "visible": true})
    };
    let mut options = vec![
        opt("game", "exe", "", "file"),
        opt("game", "args", "", "string"),
        opt("game", "working_dir", "", "directory_chooser"),
        opt("game", "prefix", "", "directory_chooser"),
        opt("runner", "version", "", "choice"),
        opt("runner", "dxvk", "Graphics", "bool"),
        opt("runner", "Desktop", "Virtual Desktop", "bool"),
        opt("runner", "dpi", "DPI", "range"),
        opt("system", "gamemode", "Lutris", "bool"),
        opt("system", "gamescope", "Gamescope", "bool"),
        opt("system", "disable_compositor", "Game execution", "bool"),
        opt("system", "prelaunch_command", "Game execution", "file"),
        opt("system", "prelaunch_wait", "Game execution", "bool"),
        opt("system", "postexit_command", "Game execution", "file"),
        opt("system", "prefix_command", "Game execution", "string"),
        opt("system", "killswitch", "", "string"),
        opt("system", "env", "Game execution", "mapping"),
        opt("system", "x", "Odd", "mapping"),
    ];
    if global {
        options.retain(|o| o["section"] != "game");
    }
    serde_json::from_value(json!({
        "lutris_id": 1, "name": "x", "runner": runner, "configpath": "x",
        "file": {"path": "x", "sha256": "", "mtime": 0},
        "options": options, "helper_version": "1", "lutris_version": "0.5.22", "tested": true
    }))
    .unwrap()
}
/// A write of the global options is under way: what is changed meanwhile goes to the fresh copy.
#[test]
fn edits_made_while_a_write_runs_are_carried() {
    let mut g = Open::new(GLOBAL, 0, GLOBAL.into(), schema("wine", true), "");
    g.set("lo:runner.dxvk", Some(json!(true)));
    g.vars.push(Var::new("A", "1"));
    let sent = Sent::of(&g);
    let (o, v) = g.since(&sent);
    assert!(
        o.is_empty() && v.is_empty(),
        "nothing since the write began"
    );
    // meanwhile: one more option, one option back as the file has it, a variable changed, one added,
    // one removed
    g.set("lo:system.gamemode", Some(json!(true)));
    g.set("lo:runner.dxvk", None);
    at(&mut g.vars, "A").value = "2".into();
    g.vars.push(Var::new("B", "x"));
    g.vars.retain(|v| v.name != "A" || true);
    let mut fresh = Open::new(GLOBAL, 0, GLOBAL.into(), schema("wine", true), "");
    fresh.carry(&g, &sent);
    let (m, _) = fresh.asked();
    assert_eq!(m["system"]["gamemode"], json!(true));
    assert!(
        m.get("runner").is_none_or(|s| !s.contains_key("dxvk")),
        "back to the file's value: nothing to write"
    );
    let vars: Vec<(String, String)> = fresh
        .vars
        .iter()
        .map(|v| (v.name.clone(), v.value.clone()))
        .collect();
    assert_eq!(
        vars,
        [
            ("A".to_string(), "2".to_string()),
            ("B".to_string(), "x".to_string())
        ]
    );
    assert!(fresh.dirty());
    // a variable removed while the write ran is removed from the fresh copy as well
    let sent = Sent::of(&g);
    g.vars.retain(|v| v.name != "B");
    let mut fresh = Open::new(GLOBAL, 0, GLOBAL.into(), schema("wine", true), "");
    fresh.vars.push(Var::new("B", "x"));
    fresh.carry(&g, &sent);
    assert_eq!(
        at(&mut fresh.vars, "B").value,
        "",
        "emptied: it goes when written"
    );
    // a failed write holds nothing: everything is carried
    let empty = Sent::default();
    let (o, v) = g.since(&empty);
    assert_eq!(o.len(), 1, "gamemode; dxvk is as the file has it");
    assert_eq!(v.len(), 1, "A");
}
/// a game's options as the helper would give a Steam game: a runner `args` option too
fn steam_game() -> Open {
    let mut o = Open::new("1", 1, "g".into(), schema("steam", false), "");
    let x = json!({"key": "args", "section": "runner", "type": "string", "label": "args",
        "group": "", "value": null, "available": true, "visible": true});
    o.schema.options.push(serde_json::from_value(x).unwrap());
    o
}
fn keys_of(o: &Open, p: &str) -> Vec<String> {
    o.page_options(p)
        .iter()
        .map(|x| format!("{}.{}", x.section, x.key))
        .collect()
}
#[test]
fn the_pages_follow_lutris_groups() {
    let o = Open::new("1", 1, "g".into(), schema("wine", false), "");
    let ids: Vec<String> = o.pages().into_iter().map(|p| p.0).collect();
    assert_eq!(
        ids,
        [
            "wine",
            "env",
            "sys:Game execution",
            "sys:Other",
            "dlss",
            "presentmon",
            "misc"
        ],
        "a game's pages are the global ones"
    );
    let keys =
        |p: &str| -> Vec<String> { o.page_options(p).iter().map(|x| x.key.clone()).collect() };
    assert_eq!(
        keys("launch"),
        Vec::<String>::new(),
        "no Launch page any more"
    );
    assert_eq!(keys("wine"), ["version"]);
    assert_eq!(keys("wine-desk"), ["Desktop", "dpi"]);
    assert_eq!(keys("sys:Other"), ["killswitch"]);
    let g = Open::new(GLOBAL, 0, GLOBAL.into(), schema("wine", true), "");
    let ids: Vec<String> = g.pages().into_iter().map(|p| p.0).collect();
    assert_eq!(
        ids,
        [
            "wine",
            "env",
            "sys:Game execution",
            "sys:Other",
            "dlss",
            "presentmon",
            "misc"
        ]
    );
    let misc: Vec<String> = g
        .page_options("misc")
        .iter()
        .map(|x| x.key.clone())
        .collect();
    assert_eq!(misc, ["dxvk", "Desktop", "dpi", "gamemode", "gamescope"]);
    let parts: Vec<String> = g.misc().into_iter().map(|p| p.0).collect();
    assert_eq!(
        parts,
        ["Wine graphics", "Virtual desktop", "Lutris", "Gamescope"]
    );
    let mine: Vec<String> = o.misc().into_iter().map(|p| p.0).collect();
    assert_eq!(
        mine, parts,
        "a game's Miscellaneous page has the same parts"
    );
    assert_eq!(
        keys("misc"),
        ["dxvk", "Desktop", "dpi", "gamemode", "gamescope"]
    );
    let o = Open::new("1", 1, "g".into(), schema("linux", false), "");
    let ids: Vec<String> = o.pages().into_iter().map(|p| p.0).collect();
    assert_eq!(
        ids,
        [
            "runner",
            "env",
            "sys:Game execution",
            "sys:Other",
            "presentmon",
            "misc"
        ]
    );
    let parts: Vec<String> = o.misc().into_iter().map(|p| p.0).collect();
    assert_eq!(parts, ["Lutris", "Gamescope"], "no Wine parts");
}
#[test]
fn a_game_has_the_page_ids_of_the_global_options() {
    for runner in ["wine", "linux", "steam"] {
        let a = Open::new("1", 1, "g".into(), schema(runner, false), "");
        let b = Open::new(GLOBAL, 0, GLOBAL.into(), schema(runner, true), "");
        let ids = |o: &Open| -> Vec<String> { o.pages().into_iter().map(|p| p.0).collect() };
        assert_eq!(ids(&a), ids(&b), "{runner}");
        assert!(!ids(&a).iter().any(|i| i == "launch"), "{runner}");
    }
}
#[test]
fn the_games_own_options_top_game_execution_and_stand_nowhere_else() {
    let o = Open::new("1", 1, "g".into(), schema("wine", false), "");
    assert_eq!(
        keys_of(&o, "sys:Game execution"),
        [
            "game.exe",
            "game.args",
            "game.working_dir",
            "system.prefix_command",
            "system.prelaunch_command",
            "system.prelaunch_wait",
            "system.postexit_command",
            "game.prefix",
            "system.disable_compositor",
        ],
        "the old Launch page in its order, then the rest of the group"
    );
    // nothing twice on any page of the game
    for o in [&o, &steam_game()] {
        let mut all: Vec<String> = vec![];
        for p in o.pages() {
            if !matches!(p.0.as_str(), "dlss" | "env" | "presentmon" | "misc") {
                all.extend(keys_of(o, &p.0));
            }
        }
        all.extend(keys_of(o, "misc"));
        let mut seen = all.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), all.len(), "twice: {all:?}");
        // and everything the old Launch page held is still on some page
        for k in [
            "game.exe",
            "game.args",
            "game.working_dir",
            "system.prefix_command",
            "system.prelaunch_command",
            "system.prelaunch_wait",
            "system.postexit_command",
            "game.prefix",
        ] {
            assert!(all.iter().any(|x| x == k), "{k} is lost");
        }
    }
    // the global options' Game execution page is the group alone
    let g = Open::new(GLOBAL, 0, GLOBAL.into(), schema("wine", true), "");
    assert_eq!(
        keys_of(&g, "sys:Game execution"),
        [
            "system.disable_compositor",
            "system.prelaunch_command",
            "system.prelaunch_wait",
            "system.postexit_command",
            "system.prefix_command"
        ]
    );
}
#[test]
fn a_steam_games_runner_args_are_on_game_execution() {
    let o = steam_game();
    let ex = keys_of(&o, "sys:Game execution");
    assert!(ex.iter().any(|k| k == "runner.args"), "{ex:?}");
    let at = |k: &str| ex.iter().position(|x| x == k).unwrap();
    assert!(at("system.prefix_command") < at("runner.args"));
    assert!(at("runner.args") < at("system.prelaunch_command"));
    assert!(!keys_of(&o, "runner").iter().any(|k| k == "runner.args"));
    // a Linux game's schema may carry a runner option of that name: the Runner page keeps it
    let mut l = Open::new("1", 1, "g".into(), schema("linux", false), "");
    let x = json!({"key": "args", "section": "runner", "type": "string", "label": "args",
        "group": "", "value": null, "available": true, "visible": true});
    l.schema.options.push(serde_json::from_value(x).unwrap());
    assert!(keys_of(&l, "runner").iter().any(|k| k == "runner.args"));
    assert!(
        !keys_of(&l, "sys:Game execution")
            .iter()
            .any(|k| k == "runner.args")
    );
}
#[test]
fn a_games_edits_during_a_write_are_carried_like_the_global_ones() {
    // only the carrying is covered here (Sent/Open::carry are key-agnostic); the 400 ms timer, flush and the
    // running-game refusal need a Live and are covered by the pictures and the live helper run.
    // one code path: the edits made while a write runs are carried to the fresh copy, for a game too
    let mut g = Open::new("1", 1, "g".into(), schema("wine", false), "");
    g.set("lo:game.args", Some(json!("-a")));
    let sent = Sent::of(&g);
    g.set("lo:game.args", Some(json!("-a -b")));
    let mut fresh = Open::new("1", 1, "g".into(), schema("wine", false), "");
    fresh.carry(&g, &sent);
    assert!(fresh.dirty());
    assert_eq!(fresh.asked().0["game"]["args"], json!("-a -b"));
    assert!(!g.global());
}

/// What a list shows and what is saved: the label is read, the value goes to the file, of its own type (the helper refuses "2"
/// where Lutris offers 2).
#[test]
fn a_choice_shows_its_label_and_saves_its_value() {
    let of = |choices: Json| -> OptionInfo {
        serde_json::from_value(json!({"key": "k", "section": "system", "choices": choices}))
            .unwrap()
    };
    let o = of(json!([
        {"label": "Keep current", "value": "off"},
        {"label": "Two", "value": 2},
        {"label": "None", "value": null},
    ]));
    let shown = choices_of(&o);
    let shown: Vec<(&str, &str)> = shown.iter().map(|c| (c.0.as_str(), c.1.as_str())).collect();
    assert_eq!(shown, [("off", "Keep current"), ("2", "Two"), ("", "None")]);
    let saved: Vec<Option<Json>> = (0..4).map(|i| choice_value(&o, i)).collect();
    assert_eq!(
        saved,
        [Some(json!("off")), Some(json!(2)), Some(Json::Null), None]
    );
    let none = of(Json::Null);
    assert!(choices_of(&none).is_empty() && choice_value(&none, 0).is_none());
}
