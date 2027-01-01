//! Tests against the real contract file and the interpreter: the mirrors match `api.slint`, the
//! golden theme compiles and runs against a populated `ApiHost`, every property is filled, every
//! callback reaches the app.

use super::events::{ApiEvent, CALLBACKS, PURE_CALLBACKS, SIGNATURES};
use super::host::{ApiHost, Sink};
use super::mirror;
use super::mock::{self, Case};
use super::value::Kind;
use slint_interpreter::{Compiler, ComponentDefinition, ComponentInstance, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub fn themes_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes")
}

pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    let mut f = Box::pin(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

/// Compile a theme file with the shipped `lco` library path. Panics with every diagnostic on error.
pub fn compile(file: &Path) -> ComponentDefinition {
    let mut c = Compiler::default();
    c.set_library_paths(
        [("lco".to_string(), themes_dir().join("lco"))]
            .into_iter()
            .collect(),
    );
    let r = block_on(c.build_from_path(file));
    let errors: Vec<String> = r
        .diagnostics()
        .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
        .map(|d| d.to_string())
        .collect();
    assert!(
        errors.is_empty(),
        "{} did not compile:\n{}",
        file.display(),
        errors.join("\n")
    );
    r.component("Theme")
        .unwrap_or_else(|| panic!("{} has no Theme component", file.display()))
}

pub fn instantiate(file: &Path) -> (ComponentInstance, ComponentDefinition) {
    thread_local! { static INIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if !INIT.with(|i| i.replace(true)) {
        crate::testing::init_platform();
    }
    let def = compile(file);
    let inst = def.create().expect("create");
    (inst, def)
}

fn parse_api_structs() -> BTreeMap<String, Vec<(String, String)>> {
    let src = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    let mut out = BTreeMap::new();
    let mut cur: Option<(String, Vec<(String, String)>)> = None;
    for line in src.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("export struct ") {
            cur = Some((rest.trim_end_matches('{').trim().to_string(), vec![]));
        } else if l == "}" {
            if let Some((n, f)) = cur.take() {
                out.insert(n, f);
            }
        } else if let Some((_, f)) = cur.as_mut()
            && !l.starts_with("//")
            && let Some((name, ty)) = l.trim_end_matches(',').split_once(':')
        {
            f.push((name.trim().to_string(), ty.trim().to_string()));
        }
    }
    out
}

/// `(struct, field, type)` of every numeric field whose doc comment names -1 as a value.
fn documented_sentinels() -> Vec<(String, String, String)> {
    let src = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut doc = String::new();
    for line in src.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("export struct ") {
            cur = Some(rest.trim_end_matches('{').trim().to_string());
            doc.clear();
        } else if l == "}" {
            cur = None;
        } else if let Some(c) = &cur {
            if let Some(d) = l.strip_prefix("///") {
                doc.push_str(d);
                doc.push(' ');
            } else if let Some((name, ty)) = l.trim_end_matches(',').split_once(':') {
                let ty = ty.trim();
                if (ty == "int" || ty == "float") && doc.contains("-1") {
                    out.push((c.clone(), name.trim().to_string(), ty.to_string()));
                }
                doc.clear();
            }
        }
    }
    out
}

#[test]
fn sentinel_defaults_match_api_slint() {
    // every numeric struct field whose api.slint comment says "-1" (unknown, none) must be -1
    // in a default-built mirror, so `..Default::default()` never invents a 0% bar or index 0
    let want = documented_sentinels();
    assert!(want.len() >= 8, "parsed only {want:?}");
    let defaults: BTreeMap<&str, Value> = mirror::all_defaults().into_iter().collect();
    let mut problems = Vec::new();
    for (st, field, ty) in &want {
        let Some(Value::Struct(s)) = defaults.get(st.as_str()) else {
            problems.push(format!("no default for {st}"));
            continue;
        };
        let v = s.get_field(field).cloned();
        let ok = match (ty.as_str(), v) {
            ("int", Some(Value::Number(n))) => n == -1.0,
            ("float", Some(Value::Number(n))) => n == -1.0,
            _ => false,
        };
        if !ok {
            problems.push(format!("{st}.{field} must default to -1"));
        }
    }
    // the other direction: a field that defaults to -1 must be documented as such, so a comment
    // that is rewritten (or a new sentinel nobody wrote down) cannot drop out silently
    let documented: BTreeSet<(String, String)> = want
        .iter()
        .map(|(s, f, _)| (s.clone(), f.clone()))
        .collect();
    for (st, v) in &defaults {
        let Value::Struct(sv) = v else { continue };
        for (field, fv) in sv.iter() {
            if let Value::Number(n) = fv
                && *n == -1.0
                && !documented.contains(&(st.to_string(), field.to_string()))
            {
                problems.push(format!(
                    "{st}.{field} defaults to -1 but api.slint does not say \"-1\" in its comment"
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    // and a default Game / DialogSpec carries the sentinels the themes rely on
    let d = mirror::DialogSpec::default();
    assert_eq!((d.danger_index, d.progress), (-1, -1.0));
}

fn kind_of(ty: &str) -> Kind {
    match ty {
        "string" => Kind::String,
        "int" => Kind::Int,
        "float" => Kind::Float,
        "bool" => Kind::Bool,
        "color" => Kind::Color,
        "image" => Kind::Image,
        t if t.starts_with('[') => Kind::List(Box::leak(Box::new(kind_of(
            t.trim_start_matches('[').trim_end_matches(']').trim(),
        )))),
        t => Kind::Struct(Box::leak(t.to_string().into_boxed_str())),
    }
}

/// `(global, name)` of every `out property` of api.slint: the theme computes it, so no host sets it (`Lco.px`, the ready
/// durations of `Motion`).
fn out_properties() -> BTreeSet<(String, String)> {
    let src = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    let mut global = None;
    let mut out = BTreeSet::new();
    for line in src.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("export global ") {
            global = Some(rest.trim_end_matches('{').trim().to_string());
        } else if line == "}" {
            global = None;
        } else if let (Some(g), Some(rest)) = (&global, l.strip_prefix("out property ")) {
            let name = rest.split_once(':').map_or(rest, |x| x.0);
            // `out property <T> name;` (no default) ends in the semicolon
            let name = name.rsplit_once('>').map_or(name, |x| x.1).trim();
            let name = name.trim_end_matches(';').trim();
            out.insert((g.clone(), name.to_string()));
        }
    }
    out
}

#[test]
fn mirrors_match_api_slint() {
    let slint = parse_api_structs();
    assert!(slint.len() >= 34, "parsed only {} structs", slint.len());
    let mirrors: BTreeMap<&str, &[(&str, Kind)]> = mirror::ALL.iter().copied().collect();
    let mut problems = Vec::new();
    for (name, fields) in &slint {
        let Some(m) = mirrors.get(name.as_str()) else {
            problems.push(format!("struct {name} has no Rust mirror"));
            continue;
        };
        let want: Vec<(&str, Kind)> = fields
            .iter()
            .map(|(n, t)| (n.as_str(), kind_of(t)))
            .collect();
        if want.as_slice() != *m {
            problems.push(format!(
                "struct {name}: api.slint has {want:?}, the mirror has {m:?}"
            ));
        }
    }
    for n in mirrors.keys() {
        if !slint.contains_key(*n) {
            problems.push(format!("mirror {n} is not in api.slint"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn golden() -> PathBuf {
    themes_dir().join("_golden-api1/theme.slint")
}

fn norm(s: &str) -> String {
    s.replace('_', "-")
}

#[test]
fn golden_theme_compiles_and_exports_every_global() {
    let (_, def) = instantiate(&golden());
    let globals: BTreeSet<String> = def.globals().map(|g| norm(&g)).collect();
    for g in [
        "Lco",
        "Motion",
        "Params",
        "ThemeStore",
        "Nav",
        "Library",
        "Session",
        "Search",
        "TextEntry",
        "Actions",
        "Dialog",
        "Picker",
        "Toasts",
        "Forms",
        "Themes",
        "Extensions",
        "Input",
        "System",
        "Video",
        "Panels",
        "Achievements",
        "Stats",
        "Reader",
        "Attract",
        "Online",
        "Artwork",
        "LogoPlaces",
        "Decks",
        "Saves",
        "Music",
        "Intro",
        "Intros",
        "Pads",
        "Frames",
        "Modes",
        "PadTest",
        "GuidePages",
        "Calibration",
        "GamePage",
        "Scenery",
        "WideCovers",
        "LogoEditor",
        "Blanks",
        "GuideMenu",
        "Downloads",
        "Captures",
        "Gallery",
        "Nexus",
        "ModList",
        "ModsMenu",
        "Backups",
        "Friends",
        "Updates",
    ] {
        assert!(globals.contains(g), "global {g} missing from {globals:?}");
    }
}

/// every callback of every global in the real contract, as (global, name)
fn contract_callbacks(def: &ComponentDefinition) -> BTreeSet<(String, String)> {
    let mut s = BTreeSet::new();
    for g in def.globals() {
        for c in def.global_callbacks(&g).unwrap() {
            s.insert((g.clone(), norm(&c)));
        }
    }
    s
}

#[test]
fn every_callback_of_api_slint_is_covered() {
    let (_, def) = instantiate(&golden());
    let have: BTreeSet<(String, String)> = CALLBACKS
        .iter()
        .chain(PURE_CALLBACKS)
        .map(|(g, c)| (g.to_string(), c.to_string()))
        .collect();
    let want = contract_callbacks(&def);
    let missing: Vec<_> = want.difference(&have).collect();
    let extra: Vec<_> = have.difference(&want).collect();
    assert!(
        missing.is_empty(),
        "callbacks in api.slint with no event: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "events for callbacks that do not exist: {extra:?}"
    );
}

#[test]
fn push_fills_every_property_of_every_global() {
    let (inst, def) = instantiate(&golden());
    let (st, nav, te) = mock::state(Case::Normal, 42);
    let mut h = ApiHost::new();
    h.attach(Rc::new(inst));
    st.push(&mut h, &nav, &te);
    let errs = h.take_errors();
    assert!(errs.is_empty(), "{errs:#?}");
    // theme-owned in-out property
    let theme_owned: BTreeSet<(&str, &str)> = [("Nav", "zone")].into();
    let outs = out_properties();
    let mut missing = Vec::new();
    for g in def.globals() {
        for (p, _) in def.global_properties(&g).unwrap() {
            let (gn, pn) = (g.clone(), norm(&p));
            // functions and callbacks are not properties; Motion.dur is a function
            if theme_owned.contains(&(gn.as_str(), pn.as_str())) {
                continue;
            }
            // Tokens: a host sets what theme.toml's [tokens] names and the rest keeps api.slint's defaults, so the
            // test below this one checks the names instead; out properties are the theme's own
            if gn == "Tokens" || outs.contains(&(gn.clone(), pn.clone())) {
                continue;
            }
            if !h.touched().contains(&(gn.clone(), pn.clone())) {
                missing.push(format!("{gn}.{pn}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "properties the fillers never set: {missing:?}"
    );
}

#[test]
fn every_token_the_console_pushes_is_a_token_of_the_contract() {
    let (inst, def) = instantiate(&golden());
    let (st, nav, te) = mock::state(Case::Normal, 42);
    assert!(!st.style.tokens.is_empty(), "the mock has no [tokens]");
    let mut h = ApiHost::new();
    h.attach(Rc::new(inst));
    st.push(&mut h, &nav, &te);
    assert!(h.take_errors().is_empty());
    let known: BTreeSet<String> = def
        .global_properties("Tokens")
        .unwrap()
        .map(|(p, _)| norm(&p))
        .collect();
    for (_, k) in h.touched().iter().filter(|(g, _)| g == "Tokens") {
        assert!(known.contains(k), "Tokens.{k} is not in api.slint");
    }
    // the values arrive: a colour, a size times Lco.px (12 at 1080 high), a weight, the family behind slot:face
    assert!(matches!(
        h.get("Tokens", "background"),
        Some(Value::Brush(_))
    ));
    assert_eq!(h.get("Tokens", "radius"), Some(Value::Number(12.0)));
    assert_eq!(h.get("Tokens", "weight"), Some(Value::Number(500.0)));
    assert_eq!(h.get("Tokens", "font"), Some(Value::String("Inter".into())));
}

#[test]
fn values_round_trip_into_the_interpreter_with_the_right_shapes() {
    let (inst, _) = instantiate(&golden());
    let (mut st, nav, te) = mock::state(Case::Normal, 5);
    st.library.selected_index = 2;
    let mut h = ApiHost::new();
    h.attach(Rc::new(inst));
    st.push(&mut h, &nav, &te);
    assert!(h.take_errors().is_empty());
    assert_eq!(h.get("Library", "selected-index"), Some(Value::Number(2.0)));
    assert_eq!(h.get("Nav", "route"), Some(Value::String("home".into())));
    // a struct with nested lists and images reads back with its fields
    let Some(Value::Struct(sel)) = h.get("Library", "selected") else {
        panic!("selected is not a struct")
    };
    let Some(Value::Struct(game)) = sel.get_field("game").cloned() else {
        panic!()
    };
    assert_eq!(
        game.get_field("name"),
        Some(&Value::String("Aurora Drift".into()))
    );
    assert!(matches!(game.get_field("tile"), Some(Value::Image(_))));
    let Some(Value::Model(fields)) = sel.get_field("fields").cloned() else {
        panic!()
    };
    use slint::Model;
    assert!(fields.row_count() > 5);
}

/// `(global, callback, argument types, pure)` of every callback in api.slint, read from the text
fn parse_api_callbacks() -> Vec<(String, String, Vec<String>, bool)> {
    let src = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    let mut out = Vec::new();
    let mut global: Option<String> = None;
    for line in src.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("export global ") {
            global = Some(rest.trim_end_matches('{').trim().to_string());
        } else if line == "}" {
            global = None;
        } else if let Some(g) = &global {
            let (pure, rest) = match l.strip_prefix("pure callback ") {
                Some(r) => (true, r),
                None => match l.strip_prefix("callback ") {
                    Some(r) => (false, r),
                    None => continue,
                },
            };
            let (name, args) = rest.split_once('(').expect("callback without (");
            let args = args.split_once(')').expect("callback without )").0;
            let types = args
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(String::from)
                .collect();
            out.push((g.clone(), name.trim().to_string(), types, pure));
        }
    }
    out
}

#[test]
fn callback_arity_and_types_match_api_slint() {
    let slint = parse_api_callbacks();
    assert!(slint.len() >= 100, "parsed only {} callbacks", slint.len());
    let mut problems = Vec::new();
    for (g, c, types, pure) in &slint {
        if *pure {
            if !PURE_CALLBACKS.contains(&(g.as_str(), c.as_str())) {
                problems.push(format!("pure callback {g}.{c} is not in PURE_CALLBACKS"));
            }
            continue;
        }
        // 1.21: a callback that is not `pure` but answers a value or takes a struct (`LogoEditor.frame`, `grow`) is
        // answered by the wiring too: it has no event
        if PURE_CALLBACKS.contains(&(g.as_str(), c.as_str())) {
            continue;
        }
        match SIGNATURES.iter().find(|(sg, sc, _)| sg == g && sc == c) {
            None => problems.push(format!("{g}.{c} has no event")),
            Some((_, _, have)) => {
                let want: Vec<&str> = types.iter().map(String::as_str).collect();
                if want.as_slice() != *have {
                    problems.push(format!(
                        "{g}.{c}: api.slint has ({}), the event takes ({})",
                        want.join(", "),
                        have.join(", ")
                    ));
                }
            }
        }
    }
    for (g, c, _) in SIGNATURES {
        if !slint.iter().any(|(sg, sc, _, _)| sg == g && sc == c) {
            problems.push(format!("event {g}.{c} is not a callback of api.slint"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Distinct sample arguments for a signature: string `s<i>`, int `10 + i`, float `i + 0.5`,
/// bool true. The position is in the value, so a swapped argument shows.
fn sample_args(types: &[&str]) -> Vec<Value> {
    types
        .iter()
        .enumerate()
        .map(|(i, t)| match *t {
            "string" => Value::String(format!("s{i}").into()),
            "int" => Value::Number(10.0 + i as f64),
            "float" => Value::Number(i as f64 + 0.5),
            "bool" => Value::Bool(true),
            other => panic!("no sample for {other}"),
        })
        .collect()
}

/// What a decoded event must print as: every argument in order, written the way `Debug` does.
fn expected_debug(types: &[&str]) -> Vec<String> {
    types
        .iter()
        .enumerate()
        .map(|(i, t)| match *t {
            "string" => format!("\"s{i}\""),
            "int" => format!("{}", 10 + i),
            "float" => format!("{:?}", i as f32 + 0.5),
            _ => "true".to_string(),
        })
        .collect()
}

#[test]
fn every_callback_reaches_the_app_as_its_full_event() {
    let (inst, _def) = instantiate(&golden());
    let mut h = ApiHost::new();
    let inst = Rc::new(inst);
    h.attach(inst.clone());
    for (g, c, types) in SIGNATURES {
        let args = sample_args(types);
        let r = inst.invoke_global(g, c, &args);
        assert!(r.is_ok(), "{g}.{c} with {args:?}: {r:?}");
        let ev = h.drain_events();
        assert_eq!(ev.len(), 1, "{g}.{c} queued {ev:?}");
        assert_eq!(ev[0].source(), (*g, *c));
        // the whole event: every argument arrived, in the declared order
        assert_eq!(ev[0], ApiEvent::parse(g, c, &args).unwrap(), "{g}.{c}");
        let shown = format!("{:?}", ev[0]);
        let mut at = 0;
        for want in expected_debug(types) {
            let Some(i) = shown[at..].find(&want) else {
                panic!("{g}.{c}: {shown} lacks {want} after byte {at}")
            };
            at += i + want.len();
        }
    }
    assert!(h.take_errors().is_empty());
}

#[test]
fn pure_callbacks_work_through_the_real_interpreter() {
    let (inst, _) = instantiate(&golden());
    let (st, mut nav, te) = mock::state(Case::Normal, 5);
    let mut h = ApiHost::new();
    h.set_nav_memory(nav.memory_handle());
    nav.remember("library", 4);
    let inst = Rc::new(inst);
    h.attach(inst.clone());
    st.push(&mut h, &nav, &te);
    let k = mock::key(2);
    assert_eq!(
        inst.invoke_global("Library", "find-index", &[Value::String(k.as_str().into())])
            .unwrap(),
        Value::Number(2.0)
    );
    assert_eq!(
        inst.invoke_global("Nav", "recall", &[Value::String("library".into())])
            .unwrap(),
        Value::Number(4.0)
    );
    assert_eq!(
        inst.invoke_global("Lco", "tr", &[Value::String("Hello".into())])
            .unwrap(),
        Value::String("Hello".into())
    );
    assert!(matches!(
        inst.invoke_global("Lco", "asset", &[Value::String("logo".into())])
            .unwrap(),
        Value::Image(_)
    ));
}

#[test]
fn all_mock_cases_push_without_errors() {
    let (inst, _) = instantiate(&golden());
    let mut h = ApiHost::new();
    h.attach(Rc::new(inst));
    for case in [
        Case::Normal,
        Case::Empty,
        Case::One,
        Case::LongNames,
        Case::Rtl,
        Case::NoArt,
        Case::Running,
        Case::Hidden,
        Case::NoTrailer,
        Case::UnknownFields,
        Case::Many,
    ] {
        let (st, nav, te) = mock::state(case, 30);
        st.push(&mut h, &nav, &te);
        let errs = h.take_errors();
        assert!(errs.is_empty(), "{case:?}: {errs:#?}");
    }
}

#[test]
fn a_swap_replays_state_to_the_new_instance() {
    let (a, _) = instantiate(&golden());
    let (st, mut nav, te) = mock::state(Case::Normal, 12);
    let mut h = ApiHost::new();
    h.attach(Rc::new(a));
    nav.go("library", "").unwrap();
    nav.open_layer("context-menu", &mock::key(1)).unwrap();
    st.push(&mut h, &nav, &te);
    h.detach();
    // a second theme instance (a swap): nothing pushed since, yet it sees route and layer
    let def = compile(&golden());
    let b = def.create().unwrap();
    assert_eq!(
        b.get_global_property("Nav", "route").unwrap(),
        Value::String("home".into()),
        "fresh globals start with the defaults"
    );
    let b = Rc::new(b);
    h.attach(b.clone());
    assert_eq!(
        b.get_global_property("Nav", "route").unwrap(),
        Value::String("library".into())
    );
    assert_eq!(
        b.get_global_property("Nav", "layer").unwrap(),
        Value::String("context-menu".into())
    );
    use slint::Model;
    let Value::Model(m) = b.get_global_property("Library", "games").unwrap() else {
        panic!()
    };
    assert_eq!(m.row_count(), 12);
    assert!(h.take_errors().is_empty());
    // callbacks are live on the new instance
    b.invoke_global("Nav", "back", &[]).unwrap();
    assert_eq!(h.drain_events(), vec![ApiEvent::NavBack {}]);
}

#[test]
fn late_patch_reaches_the_interpreted_theme_through_the_shared_model() {
    let (inst, _) = instantiate(&golden());
    let (st, nav, te) = mock::state(Case::Normal, 6);
    let mut h = ApiHost::new();
    let inst = Rc::new(inst);
    h.attach(inst.clone());
    st.push(&mut h, &nav, &te);
    let mut g = st.library.games[3].clone();
    g.name = "Renamed late".into();
    // game 3 is listed in Library.games and in the search results
    assert_eq!(h.patch_game(&g, 1), super::host::Patch::Applied(2));
    use slint::Model;
    let Value::Model(m) = inst.get_global_property("Library", "games").unwrap() else {
        panic!()
    };
    let Some(Value::Struct(row)) = m.row_data(3) else {
        panic!()
    };
    assert_eq!(
        row.get_field("name"),
        Some(&Value::String("Renamed late".into()))
    );
    let Some(Value::Struct(row2)) = m.row_data(2) else {
        panic!()
    };
    assert_ne!(
        row2.get_field("name"),
        Some(&Value::String("Renamed late".into()))
    );
}

#[test]
fn sink_trait_is_implemented_for_the_instance() {
    fn takes(_: &dyn Sink) {}
    let (inst, _) = instantiate(&golden());
    takes(&inst);
}

/// The font-scale limits are one pair of constants (`lco_themes::params`): the values the host
/// pushes into `Params.font-scale` and `Themes.font-scale` are clamped to exactly that range.
#[test]
fn the_font_scale_clamp_uses_the_shared_limits() {
    use super::fill::ApiState;
    use super::nav::NavState;
    use lco_themes::params::{FONT_SCALE_MAX, FONT_SCALE_MIN};
    let (inst, _) = instantiate(&golden());
    let inst = Rc::new(inst);
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let nav = NavState::new();
    let te = super::textentry::TextEntry::new();
    for (given, want) in [(9.0f32, FONT_SCALE_MAX), (0.1, FONT_SCALE_MIN)] {
        let mut st = ApiState::default();
        st.style.font_scale = given;
        st.themes.font_scale = given;
        st.push(&mut h, &nav, &te);
        for (g, p) in [("Params", "font-scale"), ("Themes", "font-scale")] {
            let Value::Number(got) = inst.get_global_property(g, p).unwrap() else {
                panic!("{g}.{p} is not a number")
            };
            assert!((got - want).abs() < 1e-6, "{g}.{p}: {got} for {given}");
        }
    }
}

/// A distinct sentinel per field, pushed, then every scalar and every list length is read back
/// through the interpreter. A filler that copies the wrong field (screen-w from screen-h,
/// volume from battery) shows as a mismatch here.
#[test]
fn every_scalar_and_list_reads_back_what_its_source_field_held() {
    use super::fill::ApiState;
    use super::nav::NavState;
    let (inst, _) = instantiate(&golden());
    let inst = Rc::new(inst);
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let mut st = ApiState::default();
    // list lengths: all different, so a swapped list shows
    macro_rules! list {
        ($v:expr, $n:expr) => {
            $v = (0..$n).map(|_| Default::default()).collect()
        };
    }
    let mut lists: Vec<(&str, &str, usize)> = Vec::new();
    macro_rules! L {
        ($g:literal, $p:literal, $field:expr, $n:expr) => {
            list!($field, $n);
            lists.push(($g, $p, $n));
        };
    }
    L!("Lco", "features", st.lco.features, 2);
    L!("Params", "items", st.style.params, 3);
    L!("Library", "games", st.library.games, 4);
    L!("Library", "tabs", st.library.tabs, 5);
    L!("Library", "collections", st.library.collections, 6);
    L!("Library", "shelves", st.library.shelves, 7);
    L!("Library", "recent", st.library.recent, 8);
    L!("Library", "favourites", st.library.favourites, 9);
    L!("Library", "groups", st.library.groups, 10);
    L!("Library", "sorts", st.library.sorts, 11);
    L!("Library", "facets", st.library.facets, 12);
    L!("Library", "filters", st.library.filters, 13);
    L!("Library", "group-modes", st.library.group_modes, 14);
    L!("Session", "running", st.session.running, 15);
    L!("Search", "results", st.search.results, 16);
    L!("Search", "recent-queries", st.search.recent_queries, 17);
    L!("Search", "scopes", st.search.scopes, 18);
    L!("Actions", "game", st.actions.game, 19);
    L!("Actions", "menu", st.actions.menu, 20);
    L!("Actions", "main", st.actions.main, 21);
    L!("Actions", "power", st.actions.power, 22);
    L!("Actions", "pause", st.actions.pause, 23);
    L!("Picker", "items", st.modal.picker_items, 24);
    L!("Toasts", "items", st.toasts, 25);
    L!("Themes", "installed", st.themes.installed, 26);
    L!("Themes", "variants", st.themes.variants, 27);
    L!("Themes", "palettes", st.themes.palettes, 28);
    L!("Themes", "diagnostics", st.themes.diagnostics, 29);
    L!("Extensions", "installed", st.extensions.installed, 30);
    L!("Panels", "game", st.panels_game, 31);
    L!("Panels", "page", st.panels_page, 32);
    L!("Achievements", "items", st.achievements.items, 33);
    L!(
        "Achievements",
        "source-list",
        st.achievements.source_list,
        34
    );
    L!("Stats", "ranges", st.stats.ranges, 35);
    L!("Stats", "metrics", st.stats.metrics, 36);
    L!("Stats", "labels", st.stats.labels, 37);
    L!("Stats", "series", st.stats.series, 38);
    L!("Stats", "heat", st.stats.heat, 39);
    L!("Stats", "sessions", st.stats.sessions, 40);
    L!("Stats", "ranking", st.stats.ranking, 41);
    L!("Stats", "summary", st.stats.summary, 42);
    L!("Online", "news", st.online.news, 61);
    L!("Artwork", "kinds", st.artwork.kinds, 62);
    L!("Artwork", "items", st.artwork.items, 63);
    L!("Decks", "decks", st.decks.decks, 64);
    L!("Decks", "walls", st.decks.walls, 65);
    L!("Decks", "items", st.decks.items, 66);
    L!("Saves", "backups", st.saves.backups, 67);
    L!("Music", "items", st.music.items, 68);
    L!("Reader", "thumbnails", st.reader.thumbnails, 43);
    L!("Reader", "marks", st.reader.marks, 44);
    L!("Reader", "sources", st.reader.sources, 45);
    // scalars
    let s = |t: &str| Value::String(t.into());
    let n = |v: f64| Value::Number(v);
    st.lco.app_version = "app-v".into();
    st.lco.locale = "xx".into();
    st.lco.rtl = true;
    st.lco.screen_w = 1234.0;
    st.lco.screen_h = 540.0;
    st.lco.dev_mode = true;
    st.lco.preview = true;
    st.style.motion_scale = 0.5;
    st.style.params_revision = 77;
    st.style.variant = "var".into();
    st.style.palette = "pal".into();
    st.style.font_scale = 1.25;
    st.library.total = 101;
    st.library.hidden_count = 102;
    st.library.loading = true;
    st.library.view_id = "vid".into();
    st.library.view_title = "vt".into();
    st.library.view_subtitle = "vs".into();
    st.library.view_kind = "vk".into();
    st.library.active_tab = 3;
    st.library.selected_index = 4;
    st.library.sort = "so".into();
    st.library.sort_label = "sl".into();
    st.library.group_by = "gb".into();
    st.library.sort_desc = true;
    st.search.query = "qq".into();
    st.search.result_count = 103;
    st.search.scope = "sc".into();
    st.actions.menu_title = "mt".into();
    st.actions.menu_depth = 2;
    st.actions.menu_target_kind = "mk".into();
    st.actions.menu_target_id = "mi".into();
    st.modal.dialog_open = true;
    st.modal.picker_open = true;
    st.modal.picker_owner = "po".into();
    st.modal.picker_title = "pt".into();
    st.modal.picker_multi = true;
    st.modal.picker_selected = 5;
    st.themes.active_id = "ai".into();
    st.themes.variant_id = "vi".into();
    st.themes.palette_id = "pi".into();
    st.themes.font_scale = 1.5;
    st.themes.motion_scale = 0.75;
    st.themes.last_error = "le".into();
    st.themes.safe_mode = true;
    st.themes.dev_mode = true;
    st.themes.busy = true;
    st.input.last_device = "pad".into();
    st.input.pad_family = "ps".into();
    st.input.glyph_set = "gs".into();
    st.input.right_stick_x = 0.25;
    st.input.right_stick_y = -0.5;
    st.input.pad_connected = true;
    st.system.time_text = "tt".into();
    st.system.date_text = "dt".into();
    st.system.clock_24h = false;
    st.system.battery_pct = 61;
    st.system.charging = true;
    st.system.net_ok = false;
    st.system.volume = 37;
    st.system.user_name = "un".into();
    st.system.user_initial = "ui".into();
    st.video.active = true;
    st.video.aspect = 2.5;
    st.video.fade = 0.5;
    st.video.slot = "vsl".into();
    st.video.game_key = "vgk".into();
    st.video.kind = "vkd".into();
    st.video.ready = true;
    st.video.position = 0.75;
    st.achievements.state = "as".into();
    st.achievements.unlocked = 7;
    st.achievements.total = 8;
    st.achievements.percent = 0.875;
    st.achievements.sources = "asrc".into();
    st.achievements.stale = true;
    st.stats.range = "sr".into();
    st.stats.metric = "sm".into();
    st.stats.total_text = "stt".into();
    st.reader.open = true;
    st.reader.title = "rt".into();
    st.reader.page = 9;
    st.reader.page_count = 10;
    st.reader.zoom = 2.0;
    st.reader.fit = "rf".into();
    st.reader.grid = true;
    st.attract.active = true;
    st.attract.mode = "am".into();
    st.attract.clock_text = "ac".into();
    st.attract.elapsed_s = 11;
    st.online.available = true;
    st.online.allowed = true;
    st.online.trailers = false;
    st.online.busy = true;
    st.online.game_key = "ok".into();
    st.online.players = 12;
    st.online.players_text = "op".into();
    st.online.has_shot = true;
    st.online.shot_index = 13;
    st.artwork.available = true;
    st.artwork.game_key = "ak".into();
    st.artwork.title = "at".into();
    st.artwork.kind = "ad".into();
    st.artwork.state = "as".into();
    st.artwork.message = "ag".into();
    st.artwork.more = true;
    st.artwork.chosen = true;
    st.decks.deck = "dd".into();
    st.decks.wall = "dw".into();
    st.decks.has_wall = true;
    st.decks.wall_id = "di".into();
    st.decks.revision = 78;
    st.saves.available = true;
    st.saves.enabled = true;
    st.saves.after_play = true;
    st.saves.game_key = "vk".into();
    st.saves.title = "vt".into();
    st.saves.state = "vs".into();
    st.saves.message = "vm".into();
    let m = &mut st.music;
    (m.there, m.playing, m.song, m.has_cover) = (true, true, true, true);
    (m.title, m.artist, m.album) = ("mt".into(), "ma".into(), "mb".into());
    (m.at, m.full, m.part) = ("m1".into(), "m2".into(), 0.25);
    (m.shuffle, m.again, m.has_volume, m.volume) = (true, 2, true, 0.5);
    (m.lists_available, m.busy, m.opened) = (true, true, "mo".into());
    (m.game_music, m.game_key) = (true, "mk".into());
    st.saves.busy = true;
    let nav = NavState::new();
    let te = super::textentry::TextEntry::new();
    st.push(&mut h, &nav, &te);
    assert!(h.take_errors().is_empty());
    let table: Vec<(&str, &str, Value)> = vec![
        ("Lco", "app-version", s("app-v")),
        ("Lco", "locale", s("xx")),
        ("Lco", "rtl", Value::Bool(true)),
        ("Lco", "screen-w", n(1234.0)),
        ("Lco", "screen-h", n(540.0)),
        ("Lco", "scale", n(0.5)),
        ("Lco", "dev-mode", Value::Bool(true)),
        ("Lco", "preview", Value::Bool(true)),
        ("Motion", "scale", n(0.5)),
        ("Motion", "reduced", Value::Bool(false)),
        ("Params", "revision", n(77.0)),
        ("Params", "variant", s("var")),
        ("Params", "palette", s("pal")),
        ("Params", "font-scale", n(1.25)),
        ("Library", "total", n(101.0)),
        ("Library", "hidden-count", n(102.0)),
        ("Library", "loading", Value::Bool(true)),
        ("Library", "view-id", s("vid")),
        ("Library", "view-title", s("vt")),
        ("Library", "view-subtitle", s("vs")),
        ("Library", "view-kind", s("vk")),
        ("Library", "active-tab", n(3.0)),
        ("Library", "selected-index", n(4.0)),
        ("Library", "sort", s("so")),
        ("Library", "sort-label", s("sl")),
        ("Library", "group-by", s("gb")),
        ("Library", "sort-desc", Value::Bool(true)),
        ("Session", "has-running", Value::Bool(true)),
        ("Search", "query", s("qq")),
        ("Search", "result-count", n(103.0)),
        ("Search", "scope", s("sc")),
        ("Actions", "menu-title", s("mt")),
        ("Actions", "menu-depth", n(2.0)),
        ("Actions", "menu-target-kind", s("mk")),
        ("Actions", "menu-target-id", s("mi")),
        ("Dialog", "open", Value::Bool(true)),
        ("Picker", "open", Value::Bool(true)),
        ("Picker", "owner", s("po")),
        ("Picker", "title", s("pt")),
        ("Picker", "multi", Value::Bool(true)),
        ("Picker", "selected", n(5.0)),
        ("Themes", "active-id", s("ai")),
        ("Themes", "variant-id", s("vi")),
        ("Themes", "palette-id", s("pi")),
        ("Themes", "font-scale", n(1.5)),
        ("Themes", "motion-scale", n(0.75)),
        ("Themes", "last-error", s("le")),
        ("Themes", "safe-mode", Value::Bool(true)),
        ("Themes", "dev-mode", Value::Bool(true)),
        ("Themes", "busy", Value::Bool(true)),
        ("Input", "last-device", s("pad")),
        ("Input", "pad-family", s("ps")),
        ("Input", "glyph-set", s("gs")),
        ("Input", "right-stick-x", n(0.25)),
        ("Input", "right-stick-y", n(-0.5)),
        ("Input", "pad-connected", Value::Bool(true)),
        ("System", "time-text", s("tt")),
        ("System", "date-text", s("dt")),
        ("System", "clock-24h", Value::Bool(false)),
        ("System", "battery-pct", n(61.0)),
        ("System", "charging", Value::Bool(true)),
        ("System", "net-ok", Value::Bool(false)),
        ("System", "volume", n(37.0)),
        ("System", "user-name", s("un")),
        ("System", "user-initial", s("ui")),
        ("Video", "active", Value::Bool(true)),
        ("Video", "aspect", n(2.5)),
        ("Video", "fade", n(0.5)),
        ("Video", "slot", s("vsl")),
        ("Video", "game-key", s("vgk")),
        ("Video", "kind", s("vkd")),
        ("Video", "ready", Value::Bool(true)),
        ("Video", "position", n(0.75)),
        ("Achievements", "state", s("as")),
        ("Achievements", "unlocked", n(7.0)),
        ("Achievements", "total", n(8.0)),
        ("Achievements", "percent", n(0.875)),
        ("Achievements", "sources", s("asrc")),
        ("Achievements", "stale", Value::Bool(true)),
        ("Stats", "range", s("sr")),
        ("Stats", "metric", s("sm")),
        ("Stats", "total-text", s("stt")),
        ("Reader", "open", Value::Bool(true)),
        ("Reader", "title", s("rt")),
        ("Reader", "page", n(9.0)),
        ("Reader", "page-count", n(10.0)),
        ("Reader", "zoom", n(2.0)),
        ("Reader", "fit", s("rf")),
        ("Reader", "grid", Value::Bool(true)),
        ("Attract", "active", Value::Bool(true)),
        ("Attract", "mode", s("am")),
        ("Attract", "clock-text", s("ac")),
        ("Attract", "elapsed-s", n(11.0)),
        ("Online", "available", Value::Bool(true)),
        ("Online", "allowed", Value::Bool(true)),
        ("Online", "trailers", Value::Bool(false)),
        ("Online", "busy", Value::Bool(true)),
        ("Online", "game-key", s("ok")),
        ("Online", "players", n(12.0)),
        ("Online", "players-text", s("op")),
        ("Online", "has-shot", Value::Bool(true)),
        ("Online", "shot-index", n(13.0)),
        ("Artwork", "available", Value::Bool(true)),
        ("Artwork", "game-key", s("ak")),
        ("Artwork", "title", s("at")),
        ("Artwork", "kind", s("ad")),
        ("Artwork", "state", s("as")),
        ("Artwork", "message", s("ag")),
        ("Artwork", "more", Value::Bool(true)),
        ("Artwork", "chosen", Value::Bool(true)),
        ("Decks", "deck", s("dd")),
        ("Decks", "wall", s("dw")),
        ("Decks", "has-wall", Value::Bool(true)),
        ("Decks", "wall-id", s("di")),
        ("Decks", "revision", n(78.0)),
        ("Saves", "available", Value::Bool(true)),
        ("Saves", "enabled", Value::Bool(true)),
        ("Saves", "after-play", Value::Bool(true)),
        ("Saves", "game-key", s("vk")),
        ("Saves", "title", s("vt")),
        ("Saves", "state", s("vs")),
        ("Saves", "message", s("vm")),
        ("Saves", "busy", Value::Bool(true)),
        ("Music", "there", Value::Bool(true)),
        ("Music", "playing", Value::Bool(true)),
        ("Music", "song", Value::Bool(true)),
        ("Music", "title", s("mt")),
        ("Music", "artist", s("ma")),
        ("Music", "album", s("mb")),
        ("Music", "has-cover", Value::Bool(true)),
        ("Music", "at", s("m1")),
        ("Music", "full", s("m2")),
        ("Music", "part", n(0.25)),
        ("Music", "shuffled", Value::Bool(true)),
        ("Music", "again", n(2.0)),
        ("Music", "has-volume", Value::Bool(true)),
        ("Music", "volume", n(0.5)),
        ("Music", "lists-available", Value::Bool(true)),
        ("Music", "busy", Value::Bool(true)),
        ("Music", "opened", s("mo")),
        ("Music", "game-music", Value::Bool(true)),
        ("Music", "game-key", s("mk")),
    ];
    let mut bad = Vec::new();
    for (g, p, want) in &table {
        let got = inst.get_global_property(g, p).unwrap();
        if got != *want {
            bad.push(format!("{g}.{p}: pushed {want:?}, read {got:?}"));
        }
    }
    use slint::Model;
    for (g, p, len) in &lists {
        let rows = match inst.get_global_property(g, p).unwrap() {
            Value::Model(m) => m.row_count(),
            other => panic!("{g}.{p} is {other:?}"),
        };
        if rows != *len {
            bad.push(format!("{g}.{p}: pushed {len} rows, read {rows}"));
        }
    }
    // r10-AT-1: the element of each global list is the struct api.slint declares for it (the
    // interpreter types every array as a model, so a list pushed with another struct would pass
    // the row count above)
    let declared = parse_global_lists();
    let structs = parse_api_structs();
    let mut checked = 0;
    for (g, p, _) in &lists {
        let Some(t) = declared.get(&(g.to_string(), p.to_string())) else {
            bad.push(format!("{g}.{p}: no `in property <[T]>` line in api.slint"));
            continue;
        };
        let Value::Model(m) = inst.get_global_property(g, p).unwrap() else {
            continue;
        };
        let Some(row) = m.row_data(0) else { continue };
        checked += 1;
        match (t.as_str(), row) {
            ("string", Value::String(_))
            | ("float", Value::Number(_))
            | ("image", Value::Image(_)) => {}
            (t, Value::Struct(st)) => {
                let want: BTreeSet<String> = structs
                    .get(t)
                    .map(|f| f.iter().map(|(n, _)| n.clone()).collect())
                    .unwrap_or_default();
                let got: BTreeSet<String> = st.iter().map(|(n, _)| n.to_string()).collect();
                if want != got {
                    bad.push(format!(
                        "{g}.{p}: api.slint says [{t}], the rows have fields {got:?}"
                    ));
                }
            }
            (t, other) => bad.push(format!("{g}.{p}: api.slint says [{t}], a row is {other:?}")),
        }
    }
    assert!(checked >= 40, "only {checked} list elements were compared");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(table.len() >= 90 && lists.len() >= 40);
}

/// The struct-valued properties read back field by field: a filler that sets `Session.splash`
/// from the wrong source field, or a mirror field wired to the wrong name, shows here (r10-AT-3).
#[test]
fn struct_valued_properties_read_back_each_field_they_were_given() {
    use super::fill::ApiState;
    use super::nav::NavState;
    let (inst, _) = instantiate(&golden());
    let inst = Rc::new(inst);
    let mut h = ApiHost::new();
    h.attach(inst.clone());
    let mut st = ApiState::default();
    st.session.primary.key = "pk".into();
    st.session.primary.name = "pn".into();
    st.session.primary.state = "ps".into();
    st.session.primary.uptime_text = "pu".into();
    st.session.primary.can_stop = true;
    st.session.primary.steam = true;
    st.session.splash.key = "sk".into();
    st.session.splash.name = "sn".into();
    st.session.splash.status = "ss".into();
    st.session.splash.elapsed_s = 41;
    st.session.splash.slow = true;
    st.session.splash.failed = true;
    st.session.splash.message = "sm".into();
    st.session.splash.can_cancel = true;
    st.modal.dialog.id = "di".into();
    st.modal.dialog.kind = "dk".into();
    st.modal.dialog.title = "dt".into();
    st.modal.dialog.body = "db".into();
    st.modal.dialog.default_index = 2;
    st.modal.dialog.danger_index = 3;
    st.modal.dialog.cancel_index = 4;
    st.extensions.consent.open = true;
    st.extensions.consent.extension_id = "ce".into();
    st.extensions.consent.name = "cn".into();
    st.extensions.consent.summary = "cs".into();
    st.extensions.consent.warning = "cw".into();
    st.form.id = "fi".into();
    st.form.title = "ft".into();
    st.form.subtitle = "fs".into();
    st.form.page = 5;
    st.form.dirty = true;
    st.form.can_save = true;
    st.form.can_revert = true;
    st.form.errors = 6;
    st.form.footer = "ff".into();
    st.library.selected.description = "ld".into();
    st.library.selected.game.key = "lk".into();
    st.library.selected.game.name = "ln".into();
    let nav = NavState::new();
    let te = super::textentry::TextEntry::new();
    st.push(&mut h, &nav, &te);
    assert!(h.take_errors().is_empty());
    let s = |t: &str| Value::String(t.into());
    let n = |v: f64| Value::Number(v);
    let b = Value::Bool;
    type Fields<'a> = Vec<(&'a str, Value)>;
    let table: Vec<(&str, &str, Fields)> = vec![
        (
            "Session",
            "primary",
            vec![
                ("key", s("pk")),
                ("name", s("pn")),
                ("state", s("ps")),
                ("uptime-text", s("pu")),
                ("can-stop", b(true)),
                ("steam", b(true)),
            ],
        ),
        (
            "Session",
            "splash",
            vec![
                ("key", s("sk")),
                ("name", s("sn")),
                ("status", s("ss")),
                ("elapsed-s", n(41.0)),
                ("slow", b(true)),
                ("failed", b(true)),
                ("message", s("sm")),
                ("can-cancel", b(true)),
            ],
        ),
        (
            "Dialog",
            "spec",
            vec![
                ("id", s("di")),
                ("kind", s("dk")),
                ("title", s("dt")),
                ("body", s("db")),
                ("default-index", n(2.0)),
                ("danger-index", n(3.0)),
                ("cancel-index", n(4.0)),
            ],
        ),
        (
            "Extensions",
            "consent",
            vec![
                ("open", b(true)),
                ("extension-id", s("ce")),
                ("name", s("cn")),
                ("summary", s("cs")),
                ("warning", s("cw")),
            ],
        ),
        (
            "Forms",
            "current",
            vec![
                ("id", s("fi")),
                ("title", s("ft")),
                ("subtitle", s("fs")),
                ("page", n(5.0)),
                ("dirty", b(true)),
                ("can-save", b(true)),
                ("can-revert", b(true)),
                ("errors", n(6.0)),
                ("footer", s("ff")),
            ],
        ),
    ];
    let mut bad = Vec::new();
    for (g, p, fields) in &table {
        let Value::Struct(got) = inst.get_global_property(g, p).unwrap() else {
            bad.push(format!("{g}.{p} is not a struct"));
            continue;
        };
        for (f, want) in fields {
            if got.get_field(f) != Some(want) {
                bad.push(format!(
                    "{g}.{p}.{f}: pushed {want:?}, read {:?}",
                    got.get_field(f)
                ));
            }
        }
    }
    // the selected game: description and the two names the page shows
    let Value::Struct(sel) = inst.get_global_property("Library", "selected").unwrap() else {
        panic!("Library.selected is not a struct")
    };
    if sel.get_field("description") != Some(&s("ld")) {
        bad.push(format!(
            "Library.selected.description: {:?}",
            sel.get_field("description")
        ));
    }
    let Some(Value::Struct(game)) = sel.get_field("game") else {
        panic!("no game in Library.selected")
    };
    for (f, want) in [("key", "lk"), ("name", "ln")] {
        if game.get_field(f) != Some(&s(want)) {
            bad.push(format!(
                "Library.selected.game.{f}: {:?}",
                game.get_field(f)
            ));
        }
    }
    assert_eq!(
        inst.get_global_property("Lco", "api-major").unwrap(),
        n(1.0)
    );
    assert_eq!(
        inst.get_global_property("Lco", "api-minor").unwrap(),
        n(lco_themes::vocab::API_MINOR as f64)
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `(global, property) -> element type` of every `in property <[T]> name;` of api.slint.
fn parse_global_lists() -> BTreeMap<(String, String), String> {
    let src = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    let mut out = BTreeMap::new();
    let mut cur = String::new();
    for line in src.lines() {
        let l = line.trim();
        if let Some(r) = l.strip_prefix("export global ") {
            cur = r.trim_end_matches('{').trim().to_string();
        } else if let Some(r) = l.strip_prefix("in property <[")
            && let Some((ty, rest)) = r.split_once("]>")
        {
            let name = rest
                .trim()
                .trim_end_matches(';')
                .split(':')
                .next()
                .unwrap_or("")
                .trim();
            out.insert((cur.clone(), name.to_string()), ty.trim().to_string());
        }
    }
    out
}

#[test]
fn a_hundred_swaps_keep_one_live_instance_and_ignore_the_old_one() {
    let (st, nav, te) = mock::state(Case::Normal, 12);
    let (first, golden_def) = instantiate(&golden());
    drop(first);
    let defs = [
        golden_def,
        compile(&themes_dir().join("_test-widgets/theme.slint")),
    ];
    let mut h = ApiHost::new();
    let mut prev: Option<Rc<ComponentInstance>> = None;
    let mut weaks: Vec<std::rc::Weak<ComponentInstance>> = Vec::new();
    let mut games_refs = 0;
    for i in 0..100 {
        let inst = Rc::new(defs[i % 2].create().unwrap());
        weaks.push(Rc::downgrade(&inst));
        h.attach(inst.clone());
        st.push(&mut h, &nav, &te);
        // the instance before this one is kept alive by the test and fires a callback
        if let Some(old) = &prev {
            old.invoke_global("Nav", "back", &[]).unwrap();
            old.invoke_global("Lco", "log", &[Value::String("late".into())])
                .unwrap();
            assert!(
                h.drain_events().is_empty(),
                "swap {i}: the old instance was heard"
            );
        }
        inst.invoke_global("Nav", "back", &[]).unwrap();
        assert_eq!(
            h.drain_events().len(),
            1,
            "swap {i}: the new instance is not heard"
        );
        games_refs = h.list_model_refs("Library", "games").unwrap();
        // host + the current and the kept previous instance, never more: one owner each, and one
        // more once a kept `_test-widgets` has run its slots' `changed` handlers (perf grids: the
        // slot windows copy their rows on change)
        assert!(
            games_refs <= 4,
            "swap {i}: {games_refs} owners of Library.games"
        );
        prev = Some(inst);
    }
    assert!(h.take_errors().is_empty());
    let alive = weaks.iter().filter(|w| w.upgrade().is_some()).count();
    // `prev` is the current one, and `h` holds the same instance as its sink
    assert_eq!(
        alive, 1,
        "instances still alive after the loop (games owners {games_refs})"
    );
    h.detach();
    drop(prev);
    assert!(
        weaks.iter().all(|w| w.upgrade().is_none()),
        "an instance leaked"
    );
}

#[test]
fn the_api_reference_doc_is_the_one_made_from_api_slint() {
    // docs/themes/api-reference.md is generated: a changed comment or member in api.slint that
    // was not followed by `python3 scripts/gen-theme-api-doc.py` fails here
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new("python3")
        .arg("-I")
        .arg(root.join("scripts/gen-theme-api-doc.py"))
        .arg("--check")
        .output()
        .expect("python3 must be installed to check the generated doc");
    assert!(
        out.status.success(),
        "docs/themes/api-reference.md is out of date; run scripts/gen-theme-api-doc.py\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The quoted words of the `///` comment above field `name` of struct `st` in api.slint.
fn documented_words(st: &str, name: &str) -> BTreeSet<String> {
    let src = std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap();
    let mut in_struct = false;
    let mut doc = String::new();
    for line in src.lines() {
        let l = line.trim();
        if l.starts_with("export struct ") {
            in_struct = l
                .trim_start_matches("export struct ")
                .trim_end_matches('{')
                .trim()
                == st;
            doc.clear();
        } else if in_struct {
            if let Some(d) = l.strip_prefix("///") {
                doc.push_str(d);
                doc.push(' ');
            } else if l.starts_with(&format!("{name}:")) {
                return doc
                    .split('"')
                    .skip(1)
                    .step_by(2)
                    .map(String::from)
                    .collect();
            } else {
                doc.clear();
            }
        }
    }
    panic!("no field {st}.{name} in api.slint");
}

#[test]
fn the_field_kinds_groups_and_states_rust_sends_are_the_documented_ones() {
    use super::fields::KNOWN_GROUPS;
    use super::mirror::Field as F;
    let (kinds, groups, states) = (
        documented_words("Field", "kind"),
        documented_words("Field", "group"),
        documented_words("Field", "state"),
    );
    assert!(
        kinds.len() >= 10 && groups.len() >= 7 && states.len() == 3,
        "{kinds:?} {groups:?} {states:?}"
    );
    // every field the mock cases and the constructors make
    let mut fields: Vec<mirror::Field> = vec![
        F::size("disk_size", "Disk", "system", Some(1 << 30)),
        F::date("release_date", "Released", "about", Some(1_600_000_000)),
        F::progress_bar("achievements", "Done", "achievements", 0.5, "50%"),
        F::tier("protondb_tier", "ProtonDB", "badges", "gold"),
        F::controller("controller_support", "Controller", "badges", "full"),
        F::edition("edition", "Edition", "about", "Deluxe Edition"),
        F::modes("game_modes", "Modes", "about", &["Co-op"]),
        F::duration("playtime", "Played", "stats", Some(3600), false),
    ];
    for case in [Case::Normal, Case::UnknownFields, Case::Running] {
        let (st, ..) = mock::state(case, 6);
        fields.extend(st.library.selected.fields.iter().cloned());
    }
    assert!(fields.len() > 15);
    let mut bad = Vec::new();
    for f in &fields {
        if !kinds.contains(f.kind.as_str()) {
            bad.push(format!(
                "{}: kind {:?} is not in the documented list",
                f.key, f.kind
            ));
        }
        if !states.contains(f.state.as_str()) {
            bad.push(format!("{}: state {:?}", f.key, f.state));
        }
        if !groups.contains(f.group.as_str()) && !f.group.is_empty() && !f.key.starts_with("x.") {
            bad.push(format!("{}: group {:?} is not documented", f.key, f.group));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // and the groups the code treats as known are all documented
    for g in KNOWN_GROUPS {
        assert!(
            groups.contains(*g),
            "KNOWN_GROUPS has {g}, api.slint does not"
        );
    }
}

/// 1.53: the option that is chosen brings its own times.
#[test]
fn a_chosen_options_motion_stands_in_the_other_host_too() {
    let mut s = crate::fill::StyleState::default();
    let times = [("page_ms".to_string(), 1500), ("leave_ms".to_string(), 750)];
    s.motion_of = vec![("turns".into(), "old".into(), times.into_iter().collect())];
    let chosen = |v: &str| {
        let mut s = s.clone();
        s.params = vec![crate::mirror::Param {
            key: "turns".into(),
            text: v.into(),
            ..Default::default()
        }];
        s.paced_ms()
    };
    assert_eq!(chosen("new"), s.motion_ms);
    assert_eq!(chosen("old")[3..5], [1500, 750]);
}
