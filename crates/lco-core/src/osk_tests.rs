use super::*;

fn press_all(e: &mut Entry, keys: &[&str], most: usize) {
    for k in keys {
        assert!(e.press(k, most), "{k} is a key");
    }
}

#[test]
fn a_new_entry_has_its_cursor_at_the_end() {
    let e = Entry::new("url", "héllo");
    assert_eq!(e.cursor, 5);
    assert_eq!(e.text(), "héllo");
    assert_eq!(e.before(), "héllo");
    assert_eq!(e.page, ALPHA);
    assert!(!e.shift);
}

#[test]
fn keys_type_move_and_erase() {
    let mut e = Entry::new("x", "");
    press_all(
        &mut e,
        &["char:a", "char:c", "left", "char:b", "right", "space"],
        60,
    );
    assert_eq!(e.text(), "abc ");
    press_all(&mut e, &["backspace", "left", "left", "delete"], 60);
    assert_eq!(e.text(), "ac");
    assert_eq!(e.before(), "a");
    press_all(&mut e, &["left", "left", "left", "backspace"], 60);
    assert_eq!((e.cursor, e.text().as_str()), (0, "ac"));
    press_all(&mut e, &["right", "right", "right", "delete"], 60);
    assert_eq!((e.cursor, e.text().as_str()), (2, "ac"));
    press_all(&mut e, &["clear"], 60);
    assert_eq!((e.cursor, e.text().as_str()), (0, ""));
}

#[test]
fn the_shift_lasts_one_letter_and_typing_keeps_it() {
    let mut e = Entry::new("x", "");
    press_all(&mut e, &["shift", "char:A", "char:b"], 60);
    assert_eq!(e.text(), "Ab");
    assert!(!e.shift);
    e.press("shift", 60);
    e.type_text("cd", 60);
    assert!(e.shift, "a real keyboard's text leaves the shift alone");
    e.press("shift", 60);
    assert!(!e.shift);
}

#[test]
fn pages_switch() {
    let mut e = Entry::new("x", "");
    e.press("symbols", 60);
    assert_eq!(e.page, SYMBOLS);
    e.press("alpha", 60);
    assert_eq!(e.page, ALPHA);
}

#[test]
fn the_text_stops_at_its_longest() {
    let mut e = Entry::new("x", "abc");
    press_all(&mut e, &["char:d", "space", "char:ef"], 4);
    assert_eq!(e.text(), "abcd");
    e.type_text("xyz", 5);
    assert_eq!(e.text(), "abcdx");
}

#[test]
fn typed_text_leaves_control_chars_out() {
    let mut e = Entry::new("x", "");
    e.type_text("a\nb\tc\u{7f}", 60);
    assert_eq!(e.text(), "abc");
}

#[test]
fn unknown_words_change_nothing() {
    let mut e = Entry::new("x", "ab");
    assert!(!e.press("done", 60));
    assert!(!e.press("enter", 60));
    assert!(!e.press("", 60));
    assert_eq!(e, Entry::new("x", "ab"));
}

#[test]
fn move_by_stays_inside() {
    let mut e = Entry::new("x", "abc");
    e.move_by(-10);
    assert_eq!(e.cursor, 0);
    e.move_by(2);
    assert_eq!(e.cursor, 2);
    e.move_by(10);
    assert_eq!(e.cursor, 3);
}

fn labels(r: &[Key]) -> String {
    r.iter()
        .map(|k| k.label.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_page_of_letters() {
    let r = rows(ALPHA, false, false);
    assert_eq!(r.len(), 5);
    assert_eq!(labels(&r[0]), "1 2 3 4 5 6 7 8 9 0 \u{232b}");
    assert_eq!(labels(&r[1]), "q w e r t y u i o p");
    assert_eq!(labels(&r[2]), "a s d f g h j k l -");
    assert_eq!(labels(&r[3]), "\u{21e7} z x c v b n m , .");
    assert_eq!(labels(&r[4]), "?123 Space \u{2190} \u{2192} Clear Done");
    // the NXE keyboard knows the standard rows by these (keyboard.slint `ours`)
    assert_eq!(r[1][0].action, "char:q");
    assert_eq!(r[1].len(), 10);
    let wide: Vec<u8> = r[4].iter().map(|k| k.wide).collect();
    assert_eq!(wide, [2, 5, 1, 1, 2, 2]);
    assert!(r.iter().flatten().all(|k| !k.active));
}

#[test]
fn the_shift_lights_its_key_and_makes_capitals() {
    let r = rows(ALPHA, true, false);
    assert_eq!(labels(&r[1]), "Q W E R T Y U I O P");
    assert_eq!(r[1][0].action, "char:Q");
    let lit: Vec<&str> = r
        .iter()
        .flatten()
        .filter(|k| k.active)
        .map(|k| k.action.as_str())
        .collect();
    assert_eq!(lit, ["shift"]);
    // digits have no capitals
    assert_eq!(r[0][0].action, "char:1");
}

#[test]
fn an_address_has_a_slash() {
    let r = rows(ALPHA, false, true);
    assert_eq!(r[2].last().unwrap().action, "char:/");
}

#[test]
fn the_page_of_symbols() {
    let r = rows(SYMBOLS, true, false);
    assert_eq!(labels(&r[0]), "! @ # $ % ^ & * ( ) \u{232b}");
    assert_eq!(r[3].last().unwrap().action, "alpha");
    assert_eq!(r[4][0].action, "alpha");
    assert_eq!(r[4][0].kind, "symbols");
    // the shift is no capital here
    assert_eq!(r[2][0].action, "char:;");
}

// ---- the keys around the pad's own: `pad_grid` and `side_keys` (what keyboard.slint used to work out)

fn grid_text(g: &[Vec<Key>]) -> Vec<String> {
    g.iter()
        .map(|r| r.iter().map(|k| k.label.as_str()).collect())
        .collect()
}

fn grid_actions(g: &[Vec<Key>]) -> Vec<String> {
    g.iter()
        .map(|r| {
            r.iter()
                .map(|k| k.action.clone())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn the_console_letters_are_four_rows_of_ten() {
    let g = pad_grid(ALPHA, "text", false, &rows(ALPHA, false, false));
    assert_eq!(
        grid_text(&g),
        ["abcdefg123", "hijklmn456", "opqrstu789", "vwxyz-@_0."]
    );
    assert!(
        g.iter()
            .flatten()
            .all(|k| k.wide == 1 && k.enabled && !k.active && k.kind == "char")
    );
    assert_eq!(
        grid_actions(&g)[0],
        "char:a char:b char:c char:d char:e char:f char:g char:1 char:2 char:3"
    );
}

#[test]
fn shift_or_caps_make_the_grid_capitals() {
    // shift: the rows are the capitals already, and the plan is told too
    let g = pad_grid(ALPHA, "text", true, &rows(ALPHA, true, false));
    assert_eq!(grid_text(&g)[0], "ABCDEFG123");
    assert_eq!(
        grid_actions(&g)[3],
        "char:V char:W char:X char:Y char:Z char:- char:@ char:_ char:0 char:."
    );
    // caps alone: the host's rows stay lower case, the input `upper` does it
    let g = pad_grid(ALPHA, "text", true, &rows(ALPHA, false, false));
    assert_eq!(grid_text(&g)[2], "OPQRSTU789");
}

#[test]
fn the_at_sign_is_a_slash_for_addresses_and_paths() {
    for (layout, at) in [
        ("text", '@'),
        ("email", '@'),
        ("url", '/'),
        ("path", '/'),
        ("password", '@'),
    ] {
        let g = pad_grid(ALPHA, layout, false, &rows(ALPHA, false, layout == "url"));
        assert_eq!(g[3][6].label, at.to_string(), "{layout}");
        assert_eq!(g[3][6].action, format!("char:{at}"), "{layout}");
    }
}

#[test]
fn the_typewriter_grid_has_the_digits_on_top_and_ten_keys_in_every_row() {
    let g = type_grid(ALPHA, "text", false, &rows(ALPHA, false, false));
    assert_eq!(
        grid_text(&g),
        ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.-"]
    );
    assert!(
        g.iter()
            .flatten()
            .all(|k| k.wide == 1 && k.enabled && k.kind == "char")
    );
    assert_eq!(g[1][0].action, "char:q");
    let upper = type_grid(ALPHA, "text", true, &rows(ALPHA, true, false));
    assert_eq!(grid_text(&upper)[2], "ASDFGHJKL'");
    // what an address or a password needs is on the page of letters
    for (layout, third) in [
        ("url", "asdfghjkl/"),
        ("path", "asdfghjkl/"),
        ("email", "asdfghjkl@"),
        ("password", "asdfghjkl@"),
    ] {
        let g = type_grid(ALPHA, layout, false, &rows(ALPHA, false, layout == "url"));
        assert_eq!(grid_text(&g)[2..], [third, "zxcvbnm._-"], "{layout}");
    }
    // every other page is the one of the pad grid
    let symbols = rows(SYMBOLS, false, false);
    assert_eq!(
        type_grid(SYMBOLS, "text", false, &symbols),
        pad_grid(SYMBOLS, "text", false, &symbols)
    );
}

#[test]
fn the_symbols_page_loses_the_edges_and_the_last_row() {
    let g = pad_grid(SYMBOLS, "text", false, &rows(SYMBOLS, false, false));
    let counts: Vec<usize> = g.iter().map(Vec::len).collect();
    assert_eq!(counts, [10, 10, 12, 10]);
    assert_eq!(grid_text(&g)[0], "!@#$%^&*()");
    assert_eq!(grid_text(&g)[3], "0123456789");
}

fn plan_of(rows: &[Vec<(&'static str, &'static str)>], page: &str) -> GridPlan {
    grid_plan(
        page,
        "text",
        false,
        rows.len(),
        |r| rows[r].len(),
        |r, c| matches!(rows[r][c].0, "char" | "other"),
        |r, c| rows[r][c].1.to_string(),
    )
}

#[test]
fn an_empty_row_in_the_middle_stays_and_only_the_last_is_dropped() {
    let c = ("char", "char:x");
    let n = ("done", "done");
    let rows = vec![vec![c, c], vec![n, n], vec![c], vec![c, n]];
    // row 1 has nothing that types and stays as an empty line; the last has one key and a done key
    assert_eq!(
        plan_of(&rows, SYMBOLS),
        GridPlan::Slices(vec![(0, 2), (1, 0), (0, 1), (0, 1)])
    );
    let rows = vec![vec![c, c], vec![c], vec![n, n]];
    assert_eq!(
        plan_of(&rows, SYMBOLS),
        GridPlan::Slices(vec![(0, 2), (0, 1)])
    );
    assert_eq!(plan_of(&[], ALPHA), GridPlan::Slices(vec![]));
}

#[test]
fn a_last_row_of_one_key_stays() {
    let c = ("char", "char:x");
    let n = ("backspace", "backspace");
    // a key and a backspace after it: one typing key, the row stays
    let rows = vec![vec![c, c], vec![c, n]];
    assert_eq!(
        plan_of(&rows, SYMBOLS),
        GridPlan::Slices(vec![(0, 2), (0, 1)])
    );
    // a kind "other" key (Today) types, and so does a key behind a leading edge key
    let t = ("other", "today");
    let rows = vec![vec![n, c, c], vec![t]];
    assert_eq!(
        plan_of(&rows, SYMBOLS),
        GridPlan::Slices(vec![(1, 2), (0, 1)])
    );
}

#[test]
fn other_alphabets_are_not_the_console_letters() {
    // five rows, the second of ten keys, but it does not begin with q
    let mut r = rows(ALPHA, false, false);
    r[1][0] = ch('w');
    let g = pad_grid(ALPHA, "text", false, &r);
    assert_eq!(g.len(), 4);
    assert_eq!(grid_text(&g)[1], "wwertyuiop");
    // the page decides too
    assert_eq!(
        pad_grid(SYMBOLS, "text", false, &rows(ALPHA, false, false)).len(),
        4
    );
    // the test reads the first key of row 1, case ignored
    let g = pad_grid(ALPHA, "text", false, &rows(ALPHA, true, false));
    assert_eq!(grid_text(&g)[0], "abcdefg123");
}

fn side(
    layout: &str,
    page: &str,
    multiline: bool,
    shift: bool,
    caps: bool,
    done: &str,
) -> Vec<Key> {
    side_keys(layout, page, multiline, shift, caps, done)
}

fn side_text(k: &[Key]) -> Vec<(String, String, bool, bool)> {
    k.iter()
        .map(|k| (k.label.clone(), k.action.clone(), k.enabled, k.active))
        .collect()
}

#[test]
fn the_side_keys_of_the_letters_page() {
    let k = side("text", ALPHA, false, false, false, "");
    let t = |l: &str, a: &str, e: bool| (l.to_string(), a.to_string(), e, false);
    assert_eq!(
        side_text(&k),
        [
            t("Cursor", "left", true),
            t("Symbols", "symbols", true),
            t("Caps", "shift", true),
            t("Cursor", "right", true),
            t("Clear", "clear", true),
            t("Done", "done", true),
        ]
    );
    let kinds: Vec<&str> = k.iter().map(|k| k.kind).collect();
    assert_eq!(kinds, ["move", "symbols", "shift", "move", "clear", "done"]);
    assert!(k.iter().all(|k| k.wide == 1));
}

#[test]
fn the_symbols_page_offers_letters_and_no_capitals() {
    let k = side("text", SYMBOLS, false, false, false, "");
    assert_eq!(
        (k[1].label.as_str(), k[1].action.as_str(), k[1].enabled),
        ("Letters", "alpha", true)
    );
    assert!(!k[2].enabled);
    let k = side("text", "numeric", false, false, false, "");
    assert_eq!(
        (k[1].label.as_str(), k[1].action.as_str()),
        ("Letters", "alpha")
    );
    assert!(!k[2].enabled);
}

#[test]
fn number_hex_and_date_cannot_switch_pages() {
    for layout in ["number", "hex", "date"] {
        assert!(
            !side(layout, ALPHA, false, false, false, "")[1].enabled,
            "{layout}"
        );
    }
    for layout in ["text", "email", "url", "path", "password"] {
        assert!(
            side(layout, ALPHA, false, false, false, "")[1].enabled,
            "{layout}"
        );
    }
}

#[test]
fn multiline_has_a_new_line_key_and_a_done_label_is_used() {
    let k = side("text", ALPHA, true, false, false, "Enter");
    assert_eq!(
        (k[4].label.as_str(), k[4].action.as_str(), k[4].kind),
        ("New line", "enter", "other")
    );
    assert_eq!(
        (k[5].label.as_str(), k[5].action.as_str()),
        ("Enter", "done")
    );
}

#[test]
fn shift_or_caps_light_the_capitals_key() {
    assert!(!side("text", ALPHA, false, false, false, "")[2].active);
    assert!(side("text", ALPHA, false, true, false, "")[2].active);
    assert!(side("text", ALPHA, false, false, true, "")[2].active);
    for (i, k) in side("text", ALPHA, false, true, true, "")
        .iter()
        .enumerate()
    {
        assert_eq!(k.active, i == 2);
    }
}
