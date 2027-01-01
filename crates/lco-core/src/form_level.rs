//! How a form is gone into, made once for every host (Theme API 1.21): the level a form stands at (its pages, the rows of
//! one page, the choices or the pairs of one row), and what A, B, Left and Right and the cursor mean at each level.
//!
//! The NXE Settings screen used to keep this in `.slint` (`in-page`, `sub`, `grouped`, `own-back`, `look()`, `to()`,
//! `into()`, `act()`, `turn()`, `out-of()`). Each function here holds what one of them did; the tests in
//! `form_level_tests.rs` pin the old results branch by branch. The module has no UI: a host puts the answers into the
//! API (`Form.level`, `sub-row`, `own-back`) and runs the [`Act`] a key's answer names with its own functions.

/// Where the form stands inside: the state a host keeps for the form that is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// a page's rows are shown (A went into the page), not the list of pages
    pub in_page: bool,
    /// the row whose choices or pairs are shown; -1 when none
    pub sub: i32,
}

impl Default for State {
    fn default() -> State {
        State {
            in_page: false,
            sub: -1,
        }
    }
}

/// What changed when a host shows a form again, for [`State::after`]. The old `.slint` screen began again at its list at
/// these points (`changed form-id`, `changed at-page`, `changed page-key`, and a screen built anew).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Change {
    /// the screen that draws the form comes anew (its route was not the one before)
    pub anew: bool,
    /// another form (`Form.id` changed)
    pub form: bool,
    /// another page of the same form: `Form.page` changed, or, on a controller page, the page key (`Forms.cursor-page`)
    pub page: bool,
}

impl State {
    /// Where the form stands after `c`: a new screen or another form stands on its list, another page shows its rows
    /// (no choices or pairs open), and anything else keeps the place.
    pub fn after(self, c: Change) -> State {
        if c.anew || c.form {
            State::default()
        } else if c.page {
            State { sub: -1, ..self }
        } else {
            self
        }
    }
}

/// One row of a form, as far as the drill-down needs it.
#[derive(Debug, Clone, Default)]
pub struct Row<'a> {
    /// `FormRow.id`
    pub id: &'a str,
    /// `FormRow.kind`
    pub kind: &'a str,
    /// `FormRow.opens` ("choices" when A opens its choices, "page" when the row stands for a page)
    pub opens: &'a str,
    /// `FormRow.placeholder`
    pub placeholder: &'a str,
    /// `FormRow.enabled`
    pub enabled: bool,
    /// `FormRow.flag`
    pub flag: bool,
    /// `FormRow.unset`
    pub unset: bool,
    /// `FormRow.selected`
    pub selected: i32,
    /// how many choices the row has
    pub choices: usize,
    /// the ids of the row's pairs
    pub pairs: Vec<&'a str>,
}

/// The parts of `Form` the drill-down reads.
#[derive(Debug, Clone, Default)]
pub struct Shape<'a> {
    /// the rows of the open page
    pub rows: Vec<Row<'a>>,
    /// how many pages the form has
    pub pages: usize,
    /// the open page
    pub page: i32,
    /// `Form.page-ids`
    pub page_ids: Vec<&'a str>,
    /// `Form.page-icons`: "child", "group", "open", "dirty" or ""
    pub page_icons: Vec<&'a str>,
    /// `Form.direct`
    pub direct: bool,
    /// `Form.nested`
    pub nested: bool,
    /// the form is drawn as launch options (see [`is_props`])
    pub props: bool,
    /// `Form.can-save`
    pub can_save: bool,
}

/// Where a form stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// the list of pages
    Pages,
    /// the rows of the open page
    Rows,
    /// the choices of row `sub`
    Choices,
    /// the pairs of row `sub`
    Pairs,
}

impl Level {
    /// The word of `Form.level`.
    pub fn word(self) -> &'static str {
        match self {
            Level::Pages => "pages",
            Level::Rows => "rows",
            Level::Choices => "choices",
            Level::Pairs => "pairs",
        }
    }
}

/// What a host does for a key; it calls the function of the API that has the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// `Forms.set-page-id`
    SetPageId(String),
    /// `Forms.set-page`
    SetPage(usize),
    /// `Forms.activate`
    Activate(String),
    /// `Forms.save`
    Save,
    /// `Forms.edit-pair(owner, pair, "value")`
    EditPair {
        /// the row that owns the pairs
        owner: String,
        /// the pair
        pair: String,
    },
    /// `Forms.add-pair`
    AddPair(String),
    /// `Forms.toggle-choice`
    ToggleChoice {
        /// the row
        owner: String,
        /// the choice
        choice: usize,
    },
    /// `Forms.choose`
    Choose {
        /// the row
        owner: String,
        /// the choice
        choice: usize,
    },
    /// `Forms.set-flag`
    SetFlag {
        /// the row
        id: String,
        /// the new value
        on: bool,
    },
    /// `Forms.step`
    Step {
        /// the row
        id: String,
        /// +1 or -1
        d: i32,
    },
}

/// Where the cursor goes after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    /// it stays (and A plays no sound)
    None,
    /// to this list index
    To(usize),
    /// to the page that is open once the host has run the [`Act`]
    OpenPage,
}

/// A key's answer: what to do, and where the cursor goes after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// what the host runs first
    pub act: Option<Act>,
    /// where the cursor goes
    pub jump: Jump,
}

impl Outcome {
    fn none() -> Outcome {
        Outcome {
            act: None,
            jump: Jump::None,
        }
    }
    fn act(a: Act) -> Outcome {
        Outcome {
            act: Some(a),
            jump: Jump::None,
        }
    }
}

/// Is a form drawn as launch options? The NXE screens say so with `props`: the route "properties" (a game's launch options and the
/// global ones shown in their own place), or Settings showing a form of style "properties". `route` is the place on top, `style` is `Form.style`.
pub fn is_props(route: &str, style: &str) -> bool {
    route == "properties" || style == "properties"
}

fn direct_eff(s: &Shape) -> bool {
    !s.props && s.direct
}

/// `Form.level`.
pub fn level(s: &Shape, st: &State) -> Level {
    if s.pages > 1 && !st.in_page && !direct_eff(s) {
        return Level::Pages;
    }
    match usize::try_from(st.sub).ok().and_then(|i| s.rows.get(i)) {
        Some(r) if r.kind == "pairs" => Level::Pairs,
        Some(_) => Level::Choices,
        None => Level::Rows,
    }
}

/// `Form.sub-row`.
pub fn sub_row(s: &Shape, st: &State) -> i32 {
    match level(s, st) {
        Level::Choices | Level::Pairs => st.sub,
        _ => -1,
    }
}

/// `Form.own-back`.
pub fn own_back(s: &Shape, st: &State) -> bool {
    let lv = level(s, st);
    let grouped = !s.props && s.nested && !direct_eff(s);
    matches!(lv, Level::Choices | Level::Pairs)
        || (lv == Level::Pages && grouped)
        || (lv != Level::Pages && !direct_eff(s) && s.pages > 1)
}

fn page_id<'a>(s: &Shape<'a>) -> &'a str {
    usize::try_from(s.page)
        .ok()
        .and_then(|i| s.page_ids.get(i))
        .copied()
        .unwrap_or("")
}

fn icon<'a>(s: &Shape<'a>, i: usize) -> &'a str {
    s.page_icons.get(i).copied().unwrap_or("")
}

/// `Forms.press(i)`: A on list index `i`.
pub fn press(s: &Shape, st: &mut State, i: usize) -> Outcome {
    match level(s, st) {
        Level::Pages => {
            let open = i as i32 == s.page;
            if open && icon(s, i) == "group" {
                Outcome {
                    act: Some(Act::SetPageId(format!("{}/", page_id(s)))),
                    jump: Jump::To(0),
                }
            } else if open && icon(s, i) == "open" {
                Outcome::act(Act::Activate(page_id(s).to_string()))
            } else if i < s.pages {
                st.in_page = true;
                Outcome {
                    act: None,
                    jump: Jump::To(0),
                }
            } else if i == s.pages && s.can_save {
                Outcome::act(Act::Save)
            } else {
                Outcome::none()
            }
        }
        Level::Pairs => {
            let owner = &s.rows[st.sub as usize];
            match i.cmp(&owner.pairs.len()) {
                std::cmp::Ordering::Less => Outcome::act(Act::EditPair {
                    owner: owner.id.to_string(),
                    pair: owner.pairs[i].to_string(),
                }),
                std::cmp::Ordering::Equal => Outcome::act(Act::AddPair(owner.id.to_string())),
                std::cmp::Ordering::Greater => Outcome::none(),
            }
        }
        Level::Choices => {
            let owner = &s.rows[st.sub as usize];
            if i >= owner.choices {
                return Outcome::none();
            }
            let (owner_id, old) = (owner.id.to_string(), st.sub as usize);
            if owner.kind == "multichoice" {
                Outcome::act(Act::ToggleChoice {
                    owner: owner_id,
                    choice: i,
                })
            } else {
                st.sub = -1;
                Outcome {
                    act: Some(Act::Choose {
                        owner: owner_id,
                        choice: i,
                    }),
                    jump: Jump::To(old),
                }
            }
        }
        Level::Rows => {
            let Some(r) = s.rows.get(i).filter(|r| r.enabled) else {
                return Outcome::none();
            };
            if r.kind == "toggle" {
                Outcome::act(Act::SetFlag {
                    id: r.id.to_string(),
                    on: r.unset || !r.flag,
                })
            } else if r.opens == "choices" {
                st.sub = i as i32;
                Outcome {
                    act: None,
                    jump: Jump::To(if r.kind == "choice" {
                        r.selected.max(0) as usize
                    } else {
                        0
                    }),
                }
            } else if r.kind == "number" && r.placeholder == "type" {
                Outcome::act(Act::Activate(r.id.to_string()))
            } else if matches!(r.kind, "number" | "slider" | "rating") {
                Outcome::act(Act::Step {
                    id: r.id.to_string(),
                    d: 1,
                })
            } else if r.opens == "page" || !matches!(r.kind, "info" | "readonly" | "section") {
                Outcome::act(Act::Activate(r.id.to_string()))
            } else {
                Outcome::none()
            }
        }
    }
}

/// `Forms.back()`: B while `Form.own-back`.
pub fn back(s: &Shape, st: &mut State) -> Outcome {
    match level(s, st) {
        Level::Choices | Level::Pairs => {
            let old = st.sub as usize;
            st.sub = -1;
            Outcome {
                act: None,
                jump: Jump::To(old),
            }
        }
        Level::Pages => Outcome {
            act: Some(Act::SetPageId("..".into())),
            jump: Jump::OpenPage,
        },
        Level::Rows => {
            st.in_page = false;
            Outcome {
                act: None,
                jump: Jump::OpenPage,
            }
        }
    }
}

/// `Forms.nudge(i, d)`: Left (-1) or Right (+1) on list index `i`.
pub fn nudge(s: &Shape, st: &State, i: usize, d: i32) -> Option<Act> {
    if level(s, st) != Level::Rows {
        return None;
    }
    let r = s.rows.get(i).filter(|r| r.enabled)?;
    match r.kind {
        "toggle" if r.unset || r.flag != (d > 0) => Some(Act::SetFlag {
            id: r.id.to_string(),
            on: d > 0,
        }),
        "choice" | "number" | "slider" | "rating" => Some(Act::Step {
            id: r.id.to_string(),
            d,
        }),
        _ => None,
    }
}

/// `Forms.look(i)`: the cursor moved to list index `i`; on the pages level the page under it is shown.
pub fn look(s: &Shape, st: &State, i: usize) -> Option<Act> {
    if level(s, st) != Level::Pages || i >= s.pages || i as i32 == s.page {
        return None;
    }
    Some(match s.page_ids.get(i) {
        Some(id) => Act::SetPageId((*id).to_string()),
        None => Act::SetPage(i),
    })
}

#[cfg(test)]
#[path = "form_level_tests.rs"]
mod tests;
