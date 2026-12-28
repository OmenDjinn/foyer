//! The form of the built-in figure as data: rows of choices, a look (one choice a row),
//! Random, Reset, and the file `look.toml` that keeps it. The rows stand in `assets/rows.json`
//! (made by `scripts/avatar/take-figure.py` from the figure's own files).
use crate::limits;
use crate::look::hex;
use crate::pattern::KINDS;
use crate::plan::Dice;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// What a choice makes of a bone: a larger nose, a longer chin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bone {
    /// times its size
    pub scale: [f32; 3],
    /// metres from its place, in its parent's axes
    pub far: [f32; 3],
}

impl Default for Bone {
    fn default() -> Bone {
        Bone {
            scale: [1.0; 3],
            far: [0.0; 3],
        }
    }
}

impl Bone {
    fn read(v: &Value) -> Bone {
        let three = |v: &Value, usual: f32, least: f32, most: f32| {
            [0, 1, 2].map(|i| match v[i].as_f64() {
                Some(x) => (x as f32).clamp(least, most),
                None => usual,
            })
        };
        Bone {
            scale: three(&v["scale"], 1.0, 0.25, 4.0),
            far: three(&v["move"], 0.0, -0.2, 0.2),
        }
    }
    /// both of them
    fn and(self, o: Bone) -> Bone {
        let k = [0, 1, 2];
        Bone {
            scale: k.map(|i| self.scale[i] * o.scale[i]),
            far: k.map(|i| self.far[i] + o.far[i]),
        }
    }
}

/// A row whose id ends so is a second-colour row ("top-trim", slot "top2"): its first choice `MATCHING` sets
/// nothing, so the colour row's own second colour stands; any other choice sets the slot after the colour rows.
pub const TRIM: &str = "-trim";
/// the first choice of a trim row
pub const MATCHING: &str = "matching";
/// A row whose id ends so gives a garment's main cloth a pattern ("top-pattern"); its first choice sets nothing.
pub const PATTERN: &str = "-pattern";
/// The row of what the figure has in its hand ("prop", with "prop-color").
pub const PROP: &str = "prop";
/// the things in the hand are drawn with dice of their own (`random_as`): the seed with these bits turned over
const PROP_DICE: u64 = 0x7072_6f70;
/// The row of what is printed on the chest of a top, in its second colour. The usual choice leaves the top as it is made (some
/// have a print of their own, most have none), so a look from before there was this row is drawn as ever.
pub const PRINT: &str = "print";
/// the material of the patch on the chest that a chosen print is drawn on: its place in the picture says which
pub const CHEST: &str = "print.chest";
/// the prints have dice of their own as well
const PRINT_DICE: u64 = 0x7072_6e74;

/// The row of the costumes ("outfit", with "outfit-color" and "outfit-trim"): a costume is worn instead of the top
/// and the bottom (see `Rows::covered`).
pub const OUTFIT: &str = "outfit";
/// the rows whose parts a costume takes the place of; rows named after them ("top-color") go with them
const COVERED: [&str; 2] = ["top", "bottom"];
/// and the costumes have dice of their own
const OUTFIT_DICE: u64 = 0x6f75_7466;

/// is `id` the row `of`, or one named after it ("top-color" of "top")
fn belongs(id: &str, of: &str) -> bool {
    id.strip_prefix(of)
        .is_some_and(|x| x.is_empty() || x.starts_with('-'))
}

/// What a choice does to the figure.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Set {
    pub body: Option<String>,
    /// whole names of parts, "hair:crop"
    pub parts: Vec<String>,
    /// slot -> "#rrggbb"
    pub colors: BTreeMap<String, String>,
    /// material -> place in its picture
    pub uv: BTreeMap<String, [f32; 2]>,
    /// material -> added to its place, whatever face is on
    pub shift: BTreeMap<String, [f32; 2]>,
    /// bone -> how it is changed, whatever clip runs
    pub bones: BTreeMap<String, Bone>,
    /// slot -> the pattern on its cloth, one of `pattern::KINDS`
    pub pattern: BTreeMap<String, String>,
    pub tall: Option<f32>,
    pub wide: Option<f32>,
    pub head: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub set: Set,
    /// the body that Random gives it to, none = both (the form offers it to both)
    pub with: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub choices: Vec<Choice>,
    /// index of the choice a new figure has
    pub usual: usize,
    /// slot that a free colour ("#rrggbb" instead of a choice's id) goes to; empty = no colour row
    pub slot: String,
    /// the parts it works on ("top:tee"), of which one must be worn; empty = it does not depend on that (see `Rows::idle`)
    pub on: Vec<String>,
}

impl Row {
    pub fn at(&self, id: &str) -> Option<usize> {
        self.choices.iter().position(|c| c.id == id)
    }
    /// is this a second-colour row (see `TRIM`)
    pub fn is_trim(&self) -> bool {
        self.id.ends_with(TRIM)
    }
    /// is this a row of patterns (see `PATTERN`)
    pub fn is_pattern(&self) -> bool {
        self.id.ends_with(PATTERN)
    }

    /// is this the row of the things in the hand, or their colours
    pub fn is_prop(&self) -> bool {
        belongs(&self.id, PROP)
    }

    /// is this the row of the prints (see `PRINT`)
    pub fn is_print(&self) -> bool {
        self.id == PRINT
    }

    /// is this the row of the costumes, or one of its colour rows
    pub fn is_outfit(&self) -> bool {
        belongs(&self.id, OUTFIT)
    }
    /// is this something the row can be set to
    fn takes(&self, id: &str) -> bool {
        self.at(id).is_some() || !self.slot.is_empty() && hex(id).is_some()
    }
}

/// All rows, and what a look can hold beside them. One for the whole program: `builtin::rows()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    pub rows: Vec<Row>,
    /// faces a figure can wear while nothing else is asked of it, the usual one first
    pub faces: Vec<String>,
    /// clips it can stand in, the usual one first
    pub stands: Vec<String>,
    /// slots that can have a colour of their own
    pub slots: Vec<String>,
    /// colours of slots that no row has (the glasses' and the headphones', the eyes'): Random takes
    /// one of each list
    pub kits: Vec<Vec<BTreeMap<String, String>>>,
}

/// One choice for every row: row -> choice. A row that is missing has its usual choice. Beside the
/// rows a look can name a face (`FACE`), a standing clip (`STAND`) and colours of slots (`SLOT` and
/// the slot's name): what the ready-made figures have and the form has no row for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look(pub BTreeMap<String, String>);

pub const FACE: &str = "face";
pub const STAND: &str = "stand";
pub const SLOT: &str = "slot:";

/// What a look comes to, before it meets a model.
#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    pub body: String,
    pub parts: Vec<String>,
    pub colors: BTreeMap<String, String>,
    pub uv: BTreeMap<String, [f32; 2]>,
    pub shift: BTreeMap<String, [f32; 2]>,
    /// what the choices make of bones, each with the parts that its choice wears
    pub bones: Vec<(Vec<String>, BTreeMap<String, Bone>)>,
    /// slot -> the pattern on its cloth; a plain one is not in it
    pub pattern: BTreeMap<String, String>,
    /// the slots of second colours that somebody chose; one that only matches the first is not in it
    pub trims: BTreeSet<String>,
    pub tall: f32,
    pub wide: f32,
    pub head: f32,
    pub face: Option<String>,
    pub stand: Option<String>,
}

fn pair(v: &Value) -> Option<[f32; 2]> {
    let a = v.get(0)?.as_f64()? as f32;
    let b = v.get(1)?.as_f64()? as f32;
    (a.is_finite() && b.is_finite()).then_some([a, b])
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .map(String::from)
        .collect()
}

impl Worn {
    /// Every bone that is changed, by all choices together. A choice of which nothing is seen
    /// changes none: what a longer coat covers whole does not push a cape out either.
    pub fn bones(&self, seen: impl Fn(&str) -> bool) -> BTreeMap<&str, Bone> {
        let mut all = BTreeMap::<&str, Bone>::new();
        for (parts, bones) in &self.bones {
            if parts.is_empty() || parts.iter().any(|p| seen(p)) {
                for (n, b) in bones {
                    let on = all.entry(n).or_default();
                    *on = on.and(*b);
                }
            }
        }
        all
    }
}

impl Rows {
    /// Reads `rows.json`. `None` when it is not what it should be (the crate's own file; a test
    /// reads it).
    pub fn parse(json: &str) -> Option<Rows> {
        let v: Value = serde_json::from_str(json).ok()?;
        let mut rows = vec![];
        for r in v["rows"].as_array()? {
            let mut choices = vec![];
            for c in r["choices"].as_array()? {
                let map = |k: &str| c[k].as_object().into_iter().flatten();
                let num = |k: &str| c[k].as_f64().map(|x| (x as f32).clamp(0.5, 2.0));
                let set = Set {
                    body: c["body"].as_str().map(String::from),
                    parts: strings(&c["parts"]),
                    colors: map("colors")
                        .filter_map(|(k, v)| {
                            v.as_str()
                                .filter(|h| hex(h).is_some())
                                .map(|h| (k.clone(), h.to_string()))
                        })
                        .collect(),
                    uv: map("uv")
                        .filter_map(|(k, v)| pair(v).map(|p| (k.clone(), p)))
                        .collect(),
                    shift: map("shift")
                        .filter_map(|(k, v)| pair(v).map(|p| (k.clone(), p)))
                        .collect(),
                    bones: map("bones")
                        .map(|(k, v)| (k.clone(), Bone::read(v)))
                        .collect(),
                    pattern: map("pattern")
                        .filter_map(|(k, v)| {
                            let n = v.as_str().filter(|n| KINDS.contains(n))?;
                            Some((k.clone(), n.to_string()))
                        })
                        .collect(),
                    tall: num("tall"),
                    wide: num("wide"),
                    head: num("head"),
                };
                choices.push(Choice {
                    id: c["id"].as_str()?.to_string(),
                    label: c["label"].as_str()?.to_string(),
                    set,
                    with: c["with"].as_str().map(String::from),
                });
            }
            let usual = choices
                .iter()
                .position(|c| Some(c.id.as_str()) == r["usual"].as_str())
                .unwrap_or(0);
            if choices.is_empty() {
                return None;
            }
            rows.push(Row {
                id: r["id"].as_str()?.to_string(),
                label: r["label"].as_str()?.to_string(),
                choices,
                usual,
                slot: r["slot"].as_str().unwrap_or("").to_string(),
                on: strings(&r["on"]),
            });
        }
        let colours = |k: &Value| -> BTreeMap<String, String> {
            k.as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| {
                    let h = v.as_str().filter(|h| hex(h).is_some())?;
                    Some((k.clone(), h.to_string()))
                })
                .collect()
        };
        (!rows.is_empty()).then_some(Rows {
            rows,
            faces: strings(&v["faces"]),
            stands: strings(&v["stands"]),
            slots: strings(&v["slots"]),
            kits: v["kits"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|k| k.as_array().into_iter().flatten().map(colours).collect())
                .collect(),
        })
    }

    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }

    /// the look a new figure has; also what Reset sets
    pub fn usual(&self) -> Look {
        let face = self.faces.first().map(|f| (FACE.to_string(), f.clone()));
        Look(
            self.rows
                .iter()
                .map(|r| (r.id.clone(), r.choices[r.usual].id.clone()))
                .chain(face)
                .collect(),
        )
    }

    /// Is this something a look can hold beside its rows?
    fn beside(&self, key: &str, value: &str) -> bool {
        let has = |list: &[String], x: &str| list.iter().any(|y| y == x);
        match key {
            FACE => has(&self.faces, value),
            STAND => has(&self.stands, value),
            _ => {
                key.strip_prefix(SLOT).is_some_and(|s| has(&self.slots, s)) && hex(value).is_some()
            }
        }
    }

    /// The same look with nothing in it that does not exist (an older or a damaged look.toml, a
    /// theme's `try:`).
    pub fn clean(&self, l: &Look) -> Look {
        let rows = self.rows.iter().map(|r| {
            let id = l.0.get(&r.id).filter(|id| r.takes(id)).cloned();
            (
                r.id.clone(),
                id.unwrap_or_else(|| r.choices[r.usual].id.clone()),
            )
        });
        let beside = l.0.iter().filter(|(k, v)| self.beside(k, v));
        Look(
            rows.chain(beside.map(|(k, v)| (k.clone(), v.clone())))
                .collect(),
        )
    }

    /// the place of a look's choice in its row; a free colour has none
    pub fn chosen(&self, l: &Look, row: &str) -> Option<usize> {
        let r = self.row(row)?;
        match l.0.get(row) {
            Some(id) => r.at(id),
            None => Some(r.usual),
        }
    }

    /// The look with one row changed. `None` when there is no such row or choice.
    pub fn with(&self, l: &Look, row: &str, choice: &str) -> Option<Look> {
        let r = self.row(row).filter(|r| r.takes(choice))?;
        let mut out = l.clone();
        out.0.insert(r.id.clone(), choice.to_string());
        // whoever chooses a colour means it: what the look had in its place goes
        let set = r.at(choice).map(|k| &r.choices[k].set.colors);
        // (a trim row's slot is the second colour, "top2": a trim replaces a "slot:top2" entry, and "Matching", which sets
        // nothing, removes it too, so that the colour row's own second colour shows again)
        out.0.retain(|k, _| {
            k.strip_prefix(SLOT)
                .is_none_or(|s| s != r.slot && set.is_none_or(|c| !c.contains_key(s)))
        });
        Some(out)
    }

    /// The look with its row's usual choice wherever it has one of `not` (row, choice): what is given to
    /// the user has nothing on that he has yet to earn.
    pub fn without(&self, l: &Look, not: &[(String, String)]) -> Look {
        let mut out = l.clone();
        for (row, choice) in not {
            if out.0.get(row) == Some(choice)
                && let Some(r) = self.row(row)
                && let Some(l) = self.with(&out, row, &r.choices[r.usual].id)
            {
                out = l;
            }
        }
        out
    }

    /// Any figure: every row at random, but the sizes of the body mostly as usual and mostly nothing
    /// where nothing is a choice (glasses, a beard). The same seed gives the same figure.
    pub fn random(&self, seed: u64) -> Look {
        self.random_as(seed, None)
    }

    /// The same with a body that is asked for (a choice of the row that has the bodies).
    pub fn random_as(&self, seed: u64, body: Option<&str>) -> Look {
        let mut d = Dice::new(seed);
        let mut l = Look::default();
        // the row with the bodies comes first
        let mut is: Option<&String> = None;
        // the second-colour rows are drawn after everything else, so that the dice of the older rows (and of the face, the
        // stand and the kits) are the ones they always were: guests in the line-up are made from seeds
        let late = |r: &&Row| {
            r.is_trim() || r.is_pattern() || r.is_prop() || r.is_print() || r.is_outfit()
        };
        for r in self.rows.iter().filter(|r| !late(r)) {
            let goes = |c: &Choice| c.with.is_none() || c.with.as_ref() == is;
            let some: Vec<usize> = (0..r.choices.len())
                .filter(|k| goes(&r.choices[*k]))
                .collect();
            let mut k = *some.get(d.below(some.len())).unwrap_or(&r.usual);
            // the half of them as the row has it by itself (a colour is no "nothing": a shoe that
            // keeps its own colour is one of nine. Its die is thrown all the same, so that the rows
            // after it do not change)
            let sized = |c: &Choice| c.set.tall.or(c.set.wide).or(c.set.head).is_some();
            let nothing = |c: &Choice| c.set == Set::default();
            let rest = match r.choices.iter().any(sized) {
                true => Some(r.usual),
                false => r.choices.iter().position(nothing),
            };
            if let Some(rest) = rest
                && d.below(2) == 0
                && r.slot.is_empty()
            {
                k = rest;
            }
            if r.choices[k].set.body.is_some() {
                k = body.and_then(|b| r.at(b)).unwrap_or(k);
                is = r.choices[k].set.body.as_ref();
            }
            l.0.insert(r.id.clone(), r.choices[k].id.clone());
        }
        for (key, list) in [(FACE, &self.faces), (STAND, &self.stands)] {
            if let Some(x) = list.get(d.below(list.len())) {
                l.0.insert(key.into(), x.clone());
            }
        }
        for kit in &self.kits {
            for (s, c) in kit.get(d.below(kit.len())).into_iter().flatten() {
                l.0.insert(format!("{SLOT}{s}"), c.clone());
            }
        }
        // seven in ten look as the colour row gives them
        let trim = |r: &Row, d: &mut Dice| match d.below(10) {
            0..7 => r.at(MATCHING).unwrap_or(r.usual),
            _ if r.choices.len() > 1 => 1 + d.below(r.choices.len() - 1),
            _ => r.usual,
        };
        for r in self.rows.iter().filter(|r| r.is_trim() && !r.is_outfit()) {
            let k = trim(r, &mut d);
            l.0.insert(r.id.clone(), r.choices[k].id.clone());
        }
        // and the patterns after those: seven in ten are plain
        for r in self.rows.iter().filter(|r| r.is_pattern()) {
            let some = r.choices.len();
            let k = match d.below(10) {
                7.. if some > 1 => 1 + d.below(some - 1),
                _ => 0,
            };
            l.0.insert(r.id.clone(), r.choices[k].id.clone());
        }
        // one in ten has something in its hand, half of those in another colour than usual; with dice of their own, so
        // that nothing else depends on it, whatever other rows are drawn before or after
        let mut d = Dice::new(seed ^ PROP_DICE);
        for r in self.rows.iter().filter(|r| r.is_prop()) {
            let more: Vec<usize> = (0..r.choices.len()).filter(|k| *k != r.usual).collect();
            let one_in = if r.id == PROP { 10 } else { 2 };
            let k = match d.below(one_in) {
                0 => *more.get(d.below(more.len())).unwrap_or(&r.usual),
                _ => r.usual,
            };
            l.0.insert(r.id.clone(), r.choices[k].id.clone());
        }
        // then the prints: four in ten of the tops that take one have another than they are made with
        let mut d = Dice::new(seed ^ PRINT_DICE);
        for r in self.rows.iter().filter(|r| r.is_print()) {
            let more: Vec<usize> = (0..r.choices.len()).filter(|k| *k != r.usual).collect();
            let k = match d.below(10) {
                0..4 if !self.idle(&l).contains(&PRINT) => {
                    *more.get(d.below(more.len())).unwrap_or(&r.usual)
                }
                _ => r.usual,
            };
            l.0.insert(r.id.clone(), r.choices[k].id.clone());
        }
        // last of all the costume's rows: one figure in twelve wears one, half of them in its own colours
        let mut d = Dice::new(seed ^ OUTFIT_DICE);
        for r in self.rows.iter().filter(|r| r.is_outfit()) {
            let some: Vec<usize> = (0..r.choices.len())
                .filter(|k| *k != r.usual)
                .filter(|k| r.choices[*k].with.is_none() || r.choices[*k].with.as_ref() == is)
                .collect();
            let k = if r.is_trim() {
                trim(r, &mut d)
            } else if d.below(if r.id == OUTFIT { 12 } else { 2 }) == 0 {
                *some.get(d.below(some.len())).unwrap_or(&r.usual)
            } else {
                r.usual
            };
            l.0.insert(r.id.clone(), r.choices[k].id.clone());
        }
        self.clean(&l)
    }

    /// Every row (its id) that changes nothing on this look now, whatever it is set to: what a costume hides (`covered`) and
    /// what has nothing to work on (`idle`), each once and in the form's order. The one question the page has to ask.
    pub fn quiet(&self, l: &Look) -> Vec<&str> {
        let (under, idle) = (self.covered(l), self.idle(l));
        let ids = self.rows.iter().map(|r| r.id.as_str());
        ids.filter(|id| under.contains(id) || idle.contains(id))
            .collect()
    }

    /// The rows (their ids) that change nothing on this look, whatever they are set to: a print when the top that is worn
    /// takes none, or no top is. The look keeps what they are set to.
    pub fn idle(&self, l: &Look) -> Vec<&str> {
        let on = self.worn(l).parts;
        self.rows
            .iter()
            .filter(|r| !r.on.is_empty() && !r.on.iter().any(|p| on.contains(p)))
            .map(|r| r.id.as_str())
            .collect()
    }

    /// The part that a look's print comes to: the patch on the chest of the top in `on`, or the one that is empty and only
    /// takes off what that top has by itself. This is the one place that decides whether there is a print: whatever takes
    /// the top out of `on` (a costume) takes the print with it.
    fn printed(&self, l: &Look, on: &[String]) -> Option<String> {
        let r = self.row(PRINT)?;
        let k = self.chosen(l, PRINT).filter(|k| *k != r.usual)?;
        let top = r.on.iter().find(|p| on.contains(p))?;
        let (_, top) = top.split_once(':')?;
        let some = r.choices[k].set.uv.contains_key(CHEST);
        Some(format!("{PRINT}:{}", if some { top } else { "none" }))
    }

    /// The rows (their ids) that a look's costume hides: the top and the bottom with their colours, none while no costume
    /// is on. The look keeps what they are set to, and `worn` leaves out only their parts.
    pub fn covered(&self, l: &Look) -> Vec<&str> {
        let on = self.row(OUTFIT).is_some_and(|r| {
            let k = self.chosen(l, OUTFIT).unwrap_or(r.usual);
            !r.choices[k].set.parts.is_empty()
        });
        self.rows
            .iter()
            .map(|r| r.id.as_str())
            .filter(|id| on && COVERED.iter().any(|c| belongs(id, c)))
            .collect()
    }

    pub fn worn(&self, l: &Look) -> Worn {
        let under = self.covered(l);
        let mut w = Worn {
            body: String::new(),
            parts: vec![],
            colors: BTreeMap::new(),
            uv: BTreeMap::new(),
            shift: BTreeMap::new(),
            bones: vec![],
            pattern: BTreeMap::new(),
            trims: BTreeSet::new(),
            tall: 1.0,
            wide: 1.0,
            head: 1.0,
            face: None,
            stand: None,
        };
        for r in &self.rows {
            let id = l.0.get(&r.id).map(|s| s.as_str());
            let free =
                id.filter(|id| r.at(id).is_none() && !r.slot.is_empty() && hex(id).is_some());
            let c = &r.choices[id.and_then(|id| r.at(id)).unwrap_or(r.usual)].set;
            if let Some(b) = &c.body {
                w.body = b.clone();
            }
            if !under.contains(&r.id.as_str()) {
                w.parts.extend(c.parts.iter().cloned());
            }
            w.colors.extend(c.colors.clone());
            if let Some(f) = free {
                w.colors.insert(r.slot.clone(), f.to_string());
            }
            if r.is_trim() && (free.is_some() || c.colors.contains_key(&r.slot)) {
                w.trims.insert(r.slot.clone());
            }
            w.uv.extend(c.uv.clone());
            w.shift.extend(c.shift.clone());
            if !c.bones.is_empty() {
                w.bones.push((c.parts.clone(), c.bones.clone()));
            }
            w.pattern.extend(c.pattern.clone());
            w.tall *= c.tall.unwrap_or(1.0);
            w.wide *= c.wide.unwrap_or(1.0);
            w.head *= c.head.unwrap_or(1.0);
        }
        // (behind all rows, when it is known what is worn)
        let print = self.printed(l, &w.parts);
        w.parts.extend(print);
        for (k, v) in l.0.iter().filter(|(k, v)| self.beside(k, v)) {
            match k.strip_prefix(SLOT) {
                Some(s) => _ = w.colors.insert(s.into(), v.clone()),
                None if k == FACE => w.face = Some(v.clone()),
                None => w.stand = Some(v.clone()),
            }
        }
        w
    }
}

/// Which figure is "me".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Use {
    /// nobody has chosen one: an outline, or the newest file if there is one
    #[default]
    None,
    /// the built-in figure with a look
    Look,
    /// whatever file of the user's folder is the newest
    Newest,
    /// a file of the user's folder, by its id
    File(String),
}

impl Use {
    fn text(&self) -> String {
        match self {
            Use::None => "none".into(),
            Use::Look => "look".into(),
            Use::Newest => "newest".into(),
            Use::File(id) => format!("file:{id}"),
        }
    }
    fn parse(s: &str) -> Use {
        match s.strip_prefix("file:") {
            Some(id)
                if !id.is_empty()
                    && id.len() <= 32
                    && id.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                Use::File(id.into())
            }
            _ if s == "look" => Use::Look,
            _ if s == "newest" => Use::Newest,
            _ => Use::None,
        }
    }
}

/// One figure somebody has, as it is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    pub used: Use,
    /// the user made it himself, in the form or the editor
    pub made: bool,
    pub look: Look,
}

/// A look the user made and saved once, kept so that it can be taken again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Past {
    pub look: Look,
    /// when it was saved, seconds since 1970; 0 = not known
    pub when: u64,
}

/// looks kept in `Saved::past`
pub const PAST: usize = 10;

/// the name of the `i`th look of `Saved::past` among the figures: "past:<i>"
pub fn past_id(i: usize) -> String {
    format!("past:{i}")
}

/// the place in `Saved::past` that a name made by `past_id` stands for; none for any other name
pub fn parse_past(id: &str) -> Option<usize> {
    id.strip_prefix("past:")?.parse().ok()
}

/// `look.toml`: the figure in use, the one before it for one Undo, and the looks the user made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub now: Own,
    pub before: Option<Own>,
    /// newest first, each look once
    pub past: Vec<Past>,
}

/// bytes a look.toml may have
pub const LOOK_FILE: usize = 64 << 10;

impl Saved {
    /// Reads look.toml. What is not understood is left out, so a file from a newer version still
    /// gives a figure.
    pub fn parse(text: &str, rows: &Rows) -> Saved {
        if text.len() > LOOK_FILE {
            return Saved::default();
        }
        let Ok(t) = text.parse::<toml::Table>() else {
            return Saved::default();
        };
        let own = |t: &toml::Table| Own {
            used: Use::parse(t.get("use").and_then(|v| v.as_str()).unwrap_or("")),
            made: t.get("made").and_then(|v| v.as_bool()).unwrap_or(false),
            look: rows.clean(&look(t)),
        };
        let now = own(&t);
        let mut past: Vec<Past> = vec![];
        for p in t
            .get("past")
            .and_then(|p| p.as_array())
            .into_iter()
            .flatten()
        {
            let Some(p) = p.as_table() else { continue };
            let look = rows.clean(&look(p));
            if past.len() < PAST && !past.iter().any(|q| q.look == look) {
                let when = p.get("when").and_then(|w| w.as_integer()).unwrap_or(0);
                past.push(Past {
                    look,
                    when: when.max(0) as u64,
                });
            }
        }
        // a look made before there was a list of them is the first in it (an empty list is one the user has emptied)
        if now.made && now.used == Use::Look && t.get("past").is_none() {
            past.push(Past {
                look: now.look.clone(),
                when: 0,
            });
        }
        Saved {
            now,
            before: t.get("before").and_then(|b| b.as_table()).map(own),
            past,
        }
    }

    /// Keeps a look the user saved, first in the list; false when it was first already.
    pub fn remember(&mut self, look: &Look, when: u64) -> bool {
        if self.past.first().is_some_and(|p| p.look == *look) {
            return false;
        }
        self.past.retain(|p| p.look != *look);
        self.past.insert(
            0,
            Past {
                look: look.clone(),
                when,
            },
        );
        self.past.truncate(PAST);
        true
    }

    /// Drops one of the saved looks; false when there is no such one.
    pub fn forget(&mut self, i: usize) -> bool {
        if i >= self.past.len() {
            return false;
        }
        self.past.remove(i);
        true
    }

    pub fn text(&self) -> String {
        let table = |o: &Own| {
            let mut t = toml::Table::new();
            t.insert("use".into(), o.used.text().into());
            t.insert("made".into(), o.made.into());
            t.insert(
                "look".into(),
                toml::Value::Table(
                    o.look
                        .0
                        .iter()
                        .map(|(k, v)| (k.clone(), toml::Value::String(v.clone())))
                        .collect(),
                ),
            );
            t
        };
        let mut t = table(&self.now);
        t.insert("version".into(), 1.into());
        if let Some(b) = &self.before {
            t.insert("before".into(), toml::Value::Table(table(b)));
        }
        {
            let past = self.past.iter().map(|p| {
                let mut t = toml::Table::new();
                t.insert("when".into(), (p.when.min(i64::MAX as u64) as i64).into());
                t.insert(
                    "look".into(),
                    toml::Value::Table(
                        p.look
                            .0
                            .iter()
                            .map(|(k, v)| (k.clone(), toml::Value::String(v.clone())))
                            .collect(),
                    ),
                );
                toml::Value::Table(t)
            });
            t.insert("past".into(), toml::Value::Array(past.collect()));
        }
        format!(
            "# The figure of lutris-console. Written by the console; change it in the settings.\n{t}"
        )
    }
}

fn look(t: &toml::Table) -> Look {
    let rows = t.get("look").and_then(|l| l.as_table());
    Look(
        rows.into_iter()
            .flatten()
            .take(limits::SETS)
            .filter_map(|(k, v)| {
                v.as_str()
                    .filter(|s| s.len() <= limits::NAME)
                    .map(|s| (k.clone(), s.to_string()))
            })
            .collect(),
    )
}
