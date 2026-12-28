//! M1c tidy-ups: a figure that sits does so on the floor, not on the edge of a panel.

mod common;

/// The clip says nothing of a floor that goes: the sit-down and the get-up end with the soles on the floor
/// (check.py holds every shoe within 4 mm of it), and the planner keeps the floor blob under the figure.
#[test]
fn avatar_m1c_sitting_is_on_the_floor() {
    for which in ["a", "b"] {
        let l = common::body(which);
        for name in ["sit", "sit-down", "get-up"] {
            let c = l
                .clips
                .iter()
                .find(|c| c.name == name)
                .unwrap_or_else(|| panic!("{which}: no clip {name}"));
            assert!(
                !c.says.hangs,
                "{which}: {name} must not hang (it sits on the floor)"
            );
        }
    }
}
