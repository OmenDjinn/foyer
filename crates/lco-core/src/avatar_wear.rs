//! What of the avatar form shows on the figure: which item hides which, and which rows have nothing to do right now. The
//! model says the same with its lists of hidden parts; a test of `lco-nxe` holds the tables here against it, so an item
//! that is missing here is named there.
//! SPDX-License-Identifier: GPL-3.0-only

/// The choice that a row of the form has, by the row's id; "" for a row that is not there.
pub type Look<'a> = &'a dyn Fn(&str) -> &'a str;

/// An item that hides others while it is worn.
pub struct Cover {
    /// the row of the item that hides
    pub by: &'static str,
    /// which of its choices do; empty = every one but "none"
    pub with: &'static [&'static str],
    /// the row that is hidden
    pub row: &'static str,
    /// which of its choices are; empty = all, so that the whole row has nothing to do
    pub of: &'static [&'static str],
    /// what the editor says about it
    pub says: &'static str,
}

const fn cover(
    by: &'static str,
    with: &'static [&'static str],
    row: &'static str,
    of: &'static [&'static str],
    says: &'static str,
) -> Cover {
    Cover {
        by,
        with,
        row,
        of,
        says,
    }
}

/// Every item that hides another one whole. (What it hides in part, like the hair under a cap, is not said.) A row that is
/// hidden whole is closed and "Hidden by" something; a row of which only some choices are hidden stays open, so its words
/// name what does not show.
pub const COVERS: [Cover; 11] = [
    cover("outfit", &[], "top", &[], "Hidden by the costume"),
    cover("outfit", &[], "bottom", &[], "Hidden by the costume"),
    cover("top", &["hood"], "hair", &[], "Hidden by the hood"),
    cover("top", &["hood"], "hat", &[], "Hidden by the hood"),
    cover(
        "top",
        &["hood"],
        "glasses",
        &["headphones", "both"],
        "The hood hides the headphones",
    ),
    cover("hat", &["helmet"], "hair", &[], "Hidden by the helmet"),
    cover("hat", &["ninja"], "hair", &[], "Hidden by the mask"),
    cover(
        "hat",
        &[],
        "glasses",
        &["headphones", "both"],
        "The hat hides the headphones",
    ),
    cover("top", &["poncho"], "bag", &[], "Hidden by the poncho"),
    cover(
        "top",
        &["trench"],
        "bottom",
        &["shorts"],
        "The coat hides the shorts",
    ),
    cover(
        "top",
        &["trench"],
        "bottom",
        &["skirt", "longskirt"],
        "The coat hides the skirt",
    ),
];

/// The tops that can have a print on the chest: the row `print` lists the same ones (`on` in rows.json).
pub const PRINTED: [&str; 6] = ["tee", "tank", "longsleeve", "hoodie", "hood", "blockhoodie"];

/// Those of them on which the bib of the overalls lies over a chosen print; the others have it higher up.
const BIBBED: [&str; 2] = ["tee", "longsleeve"];

/// Does the bib lie over this print? (Not over the one that a top is made with, which is small and beside it.)
fn under_the_bib(look: Look, print: &str) -> bool {
    !matches!(print, "" | "usual" | "none")
        && look("bottom") == "overalls"
        && BIBBED.contains(&look("top"))
        && worn(look, "bottom")
        && worn(look, "top")
}

/// Is the item of this row worn, and does it show?
fn worn(look: Look, row: &str) -> bool {
    let on = look(row);
    !matches!(on, "" | "none") && covered(look, row, on).is_none()
}

/// Why this choice of the row would not show now: the words for it, or `None` when it shows.
pub fn covered(look: Look, row: &str, choice: &str) -> Option<&'static str> {
    if row == "print" && under_the_bib(look, choice) {
        return Some("The overalls hide the print");
    }
    COVERS
        .iter()
        .find(|c| {
            c.row == row
                && (c.of.is_empty() || c.of.contains(&choice))
                && (c.with.is_empty() || c.with.contains(&look(c.by)))
                && worn(look, c.by)
        })
        .map(|c| c.says)
}

/// Why no choice of this row would show now.
pub fn covered_whole(look: Look, row: &str) -> Option<&'static str> {
    // no choice has the name "": only the covers of a whole row are found
    covered(look, row, "")
}

/// The item that a row belongs to and its place after that item (1 colour, 2 pattern, 3 print, 4 second colour); an item
/// itself has the place 0.
pub fn family(id: &str) -> (&str, usize) {
    if id == "print" {
        return ("top", 3);
    }
    let (item, place) = [("-color", 1), ("-pattern", 2), ("-trim", 4)]
        .iter()
        .find_map(|(end, place)| Some((id.strip_suffix(end)?, *place)))
        .unwrap_or((id, 0));
    (if item == "shoe" { "shoes" } else { item }, place)
}

/// Has this row something to do on the figure as it is? An item always has: it can be put on, or it says why it is hidden.
/// What belongs to an item has nothing to do while the item is off or hidden, or cannot have it. The colour of the hair is the
/// colour of the brows too, so it always has.
pub fn shows(look: Look, id: &str) -> bool {
    let (item, place) = family(id);
    if place == 0 || item == "hair" {
        return true;
    }
    let on = look(item);
    if on == "none" || covered(look, item, on).is_some() {
        return false;
    }
    match id {
        "print" => on.is_empty() || PRINTED.contains(&on),
        "top-trim" => second_colour(look, on),
        // it is at the scarf's ends, and those are under the poncho
        "scarf-trim" => !(on == "wrap" && look("top") == "poncho" && worn(look, "top")),
        // it is at the bib and the top of the legs, and those are under the coat
        "bottom-trim" => !(on == "overalls" && look("top") == "trench" && worn(look, "top")),
        _ => true,
    }
}

/// Does the top show its second colour? A pattern and a print are drawn in it. The tank top has nothing else in that colour, and
/// the T-shirt only the print it comes with.
fn second_colour(look: Look, top: &str) -> bool {
    let print = look("print");
    let printed = PRINTED.contains(&top)
        && !matches!(print, "" | "usual" | "none")
        && !under_the_bib(look, print);
    printed
        || !matches!(look("top-pattern"), "" | "plain")
        || match top {
            "tank" => false,
            "tee" => matches!(print, "" | "usual"),
            _ => true,
        }
}
