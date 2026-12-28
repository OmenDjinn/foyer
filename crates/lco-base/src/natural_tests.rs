use super::*;

fn sorted<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let mut v = names.to_vec();
    v.sort_by(|a, b| natural_cmp(a, b));
    v
}

#[test]
fn equal_text_is_equal() {
    assert_eq!(natural_cmp("Halo", "Halo"), Ordering::Equal);
    assert_eq!(natural_cmp("", ""), Ordering::Equal);
}

#[test]
fn order_is_antisymmetric() {
    for (a, b) in [("a", "b"), ("Doom", "Doom 3"), ("x", "")] {
        assert_eq!(natural_cmp(a, b), natural_cmp(b, a).reverse(), "{a} {b}");
    }
}

#[test]
fn a_prefix_sorts_first() {
    assert_eq!(natural_cmp("Doom", "Doom 3"), Ordering::Less);
}

#[test]
fn digit_runs_compare_as_numbers() {
    assert_eq!(natural_cmp("Game 2", "Game 10"), Ordering::Less);
    assert_eq!(natural_cmp("Game 10", "Game 9"), Ordering::Greater);
    assert_eq!(natural_cmp("FIFA 21", "FIFA 2002"), Ordering::Less);
    // equal length: the first digit that differs decides, not the last
    assert_eq!(natural_cmp("Game 21", "Game 12"), Ordering::Greater);
    assert_eq!(natural_cmp("Game 19", "Game 91"), Ordering::Less);
    assert_eq!(
        natural_cmp("x9y", "x10a"),
        Ordering::Less,
        "the number decides first"
    );
    assert_eq!(
        natural_cmp("v1.10", "v1.9"),
        Ordering::Greater,
        "each run on its own"
    );
    // leading zeros: the same value, then the bytes break the tie
    assert_eq!(natural_cmp("Game 007", "Game 7"), Ordering::Less);
    assert_eq!(natural_cmp("Game 007", "Game 8"), Ordering::Less);
    assert_eq!(natural_cmp("Game 007", "Game 6"), Ordering::Greater);
    assert_eq!(natural_cmp("Game 0", "Game 00"), Ordering::Less);
    // longer than Lutris's 16 places and than u64
    let (big, bigger) = ("Game 99999999999999999999", "Game 100000000000000000000");
    assert_eq!(natural_cmp(big, bigger), Ordering::Less);
    let (max, over) = ("Game 18446744073709551615", "Game 18446744073709551616");
    assert_eq!(natural_cmp(over, max), Ordering::Greater);
    // full-width digits fold to ASCII and count as a number
    assert_eq!(
        natural_cmp("Game \u{FF11}\u{FF10}", "Game 9"),
        Ordering::Greater
    );
    assert_eq!(
        sorted(&["Game 10", "Game 1", "Game 2", "Game 20", "Game 3"]),
        ["Game 1", "Game 2", "Game 3", "Game 10", "Game 20"]
    );
}

#[test]
fn case_and_unicode_form_do_not_split_neighbours() {
    assert_eq!(
        natural_cmp("alpha", "Beta"),
        Ordering::Less,
        "byte order puts B first"
    );
    assert_eq!(natural_cmp("Zelda", "apple"), Ordering::Greater);
    assert_eq!(
        natural_cmp("Straße 2", "STRASSE 10"),
        Ordering::Less,
        "full case folding"
    );
    // the same name but for case or form: never Equal, ordered by bytes
    assert_eq!(natural_cmp("Halo", "halo"), Ordering::Less);
    assert_eq!(natural_cmp("halo", "Halo"), Ordering::Greater);
    let (nfc, nfd) = ("Caf\u{e9} 2", "Cafe\u{301} 2");
    assert_ne!(natural_cmp(nfc, nfd), Ordering::Equal);
    // nothing sorts between two names that fold to the same text; their bytes order them (`e` < `é`)
    assert_eq!(
        sorted(&[nfc, "Café 10", "Cafe 1", "CAFÉ 3", nfd, "Cafés"]),
        ["Cafe 1", nfd, nfc, "CAFÉ 3", "Café 10", "Cafés"]
    );
}

/// Lutris's sidebar key, `get_natural_sort_key` (`L/util/strings.py`): digit runs zero-padded to 16
/// places, the rest case-folded, compared as strings. Used on ASCII names, where `fold` is `casefold`.
fn lutris_key(s: &str) -> String {
    let mut key = String::new();
    let mut run = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            run.push(c);
            continue;
        }
        if !run.is_empty() {
            key.push_str(&format!("{run:0>16}"));
            run.clear();
        }
        key.push_str(&fold(&c.to_string()));
    }
    if !run.is_empty() {
        key.push_str(&format!("{run:0>16}"));
    }
    key
}

#[test]
fn same_order_as_lutris_sidebar_key() {
    let names = [
        "Game 10",
        "Game 2",
        "game 1",
        "Doom",
        "Doom 3",
        "Doom II",
        "Half-Life 2",
        "Half-Life",
        "Half-Life 2: Episode One",
        "Age of Empires II",
        "FIFA 21",
        "FIFA 2002",
        "3D Pinball",
        "1942",
        "Zelda",
        "a",
        "B",
        "_x",
        "x-1",
        "x 1",
        "x.1",
        "x1",
        "x10",
        "X9",
        "Ys VIII",
        "Ys 8",
        "007 Legends",
        "Wolfenstein 3D",
        "Worms 2",
        "Worms Armageddon",
        "!Exclaim",
        "~Tilde",
        "Re:Zero",
    ];
    let mut lutris = names.to_vec();
    lutris.sort_by_key(|s| lutris_key(s));
    assert_eq!(sorted(&names), lutris);
}

#[test]
fn natural_cmp_is_a_total_order() {
    let names = [
        "",
        " ",
        "0",
        "00",
        "000",
        "1",
        "01",
        "a",
        "A",
        "a0",
        "a00",
        "a1",
        "a01",
        "a1b",
        "a01a",
        "a 1",
        "a-1",
        "a.1",
        "a/1",
        "a:1",
        "a~1",
        "ab",
        "AB",
        "aB",
        "Ab",
        "Game 2",
        "Game 10",
        "Game 010",
        "game 10",
        "Café",
        "Cafe\u{301}",
        "CAFÉ",
        "cafe",
        "Straße",
        "STRASSE",
        "strasse",
        "İ",
        "i\u{307}",
        "ı",
        "I",
        "i",
        "Ｈａｌｏ",
        "halo",
        "Halo²",
        "halo2",
        "\u{FF11}",
        "\u{FF11}0",
        "9",
        "z",
        "\u{10FFFF}",
        "\t",
        "\u{a0}",
    ];
    for a in names {
        for b in names {
            let (ab, ba) = (natural_cmp(a, b), natural_cmp(b, a));
            assert_eq!(ab, ba.reverse(), "antisymmetric: {a:?} {b:?}");
            assert_eq!(
                ab == Ordering::Equal,
                a == b,
                "Equal only for one text: {a:?} {b:?}"
            );
        }
    }
    // a comparator that agrees with one sorted line on every pair is a total order (transitive)
    let line = sorted(&names);
    for (i, a) in line.iter().enumerate() {
        for b in &line[i + 1..] {
            assert_eq!(natural_cmp(a, b), Ordering::Less, "{a:?} before {b:?}");
        }
    }
}
