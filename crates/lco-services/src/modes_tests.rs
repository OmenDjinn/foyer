use super::*;

fn kept(name: &str) -> Preset {
    Preset {
        id: engine::id_of(name),
        name: name.into(),
        ..Default::default()
    }
}

#[test]
fn the_first_usual_name_that_is_free_is_offered() {
    assert_eq!(free_name(&[]), "Performance");
    assert_eq!(free_name(&[kept("performance")]), "Fidelity");
    assert_eq!(free_name(&[kept("Fidelity")]), "Performance");
    let all = [kept("Performance"), kept("Fidelity"), kept("Balanced")];
    assert_eq!(free_name(&all), "");
}

#[test]
fn a_mode_the_game_has_now_says_so_before_the_last_one_used() {
    let on = vec!["fidelity".to_string()];
    assert_eq!(mark("fidelity", &on, Some("fidelity")), "On now");
    assert_eq!(mark("performance", &on, Some("performance")), "Last used");
    assert_eq!(mark("performance", &on, None), "");
    assert_eq!(mark("performance", &[], Some("fidelity")), "");
}
