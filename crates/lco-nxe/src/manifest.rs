//! The manifest Live works from. For NXE's own look it is `nxe/theme.toml` as it stands. For a theme of the Theme API it is that
//! theme's `theme.toml`; what the theme says nothing about comes from NXE's only where the host needs it to work: the rows of
//! Home, the words of the prompt bar, the pages there are, the settings of what the console does, and a guide for the overlay.
//! How NXE looks, moves and sounds is never handed to another theme.
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeSet;
use std::path::Path;
use toml::{Table, Value};

/// The `[[param]]` keys of NXE that say what the console does, not how NXE looks: the host acts on them by name, whatever theme is
/// shown. A theme that does not declare one gets NXE's, with the value the user chose there. A theme that declares it (with the
/// same option ids) has a value of its own. One it has no place for it names in `[settings] without` (1.49).
pub(crate) use lco_themes::vocab::CONSOLE_SETTINGS as CONSOLE_PARAMS;

/// The sounds the host plays that are not among the ten slots every theme has, and the one of the ten that is heard where a theme
/// has none of that name. (`page-in`, the breath after A or B, has none: the press was heard already.) `key` is a key of the
/// on-screen keyboard (1.49): a step in a list where the theme has no sound for it, as it always was. `home` (1.51) is the way from
/// a game to the console.
const STAND_IN: [(&str, &str); 5] = [
    ("accept-layer", "accept"),
    ("back-layer", "back"),
    ("home", "back"),
    ("key", "list-click"),
    ("list-click", "move"),
];

/// The pages the host opens only for a theme that says it has them (`[screens] pages`). Without this page Foyer shows a list in the
/// Settings, which every theme draws.
const ONLY_WHEN_SAID: [&str; 1] = ["updates"];

/// What Live reads for a theme of the Theme API.
pub(crate) struct Manifest {
    pub toml: Table,
    /// the keys of the parameters the theme declares itself: their values are kept for this theme alone
    pub own_params: BTreeSet<String>,
}

fn rows<'a>(t: &'a Table, k: &str) -> &'a [Value] {
    t.get(k)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
fn word<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str().filter(|w| !w.is_empty())
}

/// The manifest of the theme in `dir`, with what the host needs from NXE's (`nxe`, whose folder is `nxe_dir`).
pub(crate) fn of_theme(mut theme: Table, dir: &Path, nxe: &Table, nxe_dir: &Path) -> Manifest {
    let own_params: BTreeSet<String> = rows(&theme, "param")
        .iter()
        .filter_map(|p| word(p, "key").map(String::from))
        .collect();
    let without = theme.get("settings").and_then(|t| t.get("without"));
    let without = without.and_then(Value::as_array);
    let without: BTreeSet<&str> = without
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut params = rows(&theme, "param").to_vec();
    params.extend(
        rows(nxe, "param")
            .iter()
            .filter(|p| {
                word(p, "key").is_some_and(|k| {
                    CONSOLE_PARAMS.contains(&k) && !own_params.contains(k) && !without.contains(k)
                })
            })
            .cloned(),
    );
    theme.insert("param".into(), Value::Array(params));

    if rows(&theme, "channel").is_empty() {
        theme.insert("channel".into(), Value::Array(rows(nxe, "channel").into()));
    }
    if rows(&theme, "tip").is_empty() {
        let tips = rows(nxe, "tip").iter().map(|t| tip_from(t, nxe, nxe_dir));
        theme.insert("tip".into(), Value::Array(tips.collect()));
    }

    // word for word: a zone the theme names itself, the others as NXE says them
    let table = |t: &Table, k: &str| t.get(k).and_then(Value::as_table).cloned();
    let mut hints = table(nxe, "hints").unwrap_or_default();
    hints.extend(table(&theme, "hints").unwrap_or_default());
    theme.insert("hints".into(), Value::Table(hints));

    let mut screens = table(&theme, "screens").unwrap_or_default();
    if rows(&screens, "pages").is_empty()
        && let Some(n) = table(nxe, "screens")
    {
        let mut pages = rows(&n, "pages").to_vec();
        pages.retain(|p| p.as_str().is_none_or(|p| !ONLY_WHEN_SAID.contains(&p)));
        screens.insert("pages".into(), Value::Array(pages));
    }
    theme.insert("screens".into(), Value::Table(screens));

    // the guide over a game is something the console does, so there is always one
    let guide = |t: &Table, d: &Path| {
        let p = d.join(word(t.get("overlay")?, "file")?);
        p.is_file().then_some(p)
    };
    // its own file with what the theme says of it (1.49: `dim`, `cards`); NXE's as NXE has it
    let own = guide(&theme, dir).map(|p| (p, table(&theme, "overlay")));
    match own.or_else(|| Some((guide(nxe, nxe_dir)?, table(nxe, "overlay")))) {
        Some((p, says)) => {
            let mut says = says.unwrap_or_default();
            says.insert(
                "file".into(),
                Value::String(p.to_string_lossy().into_owned()),
            );
            theme.insert("overlay".into(), Value::Table(says));
        }
        None => {
            theme.remove("overlay");
        }
    }
    Manifest {
        toml: theme,
        own_params,
    }
}

/// A tip of NXE for another theme: its picture is a file of NXE's folder (or a slot of NXE that names one), so it is named by its
/// whole path.
fn tip_from(tip: &Value, nxe: &Table, nxe_dir: &Path) -> Value {
    let mut tip = tip.clone();
    let file = word(&tip, "picture").map(|p| {
        let slot = rows(nxe, "slot").iter().find(|s| word(s, "id") == Some(p));
        let rel = match slot {
            Some(s) => word(s, "fallback").unwrap_or_default(),
            None => p,
        };
        // a tip without a picture has none here either
        if rel.is_empty() {
            return String::new();
        }
        nxe_dir.join(rel).to_string_lossy().into_owned()
    });
    if let (Some(file), Some(t)) = (file, tip.as_table_mut()) {
        t.insert("picture".into(), Value::String(file));
    }
    tip
}

/// The slot that is asked for when the host plays `slot`: itself where the theme has a sound of that name, else the one of the ten
/// documented slots that stands in for it.
pub(crate) fn sound_slot<'a>(slot: &'a str, has: &BTreeSet<String>) -> &'a str {
    let mut now = slot;
    while !has.contains(now) {
        let Some((_, to)) = STAND_IN.iter().find(|(k, _)| *k == now) else {
            break;
        };
        now = to;
    }
    now
}

/// The names the theme has a sound for: `[sounds]` and the `[[slot]]`s of the kind sound.
pub(crate) fn sound_names(t: &Table) -> BTreeSet<String> {
    let table = t.get("sounds").and_then(Value::as_table);
    let slots = rows(t, "slot")
        .iter()
        .filter(|s| word(s, "kind") == Some("sound"))
        .filter_map(|s| word(s, "id").map(String::from));
    table
        .into_iter()
        .flat_map(|t| t.keys().cloned())
        .chain(slots)
        .collect()
}

/// What a theme is called: its name, or its id when it has none.
pub(crate) fn name(t: &Table) -> String {
    let one = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or_default().trim();
    match one("name") {
        "" => one("id").to_string(),
        n => n.to_string(),
    }
}

/// The rows of Settings, About for a theme of the Theme API: (label, words), from its own manifest. A row it says nothing for is
/// left out.
pub(crate) fn about(t: &Table) -> Vec<(String, String)> {
    let one = |k: &str| {
        let w = t.get(k).and_then(Value::as_str).unwrap_or_default();
        w.trim().to_string()
    };
    let authors: Vec<&str> = rows(t, "authors")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    // a family that comes in several weights is named once
    let mut fonts: Vec<String> = vec![];
    for f in rows(t, "font") {
        let licence = word(f, "spdx").or_else(|| word(f, "license"));
        let family = word(f, "family").unwrap_or_default();
        let w = [Some(family), licence].into_iter().flatten();
        let w = w.filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
        if !w.is_empty() && !fonts.contains(&w) {
            fonts.push(w);
        }
    }
    let name = name(t);
    [
        (name.as_str(), one("summary")),
        ("Version", one("version")),
        ("Made by", authors.join(", ")),
        ("Games", "From your Lutris library".into()),
        ("Artwork and sounds", one("assets_license")),
        ("Typeface", fonts.join("; ")),
        ("Licence", one("license")),
    ]
    .into_iter()
    .filter(|(l, w)| !l.is_empty() && !w.is_empty())
    .map(|(l, w)| (l.to_string(), w))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn nxe() -> (Table, PathBuf) {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe");
        let t = std::fs::read_to_string(d.join("theme.toml")).unwrap();
        (toml::from_str(&t).unwrap(), d)
    }
    fn keys(t: &Table, k: &str, name: &str) -> Vec<String> {
        rows(t, k)
            .iter()
            .filter_map(|v| word(v, name).map(String::from))
            .collect()
    }

    #[test]
    fn a_theme_that_says_nothing_gets_what_the_host_needs_and_none_of_the_look() {
        let (nxe, d) = nxe();
        let tmp = tempfile::tempdir().unwrap();
        let m = of_theme(Table::new(), tmp.path(), &nxe, &d);
        assert!(m.own_params.is_empty());
        assert_eq!(
            keys(&m.toml, "channel", "id"),
            keys(&nxe, "channel", "id"),
            "the rows of Home"
        );
        assert_eq!(keys(&m.toml, "tip", "id"), keys(&nxe, "tip", "id"));
        // NXE's pages, without the one a theme has to name itself
        let (got, all) = (
            m.toml["screens"]["pages"].as_array().unwrap(),
            nxe["screens"]["pages"].as_array().unwrap(),
        );
        let wanted: Vec<_> = (all.iter())
            .filter(|p| p.as_str() != Some("updates"))
            .collect();
        assert_eq!(got.iter().collect::<Vec<_>>(), wanted);
        assert_eq!(got.len() + 1, all.len());
        assert_eq!(m.toml["hints"], nxe["hints"]);
        for look in [
            "design", "tokens", "motion", "sounds", "slot", "assets", "avatar", "input", "version",
            "name",
        ] {
            assert!(nxe.contains_key(look) || look == "assets", "{look}");
            assert!(!m.toml.contains_key(look), "{look} is NXE's own");
        }
        // NXE's guide, by its whole path
        let guide = PathBuf::from(m.toml["overlay"]["file"].as_str().unwrap());
        assert_eq!(guide, d.join(nxe["overlay"]["file"].as_str().unwrap()));
        assert!(guide.is_file());
    }

    #[test]
    fn the_pictures_of_the_tips_that_are_handed_on_are_there() {
        let (nxe, d) = nxe();
        let tmp = tempfile::tempdir().unwrap();
        let m = of_theme(Table::new(), tmp.path(), &nxe, &d);
        for p in keys(&m.toml, "tip", "picture") {
            assert!(p.is_empty() || Path::new(&p).is_file(), "{p}");
        }
        // a slot with a file, a file, a slot that waits for the user's own picture
        let nxe: Table = toml::from_str(
            "[[tip]]\nid = \"a\"\npicture = \"slot-a\"\n[[tip]]\nid = \"b\"\npicture = \"art/b.png\"\n[[tip]]\nid = \"c\"\npicture = \"slot-c\"\n\
             [[slot]]\nid = \"slot-a\"\nkind = \"picture\"\nfallback = \"art/a.png\"\n[[slot]]\nid = \"slot-c\"\nkind = \"picture\"\n",
        )
        .unwrap();
        let m = of_theme(Table::new(), tmp.path(), &nxe, Path::new("/x/nxe"));
        assert_eq!(
            keys(&m.toml, "tip", "picture"),
            ["/x/nxe/art/a.png", "/x/nxe/art/b.png"]
        );
        assert_eq!(word(&rows(&m.toml, "tip")[2], "picture"), None);
    }

    #[test]
    fn what_a_theme_says_itself_stands() {
        let (nxe, d) = nxe();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("overlay")).unwrap();
        std::fs::write(tmp.path().join("overlay/overlay.slint"), "").unwrap();
        let theme: Table = toml::from_str(
            r##"
            name = "Mine"
            [overlay]
            file = "overlay/overlay.slint"
            cards = true
            [screens]
            implemented = ["home"]
            pages = ["group"]
            [tokens]
            accent = "#123456"
            [[channel]]
            id = "recent"
            items = ["recent:9"]
            [[tip]]
            id = "own"
            picture = "assets/own.png"
            [[param]]
            key = "game-art"
            kind = "select"
            default = "rows"
            [[param]]
            key = "glow"
            kind = "toggle"
            default = true
            [[hints.rows]]
            key = "a"
            label = "Open"
            "##,
        )
        .unwrap();
        let m = of_theme(theme, tmp.path(), &nxe, &d);
        assert_eq!(keys(&m.toml, "channel", "id"), ["recent"]);
        assert_eq!(keys(&m.toml, "tip", "picture"), ["assets/own.png"]);
        assert_eq!(
            rows(m.toml["screens"].as_table().unwrap(), "pages").len(),
            1
        );
        assert_eq!(m.toml["tokens"]["accent"].as_str(), Some("#123456"));
        assert_eq!(
            m.toml["overlay"]["file"].as_str(),
            tmp.path().join("overlay/overlay.slint").to_str()
        );
        assert_eq!(m.toml["overlay"]["cards"].as_bool(), Some(true));
        // a theme whose file is not there gets NXE's guide, and that one draws no cards
        let lost: Table = toml::from_str("[overlay]\nfile = \"gone.slint\"\ncards = true").unwrap();
        let lost = of_theme(lost, tmp.path(), &nxe, &d);
        assert_eq!(
            lost.toml["overlay"].get("cards"),
            nxe["overlay"].get("cards")
        );
        // its own parameters first; what the console does follows, each key once
        assert_eq!(
            m.own_params,
            BTreeSet::from(["game-art".into(), "glow".into()])
        );
        let k = keys(&m.toml, "param", "key");
        assert_eq!(k[..2], ["game-art", "glow"]);
        assert_eq!(k.len(), 1 + CONSOLE_PARAMS.len(), "{k:?}");
        assert_eq!(k.iter().collect::<BTreeSet<_>>().len(), k.len());
        assert!(!k.iter().any(|k| k == "backdrop" || k == "floor-tint"));
        // its words for the zone it names, NXE's for the others
        assert_eq!(m.toml["hints"]["rows"][0]["label"].as_str(), Some("Open"));
        let zones = nxe["hints"].as_table().unwrap();
        let other = zones.keys().find(|k| *k != "rows").unwrap();
        assert_eq!(m.toml["hints"][other], zones[other]);
    }

    /// 1.49: a setting that would change nothing in the theme is not asked for. Its own one of that name stays.
    #[test]
    fn a_theme_leaves_out_the_settings_it_has_no_place_for() {
        let (nxe, d) = nxe();
        let t = r#"
            [settings]
            without = ["category-deck", "welcome", "game-art", "backdrop"]
            [[param]]
            key = "game-art"
            kind = "toggle"
        "#;
        let m = of_theme(toml::from_str(t).unwrap(), &d, &nxe, &d);
        let k = keys(&m.toml, "param", "key");
        assert_eq!(k[0], "game-art");
        assert_eq!(k.len(), CONSOLE_PARAMS.len() - 2, "{k:?}");
        assert!(!k.iter().any(|k| k == "category-deck" || k == "welcome"));
    }

    #[test]
    fn the_about_page_says_what_the_manifest_says() {
        let t: Table = toml::from_str(
            r#"
            id = "mine"
            name = "Mine"
            summary = "A quiet look"
            version = "0.3.0"
            authors = ["A", "B"]
            license = "GPL-3.0-only"
            [[font]]
            family = "Noto Sans"
            file = "fonts/a.ttf"
            spdx = "OFL-1.1"
            [[font]]
            family = "Noto Sans"
            file = "fonts/b.ttf"
            spdx = "OFL-1.1"
            "#,
        )
        .unwrap();
        let l = about(&t);
        let l: Vec<_> = l.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(
            l,
            [
                ("Mine", "A quiet look"),
                ("Version", "0.3.0"),
                ("Made by", "A, B"),
                ("Games", "From your Lutris library"),
                ("Typeface", "Noto Sans, OFL-1.1"),
                ("Licence", "GPL-3.0-only"),
            ]
        );
        assert_eq!(
            about(&Table::new()).len(),
            1,
            "a manifest that says nothing"
        );
    }

    #[test]
    fn a_guide_that_is_not_there_is_not_named() {
        let (nxe, d) = nxe();
        let tmp = tempfile::tempdir().unwrap();
        let theme: Table = toml::from_str("[overlay]\nfile = \"overlay/gone.slint\"\n").unwrap();
        let m = of_theme(theme, tmp.path(), &nxe, &d);
        assert!(m.toml["overlay"]["file"].as_str().unwrap().contains("nxe"));
        let m = of_theme(Table::new(), tmp.path(), &Table::new(), tmp.path());
        assert!(!m.toml.contains_key("overlay"));
    }

    /// A key the host asks for by name and that is on neither list would be off in every other theme, without a word.
    #[test]
    fn every_parameter_the_host_acts_on_is_the_consoles() {
        let (nxe, _) = nxe();
        let of_nxe = keys(&nxe, "param", "key");
        for k in CONSOLE_PARAMS {
            assert!(of_nxe.iter().any(|x| x == k), "{k} is no parameter of NXE");
        }
        let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut seen = BTreeSet::new();
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs")
                    && !p.to_string_lossy().contains("tests")
                {
                    let t = std::fs::read_to_string(&p).unwrap();
                    for x in t.split(".value(\"").skip(1) {
                        seen.insert(x.split('"').next().unwrap_or_default().to_string());
                    }
                }
            }
        }
        assert!(seen.contains("game-art") && seen.len() > 5, "{seen:?}");
        for k in seen.iter().filter(|k| of_nxe.contains(k)) {
            assert!(CONSOLE_PARAMS.contains(&k.as_str()), "{k}");
        }
    }

    #[test]
    fn a_theme_with_the_ten_sounds_hears_them_where_the_host_plays_its_own() {
        let ten = BTreeSet::from(["accept".to_string(), "back".into(), "move".into()]);
        assert_eq!(sound_slot("accept", &ten), "accept");
        assert_eq!(sound_slot("accept-layer", &ten), "accept");
        assert_eq!(sound_slot("back-layer", &ten), "back");
        assert_eq!(sound_slot("list-click", &ten), "move");
        assert_eq!(sound_slot("key", &ten), "move");
        assert_eq!(sound_slot("page-in", &ten), "page-in");
        assert_eq!(sound_slot("unheard-of", &ten), "unheard-of");
        let more = BTreeSet::from(["accept".to_string(), "accept-layer".into()]);
        assert_eq!(sound_slot("accept-layer", &more), "accept-layer");
        // NXE has every one of them itself
        let (nxe, _) = nxe();
        let has = sound_names(&nxe);
        for (k, _) in STAND_IN {
            assert_eq!(sound_slot(k, &has), k);
        }
        for k in ["launch", "favourite", "capture"] {
            assert!(has.contains(k), "{k}");
        }
    }
}
