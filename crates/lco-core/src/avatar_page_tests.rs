use super::*;

fn own(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn ids(c: &[FigureCard]) -> Vec<&str> {
    c.iter().map(|c| c.id.as_str()).collect()
}

/// The theme's old row: `own[0]`, `own[1 + made..]`, then new, past, own.
#[test]
fn the_row_has_the_figure_in_use_the_files_and_three_fixed_cards() {
    let o = own(&[("me", "You"), ("file:a", "Runner"), ("file:b", "Pilot")]);
    let c = figure_cards(&o, 0, None, 0, None);
    assert_eq!(ids(&c), ["me", "file:a", "file:b", "new", "past", "own"]);
    assert_eq!(c[0].kind, "me");
    assert_eq!(c[0].action, "editor");
    assert_eq!(c[0].line, "In use");
    assert_eq!(c[1].kind, "file");
    assert_eq!(c[1].action, "choose");
    assert_eq!(c[1].line, "Your file");
    assert_eq!(c[1].figure, "file:a");
    // the three fixed cards say "Your file" under them as the old card face did, and kind is their id
    assert_eq!(
        c[3..]
            .iter()
            .map(|c| (c.kind.as_str(), c.action.as_str(), c.label.as_str()))
            .collect::<Vec<_>>(),
        [
            ("new", "first", "New avatar"),
            ("past", "creations", "Past creations"),
            ("own", "own-file", "Use your own file")
        ]
    );
    assert!(
        c[3..]
            .iter()
            .all(|c| c.line == "Your file" && c.figure.is_empty())
    );
}

#[test]
fn the_looks_the_user_made_are_left_out_of_the_row() {
    let o = own(&[
        ("me", "You"),
        ("past:1", "Look 1"),
        ("past:2", "Look 2"),
        ("file:a", "Runner"),
    ]);
    // none made: every own entry stands
    assert_eq!(
        ids(&figure_cards(&o, 0, None, 0, None)),
        ["me", "past:1", "past:2", "file:a", "new", "past", "own"]
    );
    // one: own[1] goes
    assert_eq!(
        ids(&figure_cards(&o, 1, None, 0, None)),
        ["me", "past:2", "file:a", "new", "past", "own"]
    );
    // two: both go
    assert_eq!(
        ids(&figure_cards(&o, 2, None, 0, None)),
        ["me", "file:a", "new", "past", "own"]
    );
    // more than there are: all but "me" go (made is held to own.length - 1)
    assert_eq!(
        ids(&figure_cards(&o, 9, None, 0, None)),
        ["me", "new", "past", "own"]
    );
}

#[test]
fn no_figure_of_ones_own_leaves_the_three_fixed_cards() {
    assert_eq!(
        ids(&figure_cards(&[], 0, None, 0, None)),
        ["new", "past", "own"]
    );
}

#[test]
fn the_past_card_counts_the_creations_and_stands_one_in_front() {
    let o = own(&[("me", "You")]);
    let c = |n, first| figure_cards(&o, 0, first, n, None)[2].clone();
    assert_eq!(
        (c(0, None).number.as_str(), c(0, None).figure.as_str()),
        ("", "")
    );
    // an empty list shows no figure even when told one
    assert_eq!(c(0, Some("past:1")).figure, "");
    assert_eq!(
        (
            c(1, Some("past:1")).number.as_str(),
            c(1, Some("past:1")).figure.as_str()
        ),
        ("1 avatar", "past:1")
    );
    assert_eq!(c(7, Some("past:7")).number, "7 avatars");
}

#[test]
fn the_first_fact_stands_on_the_figure_in_use_only() {
    let o = own(&[("me", "You"), ("file:a", "Runner")]);
    let c = figure_cards(&o, 0, None, 0, Some(("games", "12 games")));
    assert_eq!(
        (c[0].number.as_str(), c[0].number_key.as_str()),
        ("12 games", "games")
    );
    assert_eq!((c[1].number.as_str(), c[1].number_key.as_str()), ("", ""));
    let c = figure_cards(&o, 0, None, 0, None);
    assert_eq!((c[0].number.as_str(), c[0].number_key.as_str()), ("", ""));
}

/// The rows of the form with what they have.
fn rows(spec: &[(&'static str, &'static str)]) -> Vec<EditRow<'static>> {
    spec.iter()
        .map(|&(id, chosen)| EditRow {
            id,
            kind: "choice",
            chosen,
            idle: false,
        })
        .collect()
}

const COLOURS: &[&str] = &["matching", "red"];
const PATTERNS: &[&str] = &["plain", "dots"];

/// The whole form as rows.json will list it when the prints and the costumes are in: 40 rows, each with choices that matter
/// here (the first is the usual one).
const FORM: [(&str, &[&str]); 40] = [
    ("body", &["a", "b"]),
    ("height", &["usual", "tall"]),
    ("width", &["usual", "slim"]),
    ("head", &["usual", "small"]),
    ("skin", &["fair", "dark"]),
    ("hair", &["crop", "bob"]),
    ("hair-color", &["brown", "red"]),
    (
        "hat",
        &[
            "none", "cap", "beanie", "bucket", "helmet", "ninja", "party",
        ],
    ),
    ("hat-color", COLOURS),
    ("hat-trim", COLOURS),
    ("eyes", &["round", "wide"]),
    ("brows", &["soft", "thick"]),
    ("mouth", &["smile", "wide"]),
    ("nose", &["usual", "small"]),
    ("ears", &["usual", "small"]),
    ("face-shape", &["soft", "long"]),
    ("marks", &["none", "stubble"]),
    (
        "outfit",
        &["none", "dress", "robe", "astronaut", "pirate", "ninja"],
    ),
    ("outfit-color", COLOURS),
    ("outfit-trim", COLOURS),
    (
        "top",
        &[
            "hoodie", "tee", "tank", "hood", "poncho", "trench", "jacket", "fan",
        ],
    ),
    ("top-color", COLOURS),
    ("top-trim", COLOURS),
    ("top-pattern", PATTERNS),
    ("print", &["usual", "none", "star"]),
    ("bottom", &["jeans", "shorts", "skirt", "overalls"]),
    ("bottom-color", COLOURS),
    ("bottom-trim", COLOURS),
    ("bottom-pattern", PATTERNS),
    ("shoes", &["sneakers", "boots"]),
    ("shoe-color", &["usual", "red"]),
    ("scarf", &["none", "wrap", "cape"]),
    ("scarf-color", COLOURS),
    ("scarf-trim", COLOURS),
    ("bag", &["none", "satchel"]),
    ("bag-color", COLOURS),
    ("bag-trim", COLOURS),
    ("prop", &["none", "mug"]),
    ("prop-color", COLOURS),
    ("glasses", &["none", "glasses", "headphones", "both"]),
];

/// The form with its two buttons; `worn` says what differs from the usual.
fn form(worn: &[(&'static str, &'static str)]) -> Vec<EditRow<'static>> {
    for (id, choice) in worn {
        let row = FORM.iter().find(|r| r.0 == *id).expect("a row");
        assert!(row.1.contains(choice), "{id}={choice}");
    }
    let mut v: Vec<_> = FORM
        .iter()
        .map(|(id, all)| EditRow {
            id,
            kind: "choice",
            chosen: worn.iter().find(|w| w.0 == *id).map_or(all[0], |w| w.1),
            idle: false,
        })
        .collect();
    v.extend(["random", "reset"].map(|id| EditRow {
        id,
        kind: "button",
        chosen: "",
        idle: false,
    }));
    v
}

/// The ids of the rows in the grid of a card.
fn grid(rows: &[EditRow<'static>], card: usize) -> Vec<&'static str> {
    edit_plan(rows).cards[card]
        .parts
        .iter()
        .map(|&i| rows[i].id)
        .collect()
}

/// What the plan says of a row: (closed, why).
fn state(rows: &[EditRow], id: &str) -> (bool, &'static str) {
    let p = edit_plan(rows);
    let at = rows.iter().position(|r| r.id == id).expect("a row");
    (p.closed[at], p.why[at])
}

const FACES: [&str; 14] = [
    "body",
    "height",
    "width",
    "head",
    "skin",
    "hair",
    "hair-color",
    "eyes",
    "brows",
    "mouth",
    "nose",
    "ears",
    "face-shape",
    "marks",
];

#[test]
fn a_full_form_has_eight_cards() {
    let p = edit_plan(&form(&[]));
    assert_eq!(
        p.cards
            .iter()
            .map(|c| (
                c.id.as_str(),
                c.label.as_str(),
                c.action.as_str(),
                c.sign.as_str(),
                c.enabled
            ))
            .collect::<Vec<_>>(),
        [
            ("face", "Face and body", "parts", "", true),
            ("clothes", "Clothes", "parts", "", true),
            ("extras", "Extras", "parts", "", true),
            ("random", "Surprise me", "", "", true),
            ("reset", "Start again", "", "restart", true),
            ("own-file", "Your own file", "", "add", true),
            ("first", "Another avatar", "page", "", true),
            ("save", "Save and leave", "save", "", true),
        ]
    );
    assert_eq!(
        p.cards.iter().map(|c| c.mirrored).collect::<Vec<_>>(),
        [false, true, true, false, false, false, false, false]
    );
    assert_eq!(p.start, 0);
}

#[test]
fn a_figure_in_its_usual_things_has_short_grids() {
    let f = form(&[]);
    assert_eq!(grid(&f, 0), FACES);
    assert_eq!(
        grid(&f, 1),
        [
            "outfit",
            "top",
            "top-color",
            "top-pattern",
            "print",
            "top-trim",
            "bottom",
            "bottom-color",
            "bottom-pattern",
            "bottom-trim",
            "shoes",
            "shoe-color"
        ]
    );
    // nothing is put on: five items, no colour of a thing that is not there
    assert_eq!(grid(&f, 2), ["hat", "scarf", "bag", "glasses", "prop"]);
}

#[test]
fn with_everything_on_each_colour_follows_its_item() {
    let f = form(&[
        ("hat", "cap"),
        ("scarf", "cape"),
        ("bag", "satchel"),
        ("prop", "mug"),
        ("glasses", "glasses"),
    ]);
    assert_eq!(
        grid(&f, 2),
        [
            "hat",
            "hat-color",
            "hat-trim",
            "scarf",
            "scarf-color",
            "scarf-trim",
            "bag",
            "bag-color",
            "bag-trim",
            "glasses",
            "prop",
            "prop-color"
        ]
    );
    // every row of the form is in one grid and in one only
    let mut all: Vec<_> = (0..3).flat_map(|c| grid(&f, c)).collect();
    all.extend(["outfit-color", "outfit-trim"]);
    all.sort_unstable();
    let mut want: Vec<_> = FORM.iter().map(|r| r.0).collect();
    want.sort_unstable();
    assert_eq!(all, want);
}

#[test]
fn a_costume_closes_the_top_and_the_bottom_and_what_belongs_to_them_goes() {
    let f = form(&[("outfit", "robe")]);
    assert_eq!(
        grid(&f, 1),
        [
            "outfit",
            "outfit-color",
            "outfit-trim",
            "top",
            "bottom",
            "shoes",
            "shoe-color"
        ]
    );
    for id in ["top", "bottom"] {
        assert_eq!(state(&f, id), (true, "Hidden by the costume"), "{id}");
    }
    assert_eq!(state(&f, "shoes"), (false, ""));
    assert_eq!(state(&f, "outfit"), (false, ""));
    // off again: all is back
    assert_eq!(grid(&form(&[]), 1).len(), 12);
}

#[test]
fn a_hood_that_is_up_closes_the_hat_and_the_hair() {
    let f = form(&[("top", "hood"), ("hat", "cap"), ("glasses", "both")]);
    assert_eq!(state(&f, "hat"), (true, "Hidden by the hood"));
    assert_eq!(state(&f, "hair"), (true, "Hidden by the hood"));
    // the glasses still show, so their row stays open; it says what does not
    assert_eq!(
        state(&f, "glasses"),
        (false, "The hood hides the headphones")
    );
    assert_eq!(grid(&f, 2), ["hat", "scarf", "bag", "glasses", "prop"]);
    // the colour of the hair is the colour of the brows
    assert_eq!(grid(&f, 0), FACES);
    // a hood under a costume is not worn and hides nothing
    let f = form(&[("top", "hood"), ("hat", "cap"), ("outfit", "pirate")]);
    assert_eq!(state(&f, "hat"), (false, ""));
    assert_eq!(state(&f, "hair"), (false, ""));
    assert!(grid(&f, 2).contains(&"hat-color"));
}

#[test]
fn hats_hide_the_headphones_and_some_the_hair() {
    assert_eq!(
        state(
            &form(&[("hat", "cap"), ("glasses", "headphones")]),
            "glasses"
        ),
        (false, "The hat hides the headphones")
    );
    assert_eq!(
        state(
            &form(&[("top", "hood"), ("glasses", "headphones")]),
            "glasses"
        ),
        (false, "The hood hides the headphones")
    );
    assert_eq!(
        state(&form(&[("glasses", "headphones")]), "glasses"),
        (false, "")
    );
    assert_eq!(state(&form(&[("hat", "cap")]), "hair"), (false, ""));
    assert_eq!(
        state(&form(&[("hat", "helmet")]), "hair"),
        (true, "Hidden by the helmet")
    );
    assert_eq!(
        state(&form(&[("hat", "ninja")]), "hair"),
        (true, "Hidden by the mask")
    );
}

#[test]
fn a_poncho_hides_the_bag_and_a_long_coat_the_short_bottoms() {
    let f = form(&[("top", "poncho"), ("bag", "satchel")]);
    assert_eq!(state(&f, "bag"), (true, "Hidden by the poncho"));
    assert!(!grid(&f, 2).contains(&"bag-color"));
    // a scarf has its second colour at its ends
    let under = |scarf| grid(&form(&[("top", "poncho"), ("scarf", scarf)]), 2);
    assert!(under("wrap").contains(&"scarf-color") && !under("wrap").contains(&"scarf-trim"));
    assert!(under("cape").contains(&"scarf-trim"));
    // jeans show under the coat, a skirt does not: the row stays open, for one can choose the jeans
    let f = form(&[("top", "trench"), ("bottom", "skirt")]);
    assert_eq!(state(&f, "bottom"), (false, "The coat hides the skirt"));
    assert!(!grid(&f, 1).contains(&"bottom-color"));
    let f = form(&[("top", "trench")]);
    assert_eq!(state(&f, "bottom"), (false, ""));
    assert!(grid(&f, 1).contains(&"bottom-color"));
}

/// "Hidden by ..." is said of a whole row, which is closed then. An open row says what of it does not show.
#[test]
fn only_a_closed_row_says_that_it_is_hidden() {
    for c in &crate::avatar_wear::COVERS {
        assert_eq!(
            c.says.starts_with("Hidden by "),
            c.of.is_empty(),
            "{}: {}",
            c.row,
            c.says
        );
    }
}

/// What only the host knows to change nothing leaves its grid too, and nothing else moves.
#[test]
fn a_row_that_the_host_calls_idle_leaves_its_grid() {
    let mut f = form(&[("top", "fan")]);
    let mut want = grid(&f, 1);
    assert!(want.contains(&"top-color") && want.contains(&"top-trim"));
    f.iter_mut().find(|r| r.id == "top-color").unwrap().idle = true;
    want.retain(|id| *id != "top-color");
    assert_eq!(grid(&f, 1), want);
}

#[test]
fn a_second_colour_and_a_print_are_there_only_when_they_show() {
    let has = |worn: &[(&'static str, &'static str)], id: &str| grid(&form(worn), 1).contains(&id);
    // a tank top is of one colour; a pattern or a print brings the second
    assert!(!has(&[("top", "tank")], "top-trim"));
    assert!(has(&[("top", "tank"), ("top-pattern", "dots")], "top-trim"));
    assert!(has(&[("top", "tank"), ("print", "star")], "top-trim"));
    // a T-shirt has it in its print only
    assert!(has(&[("top", "tee")], "top-trim"));
    assert!(!has(&[("top", "tee"), ("print", "none")], "top-trim"));
    assert!(has(
        &[("top", "tee"), ("print", "none"), ("top-pattern", "dots")],
        "top-trim"
    ));
    assert!(has(&[("top", "jacket"), ("print", "none")], "top-trim"));
    for (top, print) in [
        ("tee", true),
        ("tank", true),
        ("hoodie", true),
        ("hood", true),
        ("jacket", false),
        ("poncho", false),
        ("fan", false),
    ] {
        assert_eq!(has(&[("top", top)], "print"), print, "{top}");
    }
    // the bib of the overalls lies over a T-shirt's chosen print, and the T-shirt has nothing else in that colour
    let bib = [("top", "tee"), ("bottom", "overalls"), ("print", "star")];
    assert!(!has(&bib, "top-trim") && has(&bib, "print"));
    assert!(has(&bib[..2], "top-trim"));
    assert!(has(
        &[("top", "tank"), ("bottom", "overalls"), ("print", "star")],
        "top-trim"
    ));
    // a print that the top cannot have brings no second colour, but such a top has its own
    assert!(has(&[("top", "jacket"), ("print", "star")], "top-trim"));
}

/// The cursor stands on a row of a grid while its choices are tried: whatever is chosen, the row stays in its place.
#[test]
fn no_choice_moves_the_row_that_it_is_made_in() {
    let mut worn: Vec<(&'static str, &'static str)> = vec![];
    let mut dice = 7u32;
    let mut roll = |n: usize| {
        dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        (dice >> 8) as usize % n
    };
    let mut tried = 0;
    for _ in 0..400 {
        // another look: one row changes, so that all kinds of looks come by
        let (id, all) = FORM[roll(FORM.len())];
        worn.retain(|w| w.0 != id);
        worn.push((id, all[roll(all.len())]));
        for card in 0..3 {
            for (at, id) in grid(&form(&worn), card).into_iter().enumerate() {
                let all = FORM.iter().find(|r| r.0 == id).unwrap().1;
                for choice in all {
                    let mut now = worn.clone();
                    now.retain(|w| w.0 != id);
                    now.push((id, choice));
                    let after = grid(&form(&now), card);
                    assert_eq!(after.get(at), Some(&id), "{id}={choice} in {worn:?}");
                    tried += 1;
                }
            }
        }
    }
    assert!(tried > 10_000, "{tried}");
}

#[test]
fn a_row_nobody_knows_comes_last_in_the_extras() {
    let f = rows(&[("belt", "wide"), ("belt-color", "red"), ("hat", "none")]);
    assert_eq!(grid(&f, 2), ["hat", "belt", "belt-color"]);
    let f = rows(&[("belt", "none"), ("belt-color", "red")]);
    assert_eq!(grid(&f, 2), ["belt"]);
    assert_eq!(state(&f, "belt"), (false, ""));
}

#[test]
fn a_grid_without_rows_greys_its_card() {
    let p = edit_plan(&rows(&[("hair", "bob"), ("eyes", "round")]));
    assert_eq!(p.cards[0].parts, [0, 1]);
    assert_eq!(
        p.cards.iter().map(|c| c.enabled).collect::<Vec<_>>(),
        // no buttons in the form either; the last three are never greyed
        [true, false, false, false, false, true, true, true]
    );
}

#[test]
fn a_form_with_no_rows_starts_on_the_own_file_card() {
    let p = edit_plan(&[]);
    assert_eq!(p.cards[p.start].id, "own-file");
    assert_eq!(
        p.cards.iter().map(|c| c.enabled).collect::<Vec<_>>(),
        [false, false, false, false, false, true, true, true]
    );
    assert!(p.cards.iter().all(|c| c.parts.is_empty()));
}

#[test]
fn colours_have_swatches_and_what_is_on_the_head_is_near() {
    let f = form(&[]);
    let p = edit_plan(&f);
    for (at, r) in f.iter().enumerate() {
        let colours = r.id.ends_with("-color") || r.id.ends_with("-trim");
        assert_eq!(p.swatch[at], colours, "{}", r.id);
        let near = matches!(r.id, "hat" | "hat-color" | "hat-trim" | "glasses")
            || matches!(r.id, "scarf-color" | "scarf-trim")
            || (FACES.contains(&r.id) && !matches!(r.id, "body" | "height" | "width"));
        assert_eq!(p.near[at], near, "{}", r.id);
    }
    assert!(row_swatch("top-trim") && !row_swatch("top-pattern") && !row_swatch("print"));
    // a cape's colours are on the back, and it hides a bag there: the bag's strap in front is shown close
    let f = form(&[("scarf", "cape"), ("bag", "satchel")]);
    let p = edit_plan(&f);
    let at = |id: &str| f.iter().position(|r| r.id == id).unwrap();
    for (id, near) in [
        ("scarf", false),
        ("scarf-color", false),
        ("scarf-trim", false),
        ("bag", true),
        ("bag-color", true),
        ("bag-trim", true),
    ] {
        assert_eq!(p.near[at(id)], near, "{id}");
    }
    // the colours of a party hat are at its tip, high over the head
    let f = form(&[("hat", "party")]);
    let p = edit_plan(&f);
    let at = |id: &str| f.iter().position(|r| r.id == id).unwrap();
    for (id, near) in [
        ("hat", true),
        ("hat-color", false),
        ("hat-trim", false),
        ("glasses", true),
    ] {
        assert_eq!(p.near[at(id)], near, "{id}");
    }
}

#[test]
fn the_colours_of_a_cape_have_its_name() {
    let named = |scarf: &'static str| -> Vec<(&str, &str)> {
        let f = form(&[("scarf", scarf)]);
        let p = edit_plan(&f);
        (f.iter().zip(p.label).map(|(r, l)| (r.id, l)))
            .filter(|(_, l)| !l.is_empty())
            .collect()
    };
    assert_eq!(
        named("cape"),
        [
            ("scarf-color", "Cape colour"),
            ("scarf-trim", "Cape second colour")
        ]
    );
    assert!(named("wrap").is_empty() && named("none").is_empty());
}

#[test]
fn the_shoulders_step_the_expression_round() {
    assert_eq!(face_cycle(0, -1), (3, "face:frown"));
    let mut at = 0;
    let mut said = vec![];
    for _ in 0..4 {
        let (n, w) = face_cycle(at, 1);
        at = n;
        said.push(w);
    }
    assert_eq!(said, ["face:wow", "face:wink", "face:frown", "face:smile"]);
    assert_eq!(at, 0);
}
