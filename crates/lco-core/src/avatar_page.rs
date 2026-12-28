//! The figures page and the avatar editor: which cards they show and what each one does. The rules were in the NXE theme
//! (`pages/figures.slint`, `pages/editor.slint`); the host works them out now and the theme draws the answer (API 1.21:
//! `Avatar.cards`, `Avatar.edit-cards`, `FormRow.swatch`, `FormRow.camera`).
//! SPDX-License-Identifier: GPL-3.0-only

use crate::avatar_wear::{Look, covered, covered_whole, family, shows};

/// One card of the row of figures, as `AvatarCard` has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FigureCard {
    /// what `Avatar.activate-card` gets: "me", a figure's id, "new", "past" or "own"
    pub id: String,
    /// "me" | "file" | "new" | "past" | "own"
    pub kind: String,
    /// its name
    pub label: String,
    /// the words at the bottom of the card
    pub line: String,
    /// the words under its name, "" for none
    pub number: String,
    /// the key of the fact whose sign stands after `number`
    pub number_key: String,
    /// the figure drawn in front of the card, "" for none
    pub figure: String,
    /// what A does: "editor" | "choose" | "first" | "creations" | "own-file"
    pub action: String,
}

/// The row of the figures page: the one in use, the files of the user's own (the looks the user made are left out, they stand
/// behind the "Past creations" card), then "New avatar", "Past creations" and "Use your own file".
///
/// * `own`: `Avatar.own` as (id, label); `in_own`: `Creations.in-own`; `past_first`/`past_count`: `Creations.list`;
/// * `fact`: the first fact of the profile (key, text), when there is one.
///
/// With no figures of one's own the row has only the three fixed cards.
pub fn figure_cards(
    own: &[(String, String)],
    in_own: usize,
    past_first: Option<&str>,
    past_count: usize,
    fact: Option<(&str, &str)>,
) -> Vec<FigureCard> {
    let made = in_own.min(own.len().saturating_sub(1));
    let mut cards = Vec::new();
    for (at, (id, label)) in own.iter().enumerate() {
        if at != 0 && at <= made {
            continue;
        }
        let me = id == "me";
        let facts = if me { fact } else { None };
        cards.push(FigureCard {
            id: id.clone(),
            kind: if me { "me" } else { "file" }.into(),
            label: label.clone(),
            line: if me { "In use" } else { "Your file" }.into(),
            number: facts.map(|f| f.1.to_string()).unwrap_or_default(),
            number_key: facts.map(|f| f.0.to_string()).unwrap_or_default(),
            figure: id.clone(),
            action: if me { "editor" } else { "choose" }.into(),
        });
    }
    let fixed = |id: &str, label: &str, number: String, figure: &str, action: &str| FigureCard {
        id: id.into(),
        kind: id.into(),
        label: label.into(),
        line: "Your file".into(),
        number,
        number_key: String::new(),
        figure: figure.into(),
        action: action.into(),
    };
    cards.push(fixed("new", "New avatar", String::new(), "", "first"));
    cards.push(fixed(
        "past",
        "Past creations",
        match past_count {
            0 => String::new(),
            1 => "1 avatar".into(),
            n => format!("{n} avatars"),
        },
        past_first.filter(|_| past_count > 0).unwrap_or(""),
        "creations",
    ));
    cards.push(fixed(
        "own",
        "Use your own file",
        String::new(),
        "",
        "own-file",
    ));
    cards
}

/// One card of the editor, as `AvatarEditCard` has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditCard {
    /// what `Forms.activate` or `Nav.open-page` gets
    pub id: String,
    /// its name
    pub label: String,
    /// the sign before its name: "restart" | "add" | ""
    pub sign: String,
    /// false while it can do nothing (a grid with no parts)
    pub enabled: bool,
    /// "parts" | "save" | "page" | "" (call `Forms.activate(id)`)
    pub action: String,
    /// for "parts": the form's rows the grid shows
    pub parts: Vec<usize>,
    /// its grids show the figure mirrored
    pub mirrored: bool,
}

/// One row of the avatar form: what the plan has to know of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditRow<'a> {
    /// the row's id
    pub id: &'a str,
    /// "choice" | "button"
    pub kind: &'a str,
    /// the id of the choice it has, "" for none
    pub chosen: &'a str,
    /// the host knows that no choice of it would change anything now, for a reason that is not in the look (the colours of
    /// the fan T-shirt are the game's)
    pub idle: bool,
}

/// What the editor shows of the avatar form's rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditPlan {
    /// the editor's cards, in order
    pub cards: Vec<EditCard>,
    /// the card the cursor starts on: "Your own file" when the form has no rows, else the first
    pub start: usize,
    /// for each row: its choices are colours
    pub swatch: Vec<bool>,
    /// for each row: the figure is shown close while its choices are shown
    pub near: Vec<bool>,
    /// for each row: another item hides all of its choices, so it cannot be opened
    pub closed: Vec<bool>,
    /// for each row: why what it has does not show on the figure, "" when it does
    pub why: Vec<&'static str>,
    /// for each row: the name it has now instead of its own, "" = its own
    pub label: Vec<&'static str>,
}

/// The items of the three grids, in the order in which they stand. What belongs to an item (its colour, its pattern, its print, its
/// second colour) follows it, in the order of [`family`]. An item that is in none of the lists comes last in the third grid.
const FACE: [&str; 13] = [
    "body",
    "height",
    "width",
    "head",
    "skin",
    "hair",
    "eyes",
    "brows",
    "mouth",
    "nose",
    "ears",
    "face-shape",
    "marks",
];
const CLOTHES: [&str; 4] = ["outfit", "top", "bottom", "shoes"];
const EXTRAS: [&str; 5] = ["hat", "scarf", "bag", "glasses", "prop"];

/// Where a row stands: its grid (0 to 2), its item's place in it, its own place after the item.
fn place(id: &str) -> (usize, usize, usize) {
    let (item, after) = family(id);
    for (grid, items) in [&FACE[..], &CLOTHES[..], &EXTRAS[..]].iter().enumerate() {
        if let Some(at) = items.iter().position(|x| *x == item) {
            return (grid, at, after);
        }
    }
    (2, EXTRAS.len(), 0)
}

/// The rows that hold choices, dealt out to three grids: the face and body, the clothes, and the extras (what one puts on over
/// them or holds). An item is always in its grid; while another one hides it, it is closed and says so. What belongs to an item leaves
/// the grid while it would change nothing (`avatar_wear::shows`, `EditRow::idle`). A row goes or comes only by what stands before it or in another
/// grid, so no choice moves the row it is made in, and the cursor stays where it is.
pub fn edit_plan(rows: &[EditRow]) -> EditPlan {
    let find = |id: &str| rows.iter().find(|r| r.id == id);
    let look = |id: &str| find(id).map_or("", |r| r.chosen);
    let grid = |want: usize| -> Vec<usize> {
        let mut parts: Vec<usize> = (0..rows.len())
            .filter(|&i| rows[i].kind == "choice" && place(rows[i].id).0 == want)
            .filter(|&i| !rows[i].idle && shows(&look, rows[i].id))
            .collect();
        parts.sort_by_key(|&i| place(rows[i].id));
        parts
    };
    let has = |id: &str| find(id).is_some();
    let card = |id: &str, label: &str, sign: &str, enabled: bool, action: &str| EditCard {
        id: id.into(),
        label: label.into(),
        sign: sign.into(),
        enabled,
        action: action.into(),
        ..Default::default()
    };
    let parts = |id: &str, label: &str, parts: Vec<usize>, mirrored: bool| EditCard {
        mirrored,
        enabled: !parts.is_empty(),
        parts,
        ..card(id, label, "", true, "parts")
    };
    let cards = vec![
        parts("face", "Face and body", grid(0), false),
        parts("clothes", "Clothes", grid(1), true),
        parts("extras", "Extras", grid(2), true),
        card("random", "Surprise me", "", has("random"), ""),
        card("reset", "Start again", "restart", has("reset"), ""),
        card("own-file", "Your own file", "add", true, ""),
        card("first", "Another avatar", "", true, "page"),
        card("save", "Save and leave", "", true, "save"),
    ];
    let start = if rows.is_empty() { "own-file" } else { "face" };
    let whole = |r: &EditRow| covered_whole(&look, r.id);
    EditPlan {
        start: cards.iter().position(|c| c.id == start).unwrap_or(0),
        cards,
        swatch: rows.iter().map(|r| row_swatch(r.id)).collect(),
        near: rows
            .iter()
            .map(|r| r.kind == "choice" && row_near(&look, r.id))
            .collect(),
        closed: rows.iter().map(|r| whole(r).is_some()).collect(),
        why: rows
            .iter()
            .map(|r| covered(&look, r.id, r.chosen).unwrap_or(""))
            .collect(),
        label: rows.iter().map(|r| row_label(&look, r.id)).collect(),
    }
}

/// The cape is in the row of the scarves; its colours have its name while it is worn, so that they are found.
fn row_label(look: Look, id: &str) -> &'static str {
    match (id, look("scarf")) {
        ("scarf-color", "cape") => "Cape colour",
        ("scarf-trim", "cape") => "Cape second colour",
        _ => "",
    }
}

/// `FormRow.camera` "near": what is on the head is shown close, and the face, but not the build. So are the colours of a scarf, but
/// not those of a cape: the most of it is on the back. A bag under a cape is near too, for only its strap on the chest shows. A
/// party hat is so tall that its colours are seen from further away.
fn row_near(look: Look, id: &str) -> bool {
    let (item, after) = family(id);
    let cape = look("scarf") == "cape";
    let tall = look("hat") == "party";
    item == "glasses"
        || (item == "hat" && !(after > 0 && tall))
        || (item == "scarf" && after > 0 && !cape)
        || (item == "bag" && cape)
        || (FACE.contains(&item) && !matches!(item, "body" | "height" | "width"))
}

/// `FormRow.swatch`: the choices of this row of the avatar form are colours. The rows are named so: "<item>-color" is an item's
/// colours and "<item>-trim" its second colour.
pub fn row_swatch(id: &str) -> bool {
    id.ends_with("-color") || id.ends_with("-trim")
}

/// LB/RB in the editor: the expression after the one at `at` (0..4) when the shoulder turned by `by` (-1 or 1), and its name.
pub fn face_cycle(at: i32, by: i32) -> (i32, &'static str) {
    let next = (at + by + 4).rem_euclid(4);
    (
        next,
        ["face:smile", "face:wow", "face:wink", "face:frown"][next as usize],
    )
}

#[cfg(test)]
#[path = "avatar_page_tests.rs"]
mod tests;
