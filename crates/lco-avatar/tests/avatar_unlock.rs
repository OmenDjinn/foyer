//! What the user has yet to earn: it can be tried on, but nothing gives it to him; and the tee in the
//! colours of his game.
use lco_avatar::builtin;
use lco_avatar::cast::*;
use lco_avatar::choices::{Look, Rows, Saved};
use lco_avatar::presets;
use lco_avatar::still::Spec;
use serde_json::json;

fn known() -> Cast {
    let mut c = Cast::new();
    c.folder(vec![], None);
    c.jobs.clear();
    c
}
fn pairs(l: &[(&str, &str)]) -> Vec<(String, String)> {
    l.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}
fn worn(s: Option<Spec>) -> Look {
    s.and_then(|s| s.look).expect("a look")
}

/// The real rows stand in for what is locked: a hat, a colour, and what is on in half of all looks.
const SHUT: [(&str, &str); 4] = [
    ("hat", "cap"),
    ("scarf-color", "navy"),
    ("top", "tee"),
    ("bottom-color", "black"),
];

#[test]
fn avatar_unlock_a_locked_choice_is_shown_and_not_given() {
    let mut c = known();
    c.lock(pairs(&SHUT));
    c.form_open();
    assert!(c.form_set("hat", "beanie"));
    let before = worn(c.spec("me"));
    // the tile shows it
    assert_eq!(worn(c.spec("try:hat=cap")).0["hat"], "cap");
    assert!(c.shut("hat", "cap") && !c.shut("hat", "beanie") && !c.shut("top-color", "cap"));
    // a press does nothing
    assert!(!c.form_set("hat", "cap"));
    assert_eq!(worn(c.spec("me")), before);
    c.form_reset();
    assert_eq!(worn(c.spec("me")), builtin::rows().usual());
    // once it is earned it goes on
    c.lock(vec![]);
    assert!(c.form_set("hat", "cap"));
    assert_eq!(worn(c.spec("me")).0["hat"], "cap");
}

#[test]
fn avatar_unlock_random_never_gives_a_locked_choice() {
    let rows = builtin::rows();
    let shut = pairs(&SHUT);
    let (mut free, mut c) = (known(), known());
    c.lock(shut.clone());
    let mut came = [0; SHUT.len()];
    for seed in 0..4000u64 {
        free.form_random(seed);
        c.form_random(seed);
        let (any, got) = (worn(free.spec("me")), worn(c.spec("me")));
        for (i, (row, choice)) in SHUT.iter().enumerate() {
            came[i] += usize::from(any.0[*row] == *choice);
            assert_ne!(got.0[*row], *choice, "seed {seed}");
        }
        // everything else of the figure is as it would have been
        for r in rows
            .rows
            .iter()
            .filter(|r| SHUT.iter().all(|s| s.0 != r.id))
        {
            assert_eq!(any.0[&r.id], got.0[&r.id], "seed {seed}");
        }
        assert_eq!(rows.clean(&got), got);
    }
    // the test would say nothing if the dice never fell on them
    assert!(came.iter().all(|n| *n > 100), "{came:?}");
}

#[test]
fn avatar_unlock_a_ready_made_figure_has_no_locked_choice() {
    let rows = builtin::rows();
    let shut = pairs(&SHUT);
    let mut c = known();
    c.lock(shut.clone());
    let has = |l: &Look| shut.iter().any(|(r, k)| l.0.get(r) == Some(k));
    let mut some = 0;
    for p in builtin::presets()
        .iter()
        .chain(&presets::set(rows, 1))
        .chain(&presets::set(rows, 2))
    {
        let id = format!("preset:{}", p.id);
        let shown = worn(c.spec(&id));
        some += usize::from(has(&p.look));
        assert!(!has(&shown), "{id}");
        // who takes it wears what was shown
        c.press(1.0);
        let mut taken = c.clone();
        match taken.choose(&id, 1.0) {
            Chose::Done => {}
            Chose::Ask => assert!(taken.answer(true)),
            _ => panic!("{id}"),
        }
        assert_eq!(worn(taken.spec("me")), shown, "{id}");
    }
    assert!(some > 3, "{some} of the figures had one on");
}

#[test]
fn avatar_unlock_a_look_that_has_it_on_keeps_it() {
    let rows = builtin::rows();
    let old = "use = \"look\"\nmade = true\n[look]\nhat = \"cap\"\nhair-color = \"black\"\n";
    let old = Saved::parse(old, rows);
    assert_eq!(old.now.look.0["hat"], "cap");
    let mut c = Cast::new();
    c.lock(pairs(&SHUT));
    c.folder(vec![], Some(old.clone()));
    c.jobs.clear();
    assert_eq!(worn(c.spec("me")), old.now.look);
    // the form opens on it, and everything else can be changed
    c.form_open();
    assert!(!c.form_changed() && !c.shut("hat", "cap"));
    assert!(c.form_set("top-color", "red"));
    assert_eq!(worn(c.spec("me")).0["hat"], "cap");
    // another hat, and back: nothing was lost by looking
    assert!(c.form_set("hat", "beanie") && !c.shut("hat", "cap"));
    assert!(c.form_set("hat", "cap") && c.form_save_at(5));
    assert_eq!(worn(c.spec("me")).0["hat"], "cap");
    // the others are locked all the same
    c.form_open();
    assert!(!c.form_set("scarf-color", "navy"));
    // Save without it, and it is locked like any other
    assert!(c.form_set("hat", "none") && c.form_save_at(6));
    c.form_close();
    c.form_open();
    assert!(c.shut("hat", "cap") && !c.form_set("hat", "cap"));
    // a look of the past still has what it was made with
    assert!((0..3).any(|i| {
        c.spec(&format!("past:{i}"))
            .is_some_and(|s| worn(Some(s)).0["hat"] == "cap")
    }));
}

#[test]
fn avatar_unlock_the_usual_choice_takes_the_place() {
    let rows = Rows::parse(
        &json!({ "slots": ["scarf"], "rows": [
            { "id": "hat", "label": "Hat", "usual": "none",
              "choices": [{ "id": "crown", "label": "Crown" }, { "id": "none", "label": "None" }] },
            { "id": "scarf-color", "label": "Colour", "slot": "scarf", "usual": "red",
              "choices": [{ "id": "red", "label": "Red" }, { "id": "gold", "label": "Gold" }] },
        ] })
        .to_string(),
    )
    .expect("rows");
    let l = |a: &str, b: &str| {
        Look(
            pairs(&[("hat", a), ("scarf-color", b)])
                .into_iter()
                .collect(),
        )
    };
    let shut = pairs(&[
        ("hat", "crown"),
        ("scarf-color", "gold"),
        ("prop", "nothing"),
    ]);
    assert_eq!(rows.without(&l("crown", "gold"), &shut), l("none", "red"));
    assert_eq!(
        rows.without(&l("crown", "gold"), &shut[..1]),
        l("none", "gold")
    );
    assert_eq!(rows.without(&l("crown", "gold"), &[]), l("crown", "gold"));
    // a colour that is typed in is not the locked one
    assert_eq!(
        rows.without(&l("none", "#ffd700"), &shut),
        l("none", "#ffd700")
    );
    // a row that is missing stays missing
    assert_eq!(rows.without(&Look::default(), &shut), Look::default());
}

#[test]
fn avatar_unlock_the_fan_tee_has_the_colours_of_the_game() {
    let rows = Rows::parse(
        &json!({ "slots": ["top", "top2"], "rows": [
            { "id": "top", "label": "Top",
              "choices": [{ "id": "tee", "label": "Tee" }, { "id": "fan", "label": "Fan tee" }] },
            { "id": "top-color", "label": "Colour", "slot": "top",
              "choices": [{ "id": "red", "label": "Red", "color": "#aa0000", "colors": { "top": "#aa0000" } }] },
            { "id": "top-trim", "label": "Trim", "slot": "top2",
              "choices": [{ "id": "matching", "label": "Matching" },
                          { "id": "white", "label": "White", "colors": { "top2": "#ffffff" } }] },
        ] })
        .to_string(),
    )
    .expect("rows");
    let l = |a: &[(&str, &str)]| Look(pairs(a).into_iter().collect());
    let game = ["#123456".to_string(), "#fedcba".to_string()];
    let fan = l(&[("top", "fan"), ("top-color", "red")]);
    let on = rows.worn(&tinted(&rows, fan.clone(), Some(&game)));
    assert_eq!(
        (on.colors["top"].as_str(), on.colors["top2"].as_str()),
        ("#123456", "#fedcba")
    );
    // his own trim stays
    let his = l(&[("top", "fan"), ("top-trim", "white")]);
    let on = rows.worn(&tinted(&rows, his, Some(&game)));
    assert_eq!(
        (on.colors["top"].as_str(), on.colors["top2"].as_str()),
        ("#123456", "#ffffff")
    );
    // another top, or no game: as it was
    let tee = l(&[("top", "tee"), ("top-color", "red")]);
    assert_eq!(tinted(&rows, tee.clone(), Some(&game)), tee);
    assert_eq!(tinted(&rows, fan.clone(), None), fan);
}

/// The colours are in what is drawn and never in what is kept.
#[test]
fn avatar_unlock_the_colours_of_the_game_are_not_kept() {
    let mut c = known();
    c.fan(Some(["#123456".into(), "#fedcba".into()]));
    assert_eq!(worn(c.spec("try:top=fan")).0["slot:top"], "#123456");
    c.form_open();
    assert!(c.form_set("top", "fan"));
    assert_eq!(worn(c.spec("me")).0["slot:top"], "#123456");
    assert!(c.form_save_at(9));
    c.form_close();
    assert_eq!(worn(c.spec("me")).0["slot:top"], "#123456");
    for j in &c.jobs {
        assert!(!format!("{j:?}").contains("123456"));
    }
}
