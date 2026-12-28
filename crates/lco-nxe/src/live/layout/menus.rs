//! The Virtual menus page: the radial menus a button can open, their rows and what a row changes.
//! Pure like the model. SPDX-License-Identifier: GPL-3.0-only
use super::model::*;
use super::*;

/// The keys and mouse buttons an entry can press, with the one it has.
fn chord_choices(now: Option<&Target>, key: &str) -> Vec<(String, String)> {
    let mut l: Vec<Option<Target>> = MOUSE_BUTTONS
        .iter()
        .map(|m| Some(Target::Mouse(*m)))
        .collect();
    l.extend(key_list().into_iter().map(|k| Some(Target::Key(k))));
    if let Some(n) = now
        && !l.contains(&Some(n.clone()))
    {
        l.push(Some(n.clone()));
    }
    l.iter()
        .map(|t| (target_id(t), target_label(t, key)))
        .collect()
}

/// The mouse buttons the entries take, in the picker's order.
const MOUSE_BUTTONS: [MouseBtn; 5] = [
    MouseBtn::Left,
    MouseBtn::Right,
    MouseBtn::Middle,
    MouseBtn::Side,
    MouseBtn::Extra,
];

/// The rows of the page: the list of menus, or the menu `c.menu` is open on.
pub(super) fn menu_rows(c: &Ctx, full: &PlayerLayout, _own: bool, l: &mut Vec<LRow>) {
    let open = c.menu.filter(|i| *i < full.menus.len());
    match open {
        None => list_rows(full, l),
        Some(i) => edit_rows(full, i, l),
    }
    if !lco_desktop::layout_sets::overlay_on() {
        l.push(LRow::info(
            "lay:overlayoff",
            "The overlay is off",
            "Radial menus do not open until it is on again.",
        ));
    }
    if !c.feat().menus {
        l.push(LRow::info(
            "lay:nomenus",
            NEEDS_PATCHED,
            "Its radial menus are missing, so a button cannot open one yet.",
        ));
    }
}

fn list_rows(full: &PlayerLayout, l: &mut Vec<LRow>) {
    if full.menus.is_empty() {
        l.push(LRow::info(
            "vm:none",
            "No virtual menus yet",
            "A ring of choices that a button opens.",
        ));
    }
    for (i, m) in full.menus.iter().enumerate() {
        let n = m.entries.len();
        let side = match m.stick {
            MenuStick::Left => "left stick",
            MenuStick::Right => "right stick",
        };
        l.push(LRow::button(
            &format!("vm:open:{i}"),
            &format!("{} ({n} entries, {side})", m.name),
            "Change what is in the menu.",
        ));
    }
    if full.menus.len() < MAX_MENUS {
        l.push(LRow::button(
            "vm:new",
            "New virtual menu",
            "Then give a button \"Virtual menu\" on the Buttons page.",
        ));
    }
}

fn edit_rows(full: &PlayerLayout, i: usize, l: &mut Vec<LRow>) {
    let m = &full.menus[i];
    l.push(LRow::button(
        "vm:back",
        "Back to the menus",
        "The list of virtual menus.",
    ));
    let mut pv = LRow::button(
        "vm:preview",
        "Preview",
        "The ring as a game shows it. Left and right turn through the slices.",
    );
    pv.text = m.name.clone();
    pv.flag = m.center_cancel;
    pv.choices = m
        .entries
        .iter()
        .enumerate()
        .map(|(k, e)| (k.to_string(), e.label.clone()))
        .collect();
    l.push(pv);
    l.push(LRow::button(
        "vm:name",
        &format!("Name: {}", m.name),
        "What the menu is called here.",
    ));
    l.push(LRow::pick(
        "vm:stick",
        "Stick",
        ids(&[("left", "Left stick"), ("right", "Right stick")]),
        match m.stick {
            MenuStick::Left => "left",
            MenuStick::Right => "right",
        },
        "The stick that points at a slice.",
    ));
    l.push(LRow::pick(
        "vm:act",
        "Choose by",
        ids(&[
            ("release", "Letting go of the button"),
            ("click", "Pressing A"),
        ]),
        match m.activation {
            Activation::Release => "release",
            Activation::Click => "click",
        },
        "When the slice that is pointed at is pressed.",
    ));
    l.push(LRow::toggle(
        "vm:center",
        "Middle cancels",
        m.center_cancel,
        "Letting go with the stick in the middle presses nothing.",
    ));
    // the right stick is also what the gyro offsets in its stick mode: the pointed slice would shake
    if m.stick == MenuStick::Right
        && full
            .gyro
            .as_ref()
            .is_some_and(|g| g.mode == GyroMode::Stick)
    {
        l.push(LRow::info(
            "vm:gyro",
            "Right stick and gyro",
            "The gyro moves the right stick, so the pointed slice will wobble. Use the left stick or turn the gyro off.",
        ));
    }
    for (id, label, help, unit) in [
        (
            "vm:sel",
            "Reach",
            "How far the stick goes to point at a slice.",
            " %",
        ),
        (
            "vm:size",
            "Size",
            "How much of the screen the ring takes.",
            " %",
        ),
        ("vm:opa", "Opacity", "How solid the ring is.", " %"),
    ] {
        let spec = menu_slider(id, m).unwrap_or((0.0, 0.0, 0.0, 0.0));
        l.push(LRow::slider(id, label, spec, unit, help));
    }
    for (k, e) in m.entries.iter().enumerate() {
        l.push(LRow::section(
            &format!("lay:s:vm-e{k}"),
            &format!("Entry {}", k + 1),
        ));
        l.push(LRow::button(
            &format!("vm:e:{k}:label"),
            &format!("Label: {}", e.label),
            "The text on the slice.",
        ));
        let one = e.chord.len() == 1;
        for (j, t) in e.chord.iter().enumerate() {
            let mut ch = chord_choices(Some(t), "");
            // the plain choice stands first: the picker reads those as a prefix
            if !one {
                ch.insert(0, ("gone".into(), "Take it out".into()));
            }
            l.push(LRow::pick(
                &format!("vm:e:{k}:k:{j}"),
                &if one {
                    "Presses".to_string()
                } else {
                    format!("Key {}", j + 1)
                },
                ch,
                &target_id(&Some(t.clone())),
                "What the slice presses. Keys held together go in one entry.",
            ));
        }
        if e.chord.len() < MAX_CHORD {
            l.push(LRow::pick(
                &format!("vm:e:{k}:k:add"),
                "Press one more",
                chord_choices(None, ""),
                "",
                "Another key or mouse button pressed together with the others.",
            ));
        }
        if m.entries.len() > MIN_ENTRIES {
            l.push(LRow::button(
                &format!("vm:e:{k}:del"),
                "Remove this entry",
                "A menu keeps at least two.",
            ));
        }
    }
    if m.entries.len() < MAX_ENTRIES {
        l.push(LRow::button("vm:add", "New entry", "Another slice."));
    }
    let mut del = LRow::button(
        "vm:delete",
        "Delete this menu",
        "Buttons that open it do nothing.",
    );
    del.badge = String::new();
    l.push(del);
}

/// A slider of the menu being edited: its value, smallest, largest and step.
pub(super) fn menu_slider(id: &str, m: &VirtualMenu) -> Option<(f64, f64, f64, f64)> {
    Some(match id {
        "vm:sel" => (
            (m.select_deflection as f64 * 100.0).round(),
            20.0,
            90.0,
            5.0,
        ),
        "vm:size" => ((m.size as f64 * 100.0).round(), 20.0, 70.0, 5.0),
        "vm:opa" => ((m.opacity as f64 * 100.0).round(), 30.0, 100.0, 5.0),
        _ => return None,
    })
}

/// A slider of menu `i` moved one step, left (-1) or right (+1); `None` at its end or for another row.
pub(super) fn menu_step(id: &str, d: f64, i: usize, pl: &PlayerLayout) -> Option<What> {
    let (v, lo, hi, step) = menu_slider(id, pl.menus.get(i)?)?;
    let nv = (v + step * d.signum()).clamp(lo, hi);
    if (nv - v).abs() < 1e-9 {
        return None;
    }
    let f = (nv / 100.0) as f32;
    Some(What::Menu(
        i,
        match id {
            "vm:sel" => M::Select(f),
            "vm:size" => M::Size(f),
            _ => M::Opacity(f),
        },
    ))
}

/// Is `id` a slider row of a menu?
pub(super) fn is_menu_slider(id: &str) -> bool {
    matches!(id, "vm:sel" | "vm:size" | "vm:opa")
}

/// A choice of a row of menu `i`.
pub(super) fn menu_choose(id: &str, choice: &str, i: usize) -> Option<What> {
    let m = |c: M| Some(What::Menu(i, c));
    match id {
        "vm:stick" => m(M::Stick(match choice {
            "left" => MenuStick::Left,
            "right" => MenuStick::Right,
            _ => return None,
        })),
        "vm:act" => m(M::Act(match choice {
            "release" => Activation::Release,
            "click" => Activation::Click,
            _ => return None,
        })),
        _ => {
            // "vm:e:<entry>:k:<place>" or "vm:e:<entry>:k:add"
            let rest = id.strip_prefix("vm:e:")?;
            let (k, rest) = rest.split_once(':')?;
            let k: usize = k.parse().ok()?;
            let place = rest.strip_prefix("k:")?;
            let at = if place == "add" {
                usize::MAX
            } else {
                place.parse().ok()?
            };
            let t = if choice == "gone" {
                None
            } else {
                // an entry's keys are rows of their own, so a chord cannot nest here
                match parse_target(choice)?? {
                    Target::Chord(_) => return None,
                    t => Some(t),
                }
            };
            m(M::Key(k, at, t))
        }
    }
}

/// A switch of menu `i` turned.
pub(super) fn menu_flag(id: &str, on: bool, i: usize) -> Option<What> {
    (id == "vm:center").then_some(What::Menu(i, M::Center(on)))
}

/// A button of the page that changes the layout at once (the others open a list or ask): the change.
pub(super) fn menu_press(id: &str, i: Option<usize>) -> Option<What> {
    match id {
        "vm:new" => Some(What::New(Made::Menu, None)),
        "vm:add" => Some(What::Menu(i?, M::Add)),
        _ => {
            let k = id
                .strip_prefix("vm:e:")?
                .strip_suffix(":del")?
                .parse()
                .ok()?;
            Some(What::Menu(i?, M::Remove(k)))
        }
    }
}
