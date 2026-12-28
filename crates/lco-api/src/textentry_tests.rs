use super::*;

fn open(layout: Layout, value: &str) -> TextEntry {
    let mut t = TextEntry::new();
    t.open(OpenSpec {
        owner: "form:opts".into(),
        title: "Launch options".into(),
        value: value.into(),
        layout,
        ..Default::default()
    });
    t
}

/// 6.0, 6.12: in a multiline entry Return ("enter", a keyboard's Return) is a newline and
/// only Done (the Menu key) commits; the lines it opened with are kept; the hint is pushed.
#[test]
fn ui_text_entry_multiline_commit() {
    let mut t = TextEntry::new();
    t.open(OpenSpec {
        owner: "field-options".into(),
        value: "Calm\nTense".into(),
        multiline: true,
        hint: "One option per line".into(),
        ..Default::default()
    });
    assert_eq!(t.value(), "Calm\nTense");
    assert_eq!(t.hint(), "One option per line");
    assert_eq!(t.press("enter"), Outcome::Edited);
    t.type_text("Odd");
    assert!(t.active(), "Return did not commit");
    assert_eq!(
        t.press("done"),
        Outcome::Committed {
            owner: "field-options".into(),
            value: "Calm\nTense\nOdd".into()
        }
    );
    // a one-line entry still commits on Return
    let mut t = open(Layout::Text, "x");
    assert!(matches!(t.press("enter"), Outcome::Committed { .. }));
}

/// 6.10: the date layout takes digits and `-` only, on the digit page.
#[test]
fn date_layout_takes_digits_and_dashes() {
    let mut t = open(Layout::Date, "");
    assert_eq!(t.page(), Page::Numeric);
    t.type_text("2024-05x");
    assert_eq!(t.value(), "2024-05");
    assert_eq!(Layout::parse("date"), Layout::Date);
    assert_eq!(Layout::Date.as_str(), "date");
}

/// 6.0 Text entry: the date layout has 0 to 9, `-`, backspace and Today; Today puts in the
/// local date; the text is checked live (`YYYY`, `YYYY-MM`, `YYYY-MM-DD`, a real day) and a
/// bad date does not commit.
#[test]
fn ui_text_entry_date_keys() {
    let mut t = open(Layout::Date, "");
    let acts = all_actions(&t);
    for d in "0123456789".chars() {
        assert!(acts.contains(&format!("char:{d}")), "{d}: {acts:?}");
    }
    for a in ["char:-", "backspace", "today", "done"] {
        assert!(acts.contains(&a.to_string()), "{a}: {acts:?}");
    }
    assert!(
        !acts.iter().any(|a| a == "char:." || a == "alpha"),
        "{acts:?}"
    );
    // live check while typing
    t.type_text("2024-1");
    assert_eq!(t.error(), DATE_ERROR, "a half month is not a date yet");
    t.type_text("3");
    assert_eq!(t.error(), DATE_ERROR, "month 13");
    t.press("backspace");
    t.press("backspace");
    t.type_text("02-30");
    assert_eq!(t.value(), "2024-02-30");
    assert_eq!(t.error(), DATE_ERROR, "no 30 February");
    assert_eq!(t.commit(), Outcome::None, "a bad date does not commit");
    t.press("backspace");
    t.press("backspace");
    t.type_text("29");
    assert_eq!((t.value().as_str(), t.error()), ("2024-02-29", ""));
    for ok in ["2024", "2024-02"] {
        let mut u = open(Layout::Date, "");
        u.type_text(ok);
        assert_eq!(u.error(), "", "{ok}");
    }
    // Today: the local date, whatever was typed
    t.set_today("2026-11-25");
    assert_eq!(t.press("today"), Outcome::Edited);
    assert_eq!((t.value().as_str(), t.error()), ("2026-11-25", ""));
    assert!(matches!(
        t.commit(),
        Outcome::Committed { value, .. } if value == "2026-11-25"
    ));
    // the real clock gives a date the check accepts
    let now = local_today();
    assert!(lco_state::organize::is_partial_date(&now), "{now}");
    // Today is a date key only
    let mut x = open(Layout::Text, "a");
    assert_eq!(x.press("today"), Outcome::None);
    assert_eq!(x.value(), "a");
}

/// 7.1 `pick-suggestion`: a suggestion's text replaces the typed one.
#[test]
fn set_value_replaces_the_text() {
    let mut t = open(Layout::Text, "co");
    t.set_suggestions(vec![crate::mirror::Choice::new("1", "Co-op")]);
    assert_eq!(t.suggestions().len(), 1);
    assert_eq!(t.set_value("Co-op"), Outcome::Edited);
    assert_eq!((t.value(), t.cursor()), ("Co-op".to_string(), 5));
}

fn all_actions(t: &TextEntry) -> Vec<String> {
    t.keys()
        .into_iter()
        .flat_map(|r| r.keys.into_iter().map(|k| k.action))
        .collect()
}

#[test]
fn a_private_use_glyph_in_the_opening_value_survives_done() {
    let mut t = open(Layout::Text, "a\u{e001}b");
    assert_eq!(t.value(), "a\u{e001}b");
    match t.commit() {
        Outcome::Committed { value, .. } => assert_eq!(value, "a\u{e001}b"),
        o => panic!("{o:?}"),
    }
}

#[test]
fn a_number_takes_a_comma_as_a_point_and_refuses_pasted_junk_whole() {
    let mut t = open(Layout::Number, "");
    assert_eq!(t.type_text("1,5"), Outcome::Edited);
    assert_eq!(t.value(), "1.5");
    // "1e9" used to become 19
    let mut t = open(Layout::Number, "");
    assert_eq!(t.type_text("1e9"), Outcome::None);
    assert_eq!(t.value(), "");
    assert_eq!(t.error(), "Enter a number");
    // a good entry clears the message
    assert_eq!(t.type_text("7"), Outcome::Edited);
    assert_eq!(t.error(), "");
    // the minus sign only at the very start, also when typing in the middle
    let mut t = open(Layout::Number, "5");
    assert_eq!(t.type_text("-"), Outcome::None);
    assert_eq!(t.value(), "5");
    t.move_cursor(-1);
    assert_eq!(t.type_text("-"), Outcome::Edited);
    assert_eq!(t.value(), "-5");
    assert_eq!(t.type_text("-"), Outcome::None, "one minus");
}

#[test]
fn display_before_cursor_is_the_text_up_to_the_cursor() {
    let mut t = open(Layout::Text, "héllo");
    assert_eq!(t.display_before_cursor(), "héllo");
    t.move_cursor(-2);
    assert_eq!(t.display_before_cursor(), "hél");
    t.move_cursor(-10);
    assert_eq!(t.display_before_cursor(), "", "cursor 0");
    // multi-byte: the cursor counts characters, not bytes
    let mut t = open(Layout::Text, "日本語");
    t.move_cursor(-1);
    assert_eq!(t.display_before_cursor(), "日本");
    assert_eq!(t.display_value(), "日本語");
    // a secret shows one bullet per character before the cursor, never the text
    let mut t = TextEntry::new();
    t.open(OpenSpec {
        owner: "form:key".into(),
        secret: true,
        ..Default::default()
    });
    t.type_text("abcd");
    t.move_cursor(-1);
    assert_eq!(t.display_before_cursor(), "\u{2022}\u{2022}\u{2022}");
    assert!(!t.display_value().contains('a'));
}

#[test]
fn the_cursor_snaps_to_the_end_of_a_cluster_after_an_insert() {
    // x + flag(F D) after the second letter: typing the first half of a new flag before an
    // existing one would leave the cursor inside the pair
    let mut t = open(Layout::Text, "x\u{1f1e9}\u{1f1ea}");
    t.move_cursor(-1); // before the flag
    assert_eq!(t.cursor(), 1);
    t.type_text("\u{1f1eb}");
    // [x][F D][E] : the cursor was 2, inside the new pair; it moves to the pair's end
    assert_eq!(t.cursor(), 3);
    let b = cluster_bounds(&t.chars);
    assert!(b.contains(&t.cursor()));
    // a combining accent joins the letter before it
    let mut t = open(Layout::Text, "e");
    t.type_text("\u{301}");
    assert_eq!(t.cursor(), 2);
    t.move_cursor(-1);
    assert_eq!(t.cursor(), 0, "one step crosses letter and accent");
}

#[test]
fn private_use_characters_from_special_keys_are_never_typed() {
    let mut t = open(Layout::Text, "ab");
    // F9 and Insert as Slint sends them
    assert_eq!(t.type_text("\u{f70c}\u{f727}"), Outcome::None);
    assert_eq!(t.value(), "ab");
    t.type_text("c\u{f700}d");
    assert_eq!(t.value(), "abcd");
}

#[test]
fn delete_removes_the_character_after_the_cursor() {
    let mut t = open(Layout::Text, "abc");
    assert_eq!(t.press("delete"), Outcome::None, "nothing after the cursor");
    t.move_cursor(-2);
    assert_eq!(t.press("delete"), Outcome::Edited);
    assert_eq!(t.value(), "ac");
    assert_eq!(t.cursor(), 1);
}

#[test]
fn typing_and_backspace_edit_at_the_cursor() {
    let mut t = open(Layout::Text, "ab");
    assert_eq!(t.cursor(), 2);
    t.press("left");
    assert_eq!(t.press("char:X"), Outcome::Edited);
    assert_eq!(t.value(), "aXb");
    assert_eq!(t.cursor(), 2);
    assert_eq!(t.press("backspace"), Outcome::Edited);
    assert_eq!(t.value(), "ab");
    t.move_cursor(-9);
    assert_eq!(
        t.press("backspace"),
        Outcome::None,
        "nothing before the cursor"
    );
    t.move_cursor(99);
    assert_eq!(t.cursor(), 2);
}

#[test]
fn move_and_backspace_step_by_grapheme_cluster() {
    // "e" + combining acute, a family emoji (ZWJ sequence), then "x"
    let text = "e\u{301}\u{1F468}\u{200D}\u{1F469}x";
    let mut t = open(Layout::Text, text);
    t.backspace();
    assert_eq!(t.value(), "e\u{301}\u{1F468}\u{200D}\u{1F469}");
    t.backspace();
    assert_eq!(t.value(), "e\u{301}", "the whole emoji goes at once");
    t.move_cursor(-1);
    assert_eq!(t.cursor(), 0, "one step crosses the accent too");
    t.move_cursor(1);
    assert_eq!(t.cursor(), 2);
    t.backspace();
    assert_eq!(t.value(), "");
}

#[test]
fn a_length_limit_never_cuts_a_cluster_in_half() {
    let flag = "\u{1F1E9}\u{1F1EA}"; // two regional indicators: one flag
    let family = "\u{1F468}\u{200D}\u{1F469}"; // ZWJ sequence
    let hangul = "\u{1112}\u{1161}\u{11AB}"; // a syllable of three jamo
    let mk = |unit, max, text: &str| {
        let mut t = TextEntry::new();
        t.open(OpenSpec {
            max_length: max,
            length_unit: unit,
            layout: Layout::Text,
            value: text.into(),
            ..Default::default()
        });
        t
    };
    // opening: 3 chars allowed, "a" + flag is 3 chars, "a" + flag + "b" is 4: cut after the flag
    assert_eq!(
        mk(LengthUnit::Chars, 3, &format!("a{flag}b")).value(),
        format!("a{flag}")
    );
    // 2 chars allowed: the flag would be cut in half, so only "a" stays
    assert_eq!(mk(LengthUnit::Chars, 2, &format!("a{flag}")).value(), "a");
    assert_eq!(
        mk(LengthUnit::Chars, 2, family).value(),
        "",
        "the sequence does not fit"
    );
    assert_eq!(mk(LengthUnit::Chars, 3, hangul).value(), hangul);
    assert_eq!(mk(LengthUnit::Chars, 2, hangul).value(), "");
    // typing: a flag that does not fit is refused whole
    let mut t = mk(LengthUnit::Chars, 2, "a");
    assert!(!t.insert(flag), "one char is left, the flag needs two");
    assert_eq!(t.value(), "a");
    let mut t = mk(LengthUnit::Chars, 4, "a");
    assert!(t.insert(&format!("{flag}{flag}")), "the first flag fits");
    assert_eq!(
        t.value(),
        format!("a{flag}"),
        "the second is refused, not cut"
    );
    // bytes: 'a' + flag is 9 bytes
    assert_eq!(mk(LengthUnit::Bytes, 8, &format!("a{flag}")).value(), "a");
}

#[test]
fn max_length_counts_in_the_owners_unit() {
    let mk = |unit| {
        let mut t = TextEntry::new();
        t.open(OpenSpec {
            max_length: 2,
            length_unit: unit,
            layout: Layout::Text,
            ..Default::default()
        });
        t
    };
    let mut g = mk(LengthUnit::Graphemes);
    g.type_text("e\u{301}e\u{301}e\u{301}");
    assert_eq!(
        g.value(),
        "e\u{301}e\u{301}",
        "two letters, accents included"
    );
    let mut c = mk(LengthUnit::Chars);
    c.type_text("e\u{301}e\u{301}");
    assert_eq!(c.value(), "e\u{301}");
    let mut b = mk(LengthUnit::Bytes);
    b.type_text("\u{e9}\u{e9}");
    assert_eq!(b.value(), "\u{e9}", "two bytes");
}

#[test]
fn cursor_counts_characters_not_bytes() {
    let mut t = open(Layout::Text, "");
    t.type_text("h\u{e9}llo \u{65e5}\u{672c}");
    assert_eq!(t.cursor(), 8);
    t.press("backspace");
    assert_eq!(t.value(), "h\u{e9}llo \u{65e5}");
}

#[test]
fn symbols_page_reaches_every_ascii_punctuation_mark() {
    let mut t = open(Layout::Text, "");
    t.press("symbols");
    assert_eq!(t.page(), Page::Symbols);
    let acts = all_actions(&t);
    for c in "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".chars() {
        assert!(
            acts.contains(&format!("char:{c}")),
            "missing {c:?} on the symbols page"
        );
    }
    assert!(acts.contains(&"alpha".to_string()), "a way back to letters");
    t.press("alpha");
    assert_eq!(t.page(), Page::Alpha);
}

#[test]
fn launch_options_can_be_typed_with_the_keyboard_keys_alone() {
    // the K4 case: an option string with dashes, equals, percent, slashes, quotes, dollar
    let want = "PROTON_LOG=1 %command% --fps=60 \"$HOME/x\"";
    let mut t = open(Layout::Text, "");
    for c in want.chars() {
        let a = format!("char:{c}");
        if c == ' ' {
            t.press("space");
            continue;
        }
        // find the key on any page, switching pages the way a user would
        let mut found = false;
        for page in ["alpha", "symbols", "alpha"] {
            t.press(page);
            if all_actions(&t).contains(&a) {
                t.press(&a);
                found = true;
                break;
            }
            // uppercase letters need shift on the alpha page
            if page == "alpha" && c.is_ascii_uppercase() {
                t.press("shift");
                if all_actions(&t).contains(&a) {
                    t.press(&a);
                    found = true;
                    break;
                }
            }
        }
        assert!(found, "no key for {c:?}");
    }
    assert_eq!(t.value(), want);
}

#[test]
fn shift_is_one_shot_then_caps_then_off() {
    let mut t = open(Layout::Text, "");
    t.press("shift");
    assert!(t.shift() && all_actions(&t).contains(&"char:Q".to_string()));
    t.press("char:Q");
    assert!(!t.shift());
    assert_eq!(t.value(), "Q");
    t.press("shift");
    t.press("shift");
    assert!(t.caps() && !t.shift());
    t.press("char:W");
    t.press("char:E");
    assert_eq!(t.value(), "QWE");
    t.press("shift");
    assert!(!t.caps());
    assert!(all_actions(&t).contains(&"char:q".to_string()));
}

#[test]
fn secrets_are_masked_for_themes_and_never_prefilled() {
    let mut t = TextEntry::new();
    t.open(OpenSpec {
        owner: "form:ext.key".into(),
        value: "old-secret".into(),
        layout: Layout::Password,
        secret: true,
        ..Default::default()
    });
    assert_eq!(t.value(), "", "the stored secret is not loaded back");
    t.type_text("abc");
    assert_eq!(t.display_value(), "\u{2022}\u{2022}\u{2022}");
    assert!(t.secret());
    match t.commit() {
        Outcome::Committed { value, owner } => {
            assert_eq!((value.as_str(), owner.as_str()), ("abc", "form:ext.key"))
        }
        o => panic!("{o:?}"),
    }
    assert!(!t.active());
    assert_eq!(t.value(), "", "no copy of the secret stays in the model");
}

#[test]
fn number_layout_filters_and_validates() {
    let mut t = open(Layout::Number, "");
    assert_eq!(t.page(), Page::Numeric);
    assert_eq!(
        t.type_text("-1a2.5.5x"),
        Outcome::None,
        "junk is refused whole"
    );
    assert_eq!(t.value(), "");
    t.type_text("-12.5");
    assert_eq!(t.value(), "-12.5");
    assert_eq!(t.type_text("."), Outcome::None, "one point");
    t.press("clear");
    t.type_text("-");
    assert_eq!(t.commit(), Outcome::None, "a bare minus is not a number");
    assert_eq!(t.error(), "Enter a number");
    assert!(t.active());
    t.type_text("7");
    assert!(matches!(t.commit(), Outcome::Committed { .. }));
}

#[test]
fn hex_layout_accepts_only_hex_and_checks_length() {
    let mut t = open(Layout::Hex, "#ff79c6");
    assert_eq!(t.value(), "#ff79c6");
    t.press("clear");
    t.type_text("zz#12");
    assert_eq!(t.value(), "#12", "non-hex dropped, # allowed first");
    assert_eq!(t.commit(), Outcome::None);
    assert!(!t.error().is_empty());
    t.type_text("34ab#");
    assert!(matches!(t.commit(), Outcome::Committed { value, .. } if value == "#1234ab"));
}

#[test]
fn max_length_and_control_chars() {
    let mut t = TextEntry::new();
    t.open(OpenSpec {
        owner: "rename:1".into(),
        max_length: 4,
        ..Default::default()
    });
    t.type_text("ab\ncdef\u{7}");
    assert_eq!(t.value(), "abcd");
    assert_eq!(t.type_text("x"), Outcome::None);
}

#[test]
fn cancel_reports_the_owner_and_closes() {
    let mut t = open(Layout::Text, "abc");
    assert_eq!(
        t.cancel(),
        Outcome::Cancelled {
            owner: "form:opts".into()
        }
    );
    assert!(!t.active());
    assert_eq!(t.cancel(), Outcome::None);
    assert!(t.keys().is_empty());
}

#[test]
fn closed_model_ignores_everything() {
    let mut t = TextEntry::new();
    assert_eq!(t.press("char:a"), Outcome::None);
    assert_eq!(t.type_text("a"), Outcome::None);
    assert_eq!(t.commit(), Outcome::None);
    assert_eq!(t.value(), "");
}

#[test]
fn every_key_of_every_page_and_layout_has_a_known_action_and_row_widths_fit() {
    for layout in [
        Layout::Text,
        Layout::Email,
        Layout::Number,
        Layout::Url,
        Layout::Path,
        Layout::Hex,
        Layout::Password,
    ] {
        for page in ["alpha", "symbols", "numeric"] {
            let mut t = open(layout, "");
            t.press(page);
            for r in t.keys() {
                let width: i32 = r.keys.iter().map(|k| k.wide.max(1)).sum();
                assert!(width <= 16, "{layout:?}/{page}: row of width {width}");
                for k in r.keys {
                    let known = k.action.starts_with("char:")
                        || [
                            "shift",
                            "backspace",
                            "space",
                            "clear",
                            "done",
                            "symbols",
                            "alpha",
                            "numeric",
                            "left",
                            "right",
                            "enter",
                            "lang",
                        ]
                        .contains(&k.action.as_str());
                    assert!(known, "{layout:?}/{page}: {}", k.action);
                }
            }
        }
    }
}

#[test]
fn unknown_actions_are_ignored_not_fatal() {
    let mut t = open(Layout::Text, "a");
    assert_eq!(t.press("lang"), Outcome::None);
    assert_eq!(t.press("from-the-future"), Outcome::None);
    assert_eq!(t.value(), "a");
}

#[test]
fn email_and_path_layouts_surface_their_characters_on_the_first_page() {
    let acts = |l| all_actions(&open(l, ""));
    assert!(acts(Layout::Email).contains(&"char:@".to_string()));
    assert!(acts(Layout::Path).contains(&"char:/".to_string()));
    assert!(acts(Layout::Url).contains(&"char:/".to_string()));
}

#[test]
fn before_cursor_is_the_text_up_to_the_cursor_in_characters_and_bullets_for_a_secret() {
    let mut t = open(Layout::Text, "h\u{e9}llo \u{65e5}\u{672c}");
    assert_eq!(
        t.display_before_cursor(),
        "h\u{e9}llo \u{65e5}\u{672c}",
        "cursor at the end"
    );
    for _ in 0..2 {
        t.press("left");
    }
    assert_eq!(
        t.display_before_cursor(),
        "h\u{e9}llo ",
        "multi-byte characters count once"
    );
    for _ in 0..20 {
        t.press("left");
    }
    assert_eq!(t.cursor(), 0);
    assert_eq!(t.display_before_cursor(), "", "cursor 0");
    t.type_text("x");
    assert_eq!(t.display_before_cursor(), "x", "typing moves it");
    let mut s = TextEntry::new();
    s.open(OpenSpec {
        owner: "form:key".into(),
        secret: true,
        ..Default::default()
    });
    s.type_text("s3cret");
    s.press("left");
    assert_eq!(s.display_before_cursor(), "\u{2022}".repeat(5));
    assert!(
        !s.display_before_cursor().contains('s'),
        "the real text never leaves"
    );
}

fn grid_labels(t: &TextEntry) -> Vec<String> {
    t.pad_grid()
        .iter()
        .map(|r| {
            r.keys
                .iter()
                .map(|k| k.label.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn the_pad_grid_of_the_alpha_page_is_the_letter_grid() {
    let mut t = open(Layout::Text, "");
    assert_eq!(
        grid_labels(&t),
        [
            "a b c d e f g 1 2 3",
            "h i j k l m n 4 5 6",
            "o p q r s t u 7 8 9",
            "v w x y z - @ _ 0 ."
        ]
    );
    t.press("shift");
    assert_eq!(grid_labels(&t)[0], "A B C D E F G 1 2 3");
    let p = open(Layout::Path, "");
    assert_eq!(grid_labels(&p)[3], "v w x y z - / _ 0 .");
    assert!(
        t.pad_grid()
            .iter()
            .flat_map(|r| &r.keys)
            .all(|k| k.enabled && k.wide == 1)
    );
}

#[test]
fn the_type_grid_is_a_typewriter_and_the_pad_grid_on_other_pages() {
    let labels = |t: &TextEntry| -> Vec<String> {
        t.type_grid()
            .iter()
            .map(|r| r.keys.iter().map(|k| k.label.as_str()).collect())
            .collect()
    };
    let mut t = open(Layout::Text, "");
    assert_eq!(
        labels(&t),
        ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.-"]
    );
    t.press("shift");
    assert_eq!(labels(&t)[1], "QWERTYUIOP");
    assert_eq!(labels(&open(Layout::Path, ""))[2], "asdfghjkl/");
    let number = open(Layout::Number, "");
    assert!(number.type_grid() == number.pad_grid());
}

#[test]
fn the_pad_grid_of_the_numeric_page_keeps_the_digits_and_today() {
    let t = open(Layout::Number, "");
    assert_eq!(grid_labels(&t), ["1 2 3", "4 5 6", "7 8 9", ". 0", "-"]);
    let d = open(Layout::Date, "");
    // "Today" is a key of kind other: it types
    assert_eq!(grid_labels(&d), ["1 2 3", "4 5 6", "7 8 9", "- 0", "Today"]);
    let h = open(Layout::Hex, "");
    assert_eq!(grid_labels(&h)[3], "# 0");
    assert_eq!(grid_labels(&h)[4], "a b c d e f");
    // the last row (Clear and Done) is gone: a Clear key is not a typing key
    assert!(grid_labels(&h).iter().all(|l| !l.contains("Done")));
}

#[test]
fn the_side_keys_follow_the_layout_and_the_page() {
    let t = open(Layout::Text, "");
    let k = t.side_keys();
    assert_eq!(k.len(), 6);
    assert_eq!(
        k.iter().map(|k| k.label.as_str()).collect::<Vec<_>>(),
        ["Cursor", "Symbols", "Caps", "Cursor", "Clear", "Done"]
    );
    assert!(k.iter().all(|k| k.enabled));
    for layout in [Layout::Number, Layout::Hex, Layout::Date] {
        let k = open(layout, "").side_keys();
        assert!(!k[1].enabled, "{layout:?}");
        assert!(
            !k[2].enabled,
            "{layout:?}: the numeric page has no capitals"
        );
    }
    let mut t = open(Layout::Text, "");
    t.press("symbols");
    let k = t.side_keys();
    assert_eq!(
        (k[1].label.as_str(), k[1].action.as_str()),
        ("Letters", "alpha")
    );
    assert!(!k[2].enabled);
}
