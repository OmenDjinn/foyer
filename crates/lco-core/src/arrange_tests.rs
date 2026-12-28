use super::*;

fn ids(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}
/// what is shown | what was taken out
fn seen(a: &Arranged, all: &str) -> String {
    let (l, out) = a.sort(ids(all).into_iter().map(|i| (i.clone(), i)).collect());
    format!("{} | {}", l.join(" "), out.join(" "))
}

const ALL: &str = "last:12 gallery downloads music tips";

#[test]
fn without_an_arrangement_all_is_as_the_theme_has_it() {
    let a = Arranged::default();
    assert_eq!(seen(&a, ALL), format!("{ALL} | "));
    assert_eq!(a.to_toml(), None);
}

#[test]
fn an_item_goes_to_its_place_and_the_others_keep_their_order() {
    let mut a = Arranged::default();
    assert!(a.place(&ids(ALL), "music", 0));
    assert_eq!(seen(&a, ALL), "music last:12 gallery downloads tips | ");
    assert!(a.place(&ids(ALL), "last:12", 3));
    assert_eq!(seen(&a, ALL), "music gallery downloads last:12 tips | ");
    // further than the end is the end
    assert!(a.place(&ids(ALL), "music", 99));
    assert_eq!(seen(&a, ALL), "gallery downloads last:12 tips music | ");
    assert!(!a.place(&ids(ALL), "nothing", 0));
}

#[test]
fn the_game_played_last_keeps_its_place_when_it_is_another_game() {
    let mut a = Arranged::default();
    a.place(&ids(ALL), "last:12", 2);
    assert_eq!(
        seen(&a, "last:7 gallery downloads music tips"),
        "gallery downloads last:7 music tips | "
    );
}

#[test]
fn what_is_taken_out_stands_apart_and_comes_back_where_it_is_put() {
    let mut a = Arranged::default();
    assert!(a.take_out(&ids(ALL), "gallery"));
    assert!(a.take_out(&ids(ALL), "tips"));
    assert_eq!(seen(&a, ALL), "last:12 downloads music | gallery tips");
    // twice is once
    assert!(!a.take_out(&ids(ALL), "tips"));
    assert!(a.place(&ids(ALL), "tips", 1));
    assert_eq!(seen(&a, ALL), "last:12 tips downloads music | gallery");
}

#[test]
fn the_last_one_stays() {
    let mut a = Arranged::default();
    let two = ids("a b");
    assert!(a.take_out(&two, "a"));
    assert!(!a.take_out(&two, "b"));
    assert_eq!(seen(&a, "a b"), "b | a");
}

#[test]
fn a_new_item_of_the_theme_stands_behind_the_one_it_follows_there() {
    let mut a = Arranged::default();
    a.place(&ids(ALL), "music", 0);
    assert_eq!(
        seen(&a, "first last:12 gallery new downloads music tips"),
        "first music last:12 gallery new downloads tips | "
    );
}

#[test]
fn an_item_that_is_away_for_a_while_finds_its_place_again() {
    let mut a = Arranged::default();
    a.place(&ids(ALL), "gallery", 4);
    assert_eq!(seen(&a, ALL), "last:12 downloads music tips gallery | ");
    // there are no captures now, and the user goes on arranging
    let without = "last:12 downloads music tips";
    assert!(a.place(&ids(without), "tips", 0));
    assert_eq!(seen(&a, without), "tips last:12 downloads music | ");
    assert_eq!(seen(&a, ALL), "tips gallery last:12 downloads music | ");
}

#[test]
fn it_is_kept_and_read_again_and_nonsense_is_nothing() {
    let mut a = Arranged::default();
    a.place(&ids(ALL), "music", 0);
    a.take_out(&ids(ALL), "tips");
    let t = a.to_toml().unwrap();
    assert_eq!(Arranged::of(Some(&t)), a);
    let v: toml::Table = "a = 3\nb = { order = 7, out = [1, \"x\", \"x\"] }\n"
        .parse()
        .unwrap();
    assert_eq!(Arranged::of(v.get("a")), Arranged::default());
    assert_eq!(Arranged::of(v.get("b")).out, ["x"]);
    assert_eq!(Arranged::of(None), Arranged::default());
}

#[test]
fn games_of_one_list_are_items_of_their_own() {
    let mut a = Arranged::default();
    assert!(a.place(&ids("game:1 game:2 x"), "game:2", 0));
    assert_eq!(seen(&a, "game:1 game:2 x"), "game:2 game:1 x | ");
}
