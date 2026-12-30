#[test]
fn nothing_is_put_into_a_game_that_runs_and_a_test_has_no_modes_of_its_own_accord() {
    let me = include_str!("modes.rs");
    let at = me.find("pub(super) fn modes_invoke").unwrap();
    let body = &me[at..me[at..].find("pub(super) fn modes_named").unwrap() + at];
    // only the list to remove from and the removing itself come before the refusal
    let refuse = body.find("_ if runs => self.refuse(RUNS)").unwrap();
    for id in ["\"modes.save\" =>", "\"modes.undo\" =>", "modes.use:"] {
        assert!(body.rfind(id).unwrap() > refuse, "{id}");
    }
    let set = &me[me.find("pub(super) fn modes_set").unwrap()..];
    assert!(set.contains("None if test => return"));
    // the menus know the page
    let live = include_str!("../live.rs");
    assert!(live.contains("\"submenu\" if p.starts_with(modes::MENU)"));
    assert!(live.contains("id if self.modes_invoke(id, &key) => {}"));
    assert!(live.contains("of(saves::MENU).or(of(modes::MENU)).or(of(starts::MENU))"));
    assert!(include_str!("search.rs").contains("e.owner.starts_with(modes::MENU)"));
}
