#![allow(dead_code)]
//! The phase 4 probe contract (spec 7.3, 10.4) and the params-page checks (D65), shared by
//! `tests/probe.rs` (base and the four probes) and `tests/looks.rs` (phase 6a: the four looks, also
//! loaded from a copy in a scratch user themes folder). Every check drives a theme through
//! `lco_themes::mock::MockRig` (real key and pointer events, the mock log); a failure is a line of
//! text, reported together by the test that called it.
use lco_themes::ApiSchema;
use lco_themes::ThemeRoots;
use lco_themes::mock::{MockCase, MockFlags, MockRig};
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

/// Where the themes come from: the built-in folder (it holds `lco/`, `base/` and the shipped themes)
/// and, for a theme loaded as a user theme, the user folder (searched first, as the app does).
pub struct Src {
    pub builtin: PathBuf,
    pub user: Option<PathBuf>,
}

impl Src {
    pub fn builtin(dir: &Path) -> Src {
        Src {
            builtin: dir.to_path_buf(),
            user: None,
        }
    }

    pub fn with_user(builtin: &Path, user: &Path) -> Src {
        Src {
            builtin: builtin.to_path_buf(),
            user: Some(user.to_path_buf()),
        }
    }

    pub fn roots(&self) -> ThemeRoots {
        let r = ThemeRoots::new(vec![self.builtin.clone()]);
        match &self.user {
            Some(u) => r.with_user(u.clone()),
            None => r,
        }
    }

    /// The folder of a theme: the user folder's copy when there is one, else the built-in one.
    pub fn theme_dir(&self, theme: &str) -> PathBuf {
        match &self.user {
            Some(u) if u.join(theme).join("theme.toml").is_file() => u.join(theme),
            _ => self.builtin.join(theme),
        }
    }

    pub fn open(&self, theme: &str, case: MockCase) -> Result<MockRig, String> {
        MockRig::open_in(&self.roots(), &self.theme_dir(theme), case)
    }
}

pub fn open(dir: &Src, theme: &str, case: MockCase) -> MockRig {
    dir.open(theme, case)
        .unwrap_or_else(|e| panic!("{theme}: {e}"))
}

pub fn has(calls: &[String], line: &str) -> bool {
    calls.iter().any(|l| l == line)
}

pub fn starts(calls: &[String], prefix: &str) -> bool {
    calls.iter().any(|l| l.starts_with(prefix))
}

/// Failures of one theme, reported together at the end.
pub struct Fails(pub Vec<String>);
impl Fails {
    pub fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.0.push(what());
        }
    }
}

/// What LB/RB drive, from the theme's manifest: `[nav] lb_rb = "roots"` drives `Nav.roots`, no key
/// (or "tabs") the library tabs (spec 6.0 `lb_rb_roots`, 7.4; M4 theme-base merge, theme-base.md
/// note spec-10). The tests hold each look to its key.
pub fn roots_look(dir: &Src, theme: &str) -> bool {
    let p = dir.theme_dir(theme).join("theme.toml");
    let m: toml::Table = std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .parse()
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    m.get("nav")
        .and_then(|n| n.get("lb_rb"))
        .and_then(|v| v.as_str())
        == Some("roots")
}

/// What closes a layer on Escape: `Nav.close-layer()` or the layer's own cancel of the API.
pub fn closes(calls: &[String]) -> bool {
    calls.iter().any(|l| {
        l == "Nav.close-layer()"
            || l == "Picker.cancel()"
            || l == "TextEntry.cancel()"
            || l == "Actions.close()"
            || l.starts_with("Dialog.respond(")
    })
}

pub fn selects(calls: &[String]) -> bool {
    calls.iter().any(|l| {
        l.starts_with("Library.select(")
            || l.starts_with("Library.select-key(")
            || l.starts_with("Library.select-in(")
    })
}

/// Menu and a right-click on a tile open that tile's menu; hover selects the tile (6.5, D43).
pub fn contract_tiles(dir: &Src, t: &str, f: &mut Fails) {
    let r = open(dir, t, MockCase::Normal);
    r.flat();
    r.page("library", "", "none", "");
    let (k0, k1) = (r.key_at(0), r.key_at(1));
    r.press("Menu");
    let c = r.calls();
    f.check(
        has(&c, &format!("Nav.open-layer(context-menu, {k0})")),
        || format!("Menu on the focused tile opens its menu: {c:?}"),
    );
    r.press("Escape");
    r.calls();
    let tiles = r.tiles();
    let Some(second) = tiles
        .iter()
        .find(|x| (x.0.y - tiles[0].0.y).abs() < 2.0 && x.0.x > tiles[0].0.x)
        .copied()
    else {
        f.check(false, || {
            format!("no second tile in the first row: {tiles:?}")
        });
        return;
    };
    r.pointer("move", MockRig::centre(&second));
    let c = r.calls();
    f.check(has(&c, &format!("Library.select-key({k1})")), || {
        format!("hover on the second tile selects it: {c:?}")
    });
    r.pointer("rclick", MockRig::centre(&second));
    let c = r.calls();
    f.check(
        has(&c, &format!("Nav.open-layer(context-menu, {k1})")),
        || format!("a right-click on the second tile opens its menu: {c:?}"),
    );
}

/// Escape in each layer closes it and the focus returns to the tile.
pub fn contract_layers(dir: &Src, t: &str, f: &mut Fails) {
    let r = open(dir, t, MockCase::Normal);
    r.flat();
    for layer in ["context-menu", "picker", "filter", "dialog", "text-entry"] {
        // the first tile each time, so Right never stands at a row's end
        r.page("library", "", "none", "");
        r.app.set_focus("0").unwrap();
        r.page("library", "", "none", "");
        r.page("library", "", layer, "");
        r.press("Escape");
        let c = r.calls();
        f.check(closes(&c), || format!("Escape in {layer} closes it: {c:?}"));
        f.check(r.app.state().layer == "none", || {
            format!("{layer} is still open after Escape")
        });
        f.check(r.zone() == "grid", || {
            format!("after {layer} closes the zone is {:?}, not grid", r.zone())
        });
        r.press("Right");
        let c = r.calls();
        f.check(selects(&c), || {
            format!("after {layer} closes, Right moves the focus on the tiles: {c:?}")
        });
    }
}

/// The Hidden view: Y does nothing and never unhides; Menu then A unhides (D50, r28-SK-10).
pub fn contract_hidden(dir: &Src, t: &str, f: &mut Fails) {
    let r = open(dir, t, MockCase::Hidden);
    r.page("hidden", "", "none", "");
    let k = r.key_at(0);
    r.press("Y");
    let c = r.calls();
    f.check(c.is_empty(), || {
        format!("Y in the Hidden view does nothing: {c:?}")
    });
    r.press("Menu");
    let c = r.calls();
    f.check(
        has(&c, &format!("Nav.open-layer(context-menu, {k})")),
        || format!("Menu on a hidden game opens its menu: {c:?}"),
    );
    r.press("A");
    let c = r.calls();
    f.check(
        has(&c, &format!("Actions.invoke(game.unhide, {k})")),
        || format!("A on the menu's first row (Unhide) unhides: {c:?}"),
    );
    // the app closes the whole menu at once (6.6); the view under it is a flat list (D77)
    f.check(r.app.state().layer == "none", || {
        format!(
            "the menu is still open after Unhide: {}",
            r.app.state().layer
        )
    });
    f.check(r.zone() != "group-header", || {
        "the Hidden view is flat, it has no group headers (D77)".to_string()
    });
}

/// LB/RB: `Nav.go(<root>)` on Orbit and Silver Blades, `Library.select-tab-id(<tab>)` elsewhere
/// (6.5, 7.4); Menu on the All tab does nothing, Menu on a category tab opens its menu (6.0).
pub fn contract_tabs(dir: &Src, t: &str, f: &mut Fails) {
    let r = open(dir, t, MockCase::Normal);
    r.flat();
    r.page("library", "", "none", "");
    r.press("RB");
    let c = r.calls();
    // 7.4: Orbit and Silver Blades drive the roots, base, Handheld and Flow the tabs (the probes
    // `_probe-orbit` and `_probe-blades`, and the looks `orbit` and `silver-blades` of phase 6a,
    // which looks.rs installs under their own ids)
    let roots = roots_look(dir, t);
    f.check(
        roots == (t == "orbit" || t.ends_with("-orbit") || t.ends_with("-blades")),
        || format!("the manifest's [nav] lb_rb says roots {roots}, against the look of 7.4"),
    );
    if roots {
        f.check(
            starts(&c, "Nav.go(") && !starts(&c, "Library.select-tab"),
            || format!("RB is the next root: {c:?}"),
        );
    } else {
        f.check(
            starts(&c, "Library.select-tab-id(") && !starts(&c, "Nav.go("),
            || format!("RB is the next tab: {c:?}"),
        );
    }
    // the strip: Up from the first row of a flat grid
    r.page("library", "", "none", "");
    r.press("Up");
    f.check(r.zone() == "top", || {
        format!(
            "Up from the first row enters the strip, zone {:?}",
            r.zone()
        )
    });
    r.calls();
    r.press("Menu");
    r.calls();
    f.check(r.app.state().layer == "none", || {
        "Menu on the All tab opens nothing".to_string()
    });
    // walk right to the first category, Shooters (cat1): its menu opens
    let mut opened = false;
    for _ in 0..6 {
        r.press("Right");
        r.calls();
        r.press("Menu");
        let c = r.calls();
        if has(&c, "Nav.open-layer(context-menu, cat1)") {
            // the collection menu (6.0): its rows, not a game's
            opened = r.app.state().layer == "context-menu"
                && !r.labelled("Menu: Rename").is_empty()
                && r.labelled("Menu: Play").is_empty();
            break;
        }
        if r.app.state().layer != "none" {
            r.press("Escape");
            r.calls();
        }
    }
    f.check(opened, || {
        "Menu on the category tab Shooters opens the collection menu (Nav.open-layer(context-menu, \
         cat1), a 'Menu: Rename' row and no 'Menu: Play')"
            .to_string()
    });
}

/// `Nav.zone` after each key of a walk: one state per zone of 6.0 (spec 7.3; the walk of the
/// theme-base row's zone test).
pub fn contract_zones(dir: &Src, t: &str, f: &mut Fails) {
    let mut seen = std::collections::BTreeSet::new();
    let mut note = |r: &MockRig, want: &str, what: &str, f: &mut Fails| {
        let z = r.zone();
        f.check(z == want, || format!("{what}: zone {z:?}, want {want:?}"));
        seen.insert(z);
    };
    let r = open(dir, t, MockCase::Normal);
    // grouped (the mock groups by runner): a game, its header, the strip
    r.page("library", "", "none", "");
    note(&r, "grid", "the library opens on a game", f);
    r.press("Up");
    note(&r, "group-header", "Up from a grouped game", f);
    r.press("Up");
    note(&r, "top", "Up from the first header", f);
    r.press("Down");
    note(&r, "group-header", "Down from the strip", f);
    // empty views
    let e = open(dir, t, MockCase::Empty);
    e.flat();
    e.set(
        "Library",
        "empty-reason",
        Value::String("filtered-out".into()),
    );
    e.set(
        "Library",
        "empty-action",
        Value::String("library.clear-filters".into()),
    );
    e.page("library", "", "none", "");
    note(&e, "empty", "an empty library", f);
    e.press("A");
    let c = e.calls();
    f.check(has(&c, "Actions.invoke(library.clear-filters, )"), || {
        format!("A in zone empty clears the filters: {c:?}")
    });
    // categories in three modes
    r.page("categories", "", "none", "");
    note(&r, "manage-list", "the Categories page", f);
    r.page("categories", "organizer:tags", "none", "");
    note(&r, "manage-list", "an organizer page", f);
    r.page("categories", "rules:new", "none", "");
    note(&r, "rule-tree", "the rule editor", f);
    // Properties: the rows, then the page strip above the first row
    r.page("properties", "", "none", "");
    note(&r, "props-rows", "Properties opens on its rows", f);
    r.press("LT Up");
    note(&r, "props-pages", "Up from the first row", f);
    // the filter layer: Filter pane, a facet's values, back, the Group pane, Presets
    r.page("library", "", "filter", "");
    note(&r, "filter-sections", "the filter panel opens on Filter", f);
    r.press("A");
    note(&r, "filter-values", "A on a facet", f);
    r.press("B");
    note(&r, "filter-sections", "B goes back up", f);
    r.press("LB");
    note(&r, "filter-oneof", "LB: the Group pane", f);
    r.press("RB RB");
    note(&r, "presets", "RB twice: Presets", f);
    // a ranged facet: the stepper
    let ranged = r
        .schema
        .row("Facet")
        .set("field", "year")
        .set("label", "Year")
        .set("ranged", true)
        .set("min", 1990.0f32)
        .set("max", 2024.0f32)
        .set("step", 1.0f32)
        .set("cur-min", 1990.0f32)
        .set("cur-max", 2024.0f32)
        .build();
    r.set("Library", "facets", ApiSchema::model(vec![ranged]));
    r.page("library", "", "none", "");
    r.page("library", "", "filter", "");
    r.press("A");
    note(&r, "filter-range", "A on a ranged facet", f);
    // add to category: a multi picker
    r.page("library", "", "add-to-category", "");
    note(&r, "picker-multi", "add to category", f);
    // text entry: Up from the top key row reaches the suggestions
    r.page("library", "", "text-entry", "");
    let keys = r.zone();
    let sug = r
        .schema
        .row("Choice")
        .set("id", "rpg")
        .set("label", "RPG")
        .set("enabled", true)
        .build();
    r.set("TextEntry", "suggestions", ApiSchema::model(vec![sug]));
    r.press("Up");
    note(&r, "osk-suggestions", "Up from the top key row", f);
    r.press("B");
    note(&r, &keys, "B returns to the keys", f);
    // the game page: the focused button
    r.page("game", "", "none", "");
    note(
        &r,
        "primary",
        "the game page opens on the primary button",
        f,
    );
    r.press("Right");
    note(&r, "details", "Right: Details", f);
    r.press("Right");
    note(&r, "properties", "Right: Properties", f);
    r.press("Right");
    note(&r, "more", "Right: more", f);
    r.page("home", "", "none", "");
    note(&r, "shelf", "home", f);
    for z in [
        "shelf",
        "top",
        "grid",
        "group-header",
        "empty",
        "manage-list",
        "rule-tree",
        "props-rows",
        "props-pages",
        "filter-sections",
        "filter-oneof",
        "filter-values",
        "filter-range",
        "presets",
        "picker-multi",
        "osk-suggestions",
        "details",
        "properties",
        "more",
    ] {
        f.check(seen.contains(z), || {
            format!("the walk never reached zone {z}")
        });
    }
}

/// The Undo row is last and A on the menu's first row never undoes (6.1); LB moves the text
/// entry's cursor (6.0).
pub fn contract_menus(dir: &Src, t: &str, f: &mut Fails) {
    let r = open(dir, t, MockCase::Normal);
    r.flat();
    r.app.set_flags(MockFlags {
        undo: true,
        ..Default::default()
    });
    r.page("library", "", "context-menu", "");
    let k0 = r.key_at(0);
    let undo = r.labelled("Menu: Undo: Preset Wine only saved");
    let play = r.labelled("Menu: Play");
    f.check(!undo.is_empty() && !play.is_empty(), || {
        format!("the rows are labelled 'Menu: <label>' (7.3): undo {undo:?}, play {play:?}")
    });
    if let (Some(u), Some(p)) = (undo.first(), play.first()) {
        f.check(u.0.y > p.0.y, || {
            format!("the Undo row is below the first row: undo {u:?}, play {p:?}")
        });
    }
    r.press("A");
    let c = r.calls();
    f.check(
        has(&c, &format!("Actions.invoke(game.play, {k0})"))
            && !c.iter().any(|l| l.contains("undo:")),
        || format!("A on the first row plays and never undoes: {c:?}"),
    );
    r.page("library", "", "text-entry", "");
    r.press("LB");
    let c = r.calls();
    f.check(has(&c, "TextEntry.press(left)"), || {
        format!("LB moves the text entry's cursor left: {c:?}")
    });
}

/// The roots of `Nav.roots` the mock lists, as (route, params).
pub fn nav_roots(r: &MockRig) -> Vec<(String, String)> {
    use slint::Model;
    let Ok(Value::Model(m)) = r.inst.get_global_property("Nav", "roots") else {
        panic!("{}: Nav.roots", r.theme)
    };
    let field = |v: &Value, k: &str| match v {
        Value::Struct(s) => match s.get_field(k) {
            Some(Value::String(x)) => x.to_string(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    (0..m.row_count())
        .filter_map(|i| m.row_data(i))
        .map(|v| (field(&v, "route"), field(&v, "params")))
        .collect()
}

/// The root RB (`d` 1) or LB (`d` -1) goes to from `route`: the next or previous root, wrapping;
/// from a page that is no root the first (RB) or the last (LB) root (6.0, TB-25).
pub fn step_root(roots: &[(String, String)], route: &str, d: i32) -> String {
    let n = roots.len();
    let x = match roots.iter().position(|x| x.0 == route) {
        Some(i) if d > 0 => &roots[(i + 1) % n],
        Some(i) => &roots[(i + n - 1) % n],
        None if d > 0 => &roots[0],
        None => &roots[n - 1],
    };
    format!("Nav.go({}, {})", x.0, x.1)
}

/// LB/RB on a look whose manifest says `[nav] lb_rb = "roots"` (6.0 "A look whose Nav.roots are
/// non-empty", 6.10 item 6; M4 theme-base merge): on Home the key changes the root and the shelf
/// does not step 6 tiles; on the Hidden view, with games and empty, it changes the root too (from
/// the ends of the roots when Hidden is no root, at 0); in a dirty rule editor LB gives
/// `Nav.go(<previous root>)`, the call the app's guard catches (the mock has no guard; the guard is
/// `ui_rules_guard_any_exit`'s). On a look that drives the tabs none of these changes the root.
pub fn contract_roots(dir: &Src, t: &str, f: &mut Fails) {
    let roots = roots_look(dir, t);
    let goes = |c: &[String]| {
        c.iter()
            .filter(|l| l.starts_with("Nav.go("))
            .cloned()
            .collect::<Vec<_>>()
    };
    let case = |r: &MockRig, route: &str, key: &str, what: &str, f: &mut Fails| {
        let rs = nav_roots(r);
        r.press(key);
        let c = r.calls();
        let got = goes(&c);
        if roots {
            let d = if key == "RB" { 1 } else { -1 };
            let want = step_root(&rs, route, d);
            f.check(got == [want.clone()], || {
                format!("{what}: {key} goes to the root {want}: {c:?}")
            });
        } else {
            f.check(got.is_empty(), || {
                format!("{what}: {key} changes no root on a look that drives the tabs: {c:?}")
            });
        }
        c
    };
    // Home: RB is the next root, and the shelf does not step 6 tiles
    let r = open(dir, t, MockCase::Normal);
    r.page("home", "", "none", "");
    let c = case(&r, "home", "RB", "Home", f);
    f.check(has(&c, "Nav.remember(home, 6)") != roots, || {
        format!("Home: the shelf steps 6 tiles only on a look that drives the tabs: {c:?}")
    });
    // a dirty rule editor: LB
    r.page("categories", "rules:pl1", "none", "");
    r.set("Rules", "dirty", Value::Bool(true));
    r.calls();
    f.check(r.zone() == "rule-tree", || {
        format!("the rule editor's zone is {:?}", r.zone())
    });
    case(&r, "categories", "LB", "a dirty rule editor", f);
    // the Hidden view with games (its root is listed): LB and RB
    let h = open(dir, t, MockCase::Hidden);
    for key in ["LB", "RB"] {
        h.page("hidden", "", "none", "");
        case(&h, "hidden", key, "the Hidden view", f);
    }
    // the empty Hidden view (its root is gone at 0): RB the first root, LB the last
    let e = open(dir, t, MockCase::Empty);
    for key in ["RB", "LB"] {
        e.page("hidden", "", "none", "");
        f.check(e.zone() == "empty", || {
            format!("the empty Hidden view's zone is {:?}", e.zone())
        });
        f.check(!nav_roots(&e).iter().any(|x| x.0 == "hidden"), || {
            "the mock lists no Hidden root at 0".to_string()
        });
        case(&e, "hidden", key, "the empty Hidden view", f);
    }
}

/// The pointer targets of 6.6: the bottom bar's group ("Main menu", "Close" while a layer is open)
/// and the toast's action ("Toast: <action>", review 3; ux-1); X in the grid sorts and opens no menu
/// (6.0; on Silver Blades X is not the menu key, D50).
pub fn contract_pointer(dir: &Src, t: &str, f: &mut Fails) {
    let r = open(dir, t, MockCase::Normal);
    r.flat();
    r.page("library", "", "none", "");
    match r.labelled("Main menu").first().copied() {
        None => f.check(false, || {
            "no element labelled 'Main menu' in the bottom bar".to_string()
        }),
        Some(m) => {
            r.pointer("click", MockRig::centre(&m));
            let c = r.calls();
            f.check(has(&c, "Nav.open-layer(main-menu, )"), || {
                format!("a click on the bottom bar's Main menu opens the main menu: {c:?}")
            });
            match r.labelled("Close").first().copied() {
                None => f.check(false, || "the open group does not read 'Close'".to_string()),
                Some(x) => {
                    r.pointer("click", MockRig::centre(&x));
                    let c = r.calls();
                    f.check(has(&c, "Nav.close-layer()"), || {
                        format!("a click on Close closes the main menu: {c:?}")
                    });
                }
            }
        }
    }
    let toast = r
        .schema
        .row("ToastItem")
        .set("id", "t9")
        .set("text", "Mock Game 03 hidden")
        .set("kind", "ok")
        .set("ms", 10000)
        .set("progress", -1.0f32)
        .set("action-label", "Undo")
        .build();
    r.set("Toasts", "items", ApiSchema::model(vec![toast]));
    match r.labelled("Toast: Undo").first().copied() {
        None => f.check(false, || {
            "no element labelled 'Toast: Undo' on a toast with an action".to_string()
        }),
        Some(u) => {
            r.pointer("click", MockRig::centre(&u));
            let c = r.calls();
            f.check(has(&c, "Toasts.activate(t9)"), || {
                format!("a click on the toast's action activates it: {c:?}")
            });
        }
    }
    r.set("Toasts", "items", ApiSchema::model(vec![]));
    r.page("library", "", "none", "");
    r.press("X");
    let c = r.calls();
    f.check(
        starts(&c, "Library.cycle-sort(") && !starts(&c, "Nav.open-layer("),
        || format!("X in the grid cycles the sort and opens no menu: {c:?}"),
    );
}

// ---- the params pages (phase 4 spec 7.3, D65) --------------------------------------------------

/// For each theme: route `categories` with params `organizer:tags`, `organizer:statuses` and
/// `organizer:fields`, Down and Return: `Manage.edit` of the first row; `rules:new`, Down and Return:
/// `Rules.edit-sort` (Name, Sort, Limit, the root row, Save; 6.10 item 1); a playlist with leaves
/// (`rules:pl1` of the mock), Down four times and Return: `Rules.pick-field` of the first leaf. A
/// theme that draws only the collection list fails.
pub fn params_pages(dir: &Src, t: &str) -> Vec<String> {
    let r = match dir.open(t, MockCase::Normal) {
        Ok(r) => r,
        Err(e) => return vec![format!("{t}: {e}")],
    };
    let mut f = Fails(vec![]);
    for (kind, first) in [("tags", "t1"), ("statuses", "s1"), ("fields", "f1")] {
        r.page("categories", &format!("organizer:{kind}"), "none", "");
        r.press("Down Return");
        let c = r.calls();
        f.check(has(&c, &format!("Manage.edit({first})")), || {
            format!("organizer:{kind}: Down, Return gives Manage.edit({first}): {c:?}")
        });
    }
    r.page("categories", "rules:new", "none", "");
    r.press("Down Return");
    let c = r.calls();
    f.check(has(&c, "Rules.edit-sort()"), || {
        format!("rules:new: Down from Name is Sort, Return gives Rules.edit-sort(): {c:?}")
    });
    r.page("categories", "rules:pl1", "none", "");
    r.press("Down*4 Return");
    let c = r.calls();
    f.check(has(&c, "Rules.pick-field(n1)"), || {
        format!(
            "rules:pl1: the first leaf is the fifth row, Return gives Rules.pick-field(n1): {c:?}"
        )
    });
    f.0.into_iter().map(|x| format!("{t}: {x}")).collect()
}

// ---- the input contract (phase 4 spec 7.3) --------------------------------------------------------

/// The input contract for one theme (probe_input_contract, look_input_contract): tiles, layers,
/// Hidden, tabs, zones, menus, pointer and roots.
pub fn input_contract(dir: &Src, t: &str) -> Vec<String> {
    if let Err(e) = dir.open(t, MockCase::Normal) {
        return vec![format!("{t}: {e}")];
    }
    let mut f = Fails(vec![]);
    contract_tiles(dir, t, &mut f);
    contract_layers(dir, t, &mut f);
    contract_hidden(dir, t, &mut f);
    contract_tabs(dir, t, &mut f);
    contract_zones(dir, t, &mut f);
    contract_menus(dir, t, &mut f);
    contract_pointer(dir, t, &mut f);
    contract_roots(dir, t, &mut f);
    f.0.into_iter().map(|x| format!("{t}: {x}")).collect()
}
