//! Settings' "Avatar effects" and "Avatar animation": what settings.toml says of them, the two rows, and
//! what reaches the host of the figures.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn set(t: &str) -> toml::Table {
    toml::from_str(t).expect("the test's own toml")
}

/// a host as `Live::avatars` makes it, with nobody to tell
fn host(dir: &Path) -> Rc<AvatarHost> {
    AvatarHost::new(dir.join("avatars"), Box::new(|_| ()))
}

/// settings.toml as `Live::attach` reads it: a file that is missing or damaged is an empty table
fn read(home: &Path) -> toml::Table {
    std::fs::read_to_string(home.join("settings.toml"))
        .ok()
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default()
}

#[test]
fn the_stored_level_is_full_unless_it_says_light() {
    let level = |t: &str| fx_stored(&set(t)).0;
    assert_eq!(level(""), Effects::Full, "missing");
    assert_eq!(level(r#"avatar-effects = "full""#), Effects::Full);
    assert_eq!(level(r#"avatar-effects = "light""#), Effects::Light);
    // written by hand
    assert_eq!(level(r#"avatar-effects = " Light ""#), Effects::Light);
    // unknown or damaged: the usual one
    for bad in [
        r#"avatar-effects = "medium""#,
        r#"avatar-effects = """#,
        r#"avatar-effects = "lightest""#,
        "avatar-effects = 1",
        "avatar-effects = true",
        "avatar-effects = [\"light\"]",
        "[avatar-effects]\nlevel = \"light\"",
    ] {
        assert_eq!(level(bad), Effects::Full, "{bad}");
    }
}

#[test]
fn the_stored_rate_is_thirty_unless_it_says_fifteen() {
    let rate = |t: &str| fx_stored(&set(t)).1;
    assert_eq!(rate(""), 30, "missing");
    assert_eq!(rate("avatar-rate = 30"), 30);
    assert_eq!(rate("avatar-rate = 15"), 15);
    assert_eq!(rate("avatar-rate = 15.0"), 15);
    // unknown or damaged: the usual one, never a third rate
    for bad in [
        "avatar-rate = 0",
        "avatar-rate = 14",
        "avatar-rate = 16",
        "avatar-rate = 20",
        "avatar-rate = 60",
        "avatar-rate = -15",
        "avatar-rate = 15.5",
        "avatar-rate = nan",
        r#"avatar-rate = "15""#,
        "avatar-rate = true",
        "avatar-rate = [15]",
    ] {
        assert_eq!(rate(bad), 30, "{bad}");
    }
    // one key that is damaged leaves the other as it is
    assert_eq!(
        fx_stored(&set("avatar-effects = 7\navatar-rate = 15")),
        (Effects::Full, 15)
    );
    assert_eq!(
        fx_stored(&set("avatar-effects = \"light\"\navatar-rate = \"fast\"")),
        (Effects::Light, 30)
    );
    assert_eq!(
        FX_RATE_USUAL, 30,
        "the usual rate is the smooth one (SPEC 6.3)"
    );
}

#[test]
fn the_two_rows_say_what_is_stored() {
    let [e, r] = fx_rows(&set(""));
    assert_eq!((e.id, e.label), ("avatar-effects", "Avatar effects"));
    assert_eq!(e.choices, [("full", "Full"), ("light", "Light")]);
    assert_eq!(
        e.help,
        "Light: no hair and cloth sway, simpler shadows, fewer moving avatars at once. For slower graphics cards."
    );
    assert_eq!((r.id, r.label), ("avatar-rate", "Avatar animation"));
    assert_eq!(r.choices, [("30", "30 a second"), ("15", "15 a second")]);
    assert_eq!(
        r.help,
        "How often the smaller avatars are redrawn. The three largest are always smooth."
    );
    // nothing stored: Full and 30 a second, both to be had
    assert_eq!((e.selected, r.selected), (0, 0));
    assert!(e.enabled && r.enabled);

    let shown = |t: &str| {
        let [e, r] = fx_rows(&set(t));
        (e.choices[e.selected].1, r.choices[r.selected].1)
    };
    assert_eq!(
        shown("avatar-effects = \"light\""),
        ("Light", "30 a second")
    );
    assert_eq!(shown("avatar-rate = 15"), ("Full", "15 a second"));
    assert_eq!(
        shown("avatar-effects = \"light\"\navatar-rate = 15"),
        ("Light", "15 a second")
    );
    assert_eq!(
        shown("avatar-effects = \"full\"\navatar-rate = 30"),
        ("Full", "30 a second")
    );
    assert_eq!(
        shown("avatar-effects = \"??\"\navatar-rate = 99"),
        ("Full", "30 a second")
    );
}

#[test]
fn the_rate_cannot_be_chosen_while_the_avatars_stand_still() {
    for (t, moves) in [
        ("", true),
        ("avatar-moves = true", true),
        ("avatar-moves = false", false),
        // as `Live::gates` reads it: only a plain false stops them
        ("avatar-moves = \"false\"", true),
        // "Movement: Off" stops them too (the row writes 0.0, 0.5, 1.0 or 1.5)
        ("motion = 0.0", false),
        ("motion = 0.0\navatar-moves = true", false),
        ("motion = 0.5", true),
        ("motion = 1.0", true),
        ("motion = 1.5\navatar-moves = false", false),
        // as `Live::motion` reads it: what is not a float is "as designed"
        ("motion = 0", true),
        ("motion = \"0.0\"", true),
    ] {
        let [e, r] = fx_rows(&set(t));
        assert!(e.enabled, "{t}: a still picture is drawn at the level too");
        assert_eq!(r.enabled, moves, "{t}");
        // the rows stay, with what is stored
        assert_eq!((e.id, r.id), (FX_EFFECTS, FX_RATE));
    }
    for still in ["avatar-moves = false", "motion = 0.0"] {
        let still = set(&format!("{still}\navatar-rate = 15"));
        assert_eq!(fx_rows(&still)[1].selected, 1);
        assert_eq!(fx_chosen(&still, FX_RATE, 0), None);
        assert_eq!(
            fx_chosen(&still, FX_EFFECTS, 1),
            Some(toml::Value::String("light".into()))
        );
    }
    // the same two things that `Live::gates` stops the figures for
    let gates = include_str!("avatars.rs");
    assert!(gates.contains("self.motion() == 0.0 || !moves,"));
}

#[test]
fn a_choice_is_what_settings_toml_gets_and_gives_back() {
    let mut t = toml::Table::new();
    for (id, i, level, rate) in [
        (FX_EFFECTS, 1, Effects::Light, 30),
        (FX_RATE, 1, Effects::Light, 15),
        (FX_EFFECTS, 0, Effects::Full, 15),
        (FX_RATE, 0, Effects::Full, 30),
    ] {
        let v = fx_chosen(&t, id, i).expect("a choice of the row");
        t.insert(id.into(), v);
        // as `Live::save` writes the file and the next start reads it
        let back: toml::Table = toml::from_str(&toml::to_string(&t).unwrap()).unwrap();
        assert_eq!(fx_stored(&back), (level, rate), "{id} {i}");
        let [e, r] = fx_rows(&back);
        assert_eq!(e.choices[e.selected].0, level.word());
        assert_eq!(r.choices[r.selected].0, rate.to_string());
    }
    // the words in the file are the ones the spec names
    let mut t = toml::Table::new();
    t.insert(FX_EFFECTS.into(), fx_chosen(&t, FX_EFFECTS, 1).unwrap());
    t.insert(FX_RATE.into(), fx_chosen(&t, FX_RATE, 1).unwrap());
    let text = toml::to_string(&t).unwrap();
    assert!(text.contains("avatar-effects = \"light\""), "{text}");
    assert!(text.contains("avatar-rate = 15"), "{text}");
    // not a row of these, and not a choice of them
    assert_eq!(fx_chosen(&t, "motion", 1), None);
    assert_eq!(fx_chosen(&t, "avatar-moves", 0), None);
    assert_eq!(fx_chosen(&t, FX_EFFECTS, 2), None);
    assert_eq!(fx_chosen(&t, FX_RATE, 2), None);
}

#[test]
fn a_start_tells_the_host_what_is_stored() {
    let d = tempfile::tempdir().unwrap();
    // the crate alone starts at full and its slow rate, 15: a start that told nothing would leave it there
    assert_eq!(
        host(d.path()).tuned(),
        (Effects::Full, lco_avatar::host::SLOW)
    );
    assert_ne!(lco_avatar::host::SLOW, FX_RATE_USUAL);
    for (file, want_level, want_rate) in [
        (None, Effects::Full, 30),
        (Some(""), Effects::Full, 30),
        (Some("avatar-rate = 15\n"), Effects::Full, 15),
        (Some("avatar-rate = 30\n"), Effects::Full, 30),
        (Some("avatar-effects = \"light\"\n"), Effects::Light, 30),
        (
            Some("avatar-effects = \"light\"\navatar-rate = 15\n"),
            Effects::Light,
            15,
        ),
        (
            Some("avatar-effects = \"x\"\navatar-rate = 12\n"),
            Effects::Full,
            30,
        ),
        // a file that cannot be read as toml at all
        (Some("avatar-rate = = 15"), Effects::Full, 30),
    ] {
        let home = tempfile::tempdir().unwrap();
        if let Some(t) = file {
            std::fs::write(home.path().join("settings.toml"), t).unwrap();
        }
        // what `Live::avatars` does with the host it has just made
        let h = host(home.path());
        let (effects, rate) = fx_stored(&read(home.path()));
        h.tune(effects, rate);
        assert_eq!(h.tuned(), (want_level, want_rate), "{file:?}");
    }
}

#[test]
fn a_changed_row_reaches_the_host_at_once() {
    let d = tempfile::tempdir().unwrap();
    let h = host(d.path());
    let mut t = toml::Table::new();
    let tell = |t: &toml::Table| {
        let (effects, rate) = fx_stored(t);
        h.tune(effects, rate);
        h.tuned()
    };
    assert_eq!(tell(&t), (Effects::Full, 30));
    // what `Live::avatar_fx_choose` does: the choice is kept, then the host hears what is stored
    for (id, i, now) in [
        (FX_RATE, 1, (Effects::Full, 15)),
        (FX_EFFECTS, 1, (Effects::Light, 15)),
        (FX_RATE, 0, (Effects::Light, 30)),
        (FX_EFFECTS, 0, (Effects::Full, 30)),
    ] {
        let v = fx_chosen(&t, id, i).unwrap();
        t.insert(id.into(), v);
        assert_eq!(tell(&t), now, "{id} {i}");
    }
}

/// `Live` cannot be made without a window, so the places that call the functions above are held by their
/// source (as `reclaim_tests.rs` holds its hooks).
#[test]
fn the_hooks_are_in_place() {
    let avatars = include_str!("avatars.rs");
    let at = |what: &str| {
        avatars
            .find(what)
            .unwrap_or_else(|| panic!("avatars.rs has no `{what}`"))
    };
    // the start: told right after the host is made, before the stage, the gates and the first picture
    let (made, told) = (at("AvatarHost::new("), at("host.tune(effects, rate);"));
    assert!(made < told);
    for later in ["host.set_stage(", "host.show(ME);", "self.gates();"] {
        assert!(
            told < at(later),
            "{later} comes after the level and the rate"
        );
    }
    // a change: kept, then told
    let choose = &avatars[at("fn avatar_fx_choose(")..];
    let (kept, told) = (
        choose.find("self.keep(id, v);").expect("kept"),
        choose.find("v.tune(effects, rate);").expect("told"),
    );
    assert!(kept < told);

    // (forms.rs is edited by many hands: it is read without its white space, so that a line that is
    // broken or indented another way is still found)
    let forms: String = include_str!("forms.rs").split_whitespace().collect();
    // the two rows stand directly under "Avatars move"
    let moves = forms
        .find(r#"self.row("avatar-moves","toggle","Avatarsmove","#)
        .expect("the row Avatars move");
    let rows = forms
        .find("l.extend(self.avatar_fx_rows());")
        .expect("the two rows");
    assert!(moves < rows);
    assert!(
        !forms[moves..rows].contains("l.push("),
        "no other row between them"
    );
    // each row of the page has an answer of its own (the settings of the theme stand between them)
    let mine = forms
        .find(r#""motion"ifid=="avatar-effects"||id=="avatar-rate"=>{"#)
        .expect("the rows' answer");
    let page = forms
        .find(r#""motion"ifid=="motion"=>self.motion_choose(i),"#)
        .expect("the answer of Movement");
    assert!(mine < page);
    assert!(forms[mine..page].contains("self.avatar_fx_choose(id,i)"));
}

/// Every row of the built-in figure has its tile in the editor: a picture of its own (in colour and grey) that the theme names,
/// and its choices are drawn as colours exactly when they are colours.
#[test]
fn every_row_of_the_figure_has_its_tile() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rows: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("crates/lco-avatar/assets/rows.json")).unwrap(),
    )
    .unwrap();
    let theme = std::fs::read_to_string(root.join("nxe/nxe/components/mirror.slint")).unwrap();
    let rows = rows["rows"].as_array().unwrap();
    assert!(rows.len() > 20);
    // the colours of the scarf have a second picture, for when it is a cape
    let ids = rows.iter().map(|r| r["id"].as_str().unwrap());
    for id in ids.chain(["cape-color", "cape-trim"]) {
        for file in [format!("part-{id}.png"), format!("part-{id}-grey.png")] {
            assert!(
                theme.contains(&format!("../assets/figures/{file}\"")),
                "{file} is not named"
            );
            assert!(
                root.join("nxe/nxe/assets/figures").join(&file).is_file(),
                "{file}"
            );
        }
    }
    for r in rows {
        let id = r["id"].as_str().unwrap();
        let colours = r["slot"].is_string() && id != "skin";
        assert_eq!(lco_core::avatar_page::row_swatch(id), colours, "{id}");
    }
}

/// One of the two bodies as its file says it: what each worn part hides, and the meshes with the slots of their colours.
struct Wardrobe {
    hides: BTreeMap<String, Vec<String>>,
    meshes: Vec<(String, BTreeSet<String>)>,
}

impl Wardrobe {
    fn read(glb: &[u8]) -> Wardrobe {
        let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let j: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
        let word = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
        let hides = j["extensions"]["LCO_avatar"]["parts"].as_object().unwrap();
        let hides = hides.iter().map(|(name, p)| {
            let list = p["hides"].as_array().into_iter().flatten().map(word);
            (name.clone(), list.collect())
        });
        let meshes = j["nodes"].as_array().unwrap().iter();
        let meshes = meshes.filter_map(|n| {
            let slots = j["meshes"][n["mesh"].as_u64()? as usize]["primitives"].as_array()?;
            let slots = slots.iter().map(|p| {
                let m = p["material"].as_u64().unwrap_or(0) as usize;
                word(&j["materials"][m]["extras"]["slot"])
            });
            Some((word(&n["name"]), slots.collect()))
        });
        Wardrobe {
            hides: hides.collect(),
            meshes: meshes.collect(),
        }
    }
    /// The slots of what is seen of the parts `of` while the parts `on` are worn; `None` when nothing of them is.
    fn seen(&self, on: &[String], of: &[String]) -> Option<BTreeSet<&str>> {
        let hidden: Vec<&String> = on.iter().flat_map(|o| &self.hides[o]).collect();
        let mut all = None;
        for (name, slots) in &self.meshes {
            let (item, piece) = name.split_once('/').unwrap_or((name, ""));
            let kind = item.split(':').next().unwrap();
            let gone =
                |h: &String| *h == *name || !piece.is_empty() && *h == format!("{kind}/{piece}");
            // the legs under a long skirt come with it, but they are not the skirt
            let skin = slots.iter().all(|s| s == "skin");
            if !skin
                && of.iter().any(|o| o == item)
                && on.iter().any(|o| o == item)
                && !hidden.iter().any(|h| gone(h))
            {
                all.get_or_insert_with(BTreeSet::new)
                    .extend(slots.iter().map(String::as_str));
            }
        }
        all
    }
}

/// The editor's tables of what hides what (`lco_core::avatar_wear`) say the same as the figure itself, for each pair of items; and a
/// row of colours is in the grid exactly when something of its slot is seen. A new item that hides another one, or that has only one
/// colour, belongs in those tables: this test names it.
#[test]
fn the_editor_knows_what_hides_what() {
    use lco_core::avatar_wear::{covered, family, shows};
    let rows = lco_avatar::builtin::rows();
    let items: Vec<_> = (rows.rows.iter())
        .filter(|r| r.choices.iter().any(|c| !c.set.parts.is_empty()))
        .collect();
    assert!(items.len() >= 6, "{}", items.len());
    let mut wrong = BTreeSet::new();
    for body in ["a", "b"] {
        let w = Wardrobe::read(lco_avatar::builtin::file(body));
        let usual = rows.with(&rows.usual(), "body", body).unwrap();
        // with nothing on but what one always has
        for (a, by) in items
            .iter()
            .flat_map(|r| r.choices.iter().map(move |c| (r, c)))
        {
            let one = rows.with(&usual, &a.id, &by.id).unwrap();
            for (b, it) in items
                .iter()
                .flat_map(|r| r.choices.iter().map(move |c| (r, c)))
            {
                if a.id == b.id || it.set.parts.is_empty() {
                    continue;
                }
                let two = rows.with(&one, &b.id, &it.id).unwrap();
                let look = |id: &str| two.0.get(id).map_or("", |c| c.as_str());
                let on = rows.worn(&two).parts;
                let lost =
                    (it.set.parts.iter()).any(|p| w.seen(&on, std::slice::from_ref(p)).is_none());
                if lost != covered(&look, &b.id, &it.id).is_some() {
                    wrong.insert(format!(
                        "{}={} with {}={}: hidden in the figure {lost}",
                        b.id, it.id, a.id, by.id
                    ));
                }
                // the rows of its colours
                let slots = w.seen(&on, &it.set.parts).unwrap_or_default();
                for r in rows.rows.iter().filter(|r| !r.slot.is_empty()) {
                    if family(&r.id).0 == b.id && family(&r.id).1 != 0 && b.id != "hair" {
                        let there = slots.contains(r.slot.as_str());
                        if there != shows(&look, &r.id) {
                            wrong.insert(format!(
                                "{} for {}={} with {}={}: in the figure {there}",
                                r.id, b.id, it.id, a.id, by.id
                            ));
                        }
                    }
                }
            }
        }
    }
    // a chosen print: it lies on a patch of its own, which something else can cover, and it is drawn in the second colour
    let choices = |row: &str| {
        let row = rows.rows.iter().find(|r| r.id == row).unwrap();
        row.choices.iter().map(|c| c.id.clone()).collect::<Vec<_>>()
    };
    let mut hidden = BTreeSet::new();
    for body in ["a", "b"] {
        let w = Wardrobe::read(lco_avatar::builtin::file(body));
        let usual = rows.with(&rows.usual(), "body", body).unwrap();
        for top in lco_core::avatar_wear::PRINTED {
            let top_on = rows.with(&usual, "top", top).unwrap();
            for bottom in choices("bottom") {
                let both = rows.with(&top_on, "bottom", &bottom).unwrap();
                for print in choices("print") {
                    let all = rows.with(&both, "print", &print).unwrap();
                    let look = |id: &str| all.0.get(id).map_or("", |c| c.as_str());
                    let on = rows.worn(&all).parts;
                    let of_top: Vec<String> = [format!("top:{top}"), format!("print:{top}")]
                        .into_iter()
                        .filter(|p| on.contains(p))
                        .collect();
                    let picture = !matches!(print.as_str(), "usual" | "none");
                    let lost = picture && w.seen(&on, &[format!("print:{top}")]).is_none();
                    let what = format!("{body}: {print} on {top} with {bottom}");
                    if lost != covered(&look, "print", &print).is_some() {
                        wrong.insert(format!("{what}: hidden in the figure {lost}"));
                    }
                    if lost {
                        hidden.insert(format!("{top} with {bottom}"));
                    }
                    let there = (w.seen(&on, &of_top)).is_some_and(|s| s.contains("top2"));
                    if there != shows(&look, "top-trim") {
                        wrong.insert(format!("{what}: second colour in the figure {there}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(hidden.len(), 2, "{hidden:?}");
    // the tops that can have a print
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../../../lco-avatar/assets/rows.json")).unwrap();
    let raw = raw["rows"].as_array().unwrap();
    if let Some(print) = raw.iter().find(|r| r["id"] == "print") {
        let on = print["on"].as_array().unwrap().iter();
        let on: Vec<_> = on
            .filter_map(|x| x.as_str()?.strip_prefix("top:"))
            .collect();
        assert_eq!(on, lco_core::avatar_wear::PRINTED);
    }
}
