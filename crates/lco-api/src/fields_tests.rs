use super::*;

#[test]
fn a_date_field_is_the_utc_day_of_its_seconds() {
    let f = Field::date("released", "Released", "details", Some(4_107_542_400));
    assert_eq!(f.text, "2100-03-01");
    let f = Field::date("released", "Released", "details", Some(-86_400));
    assert_eq!(f.text, "1969-12-31");
}

#[test]
fn empty_text_is_unknown_never_blank_value() {
    let f = Field::text("genre", "Genre", "text", "about", "  ");
    assert_eq!(f.state, STATE_UNKNOWN);
    assert!(!f.has_value());
    let f = Field::text("genre", "Genre", "text", "about", "RPG");
    assert!(f.has_value());
}

#[test]
fn numbers_are_never_defaulted() {
    assert_eq!(
        Field::number("hltb_main", "Main", "duration", "stats", f32::NAN, "").state,
        STATE_UNKNOWN
    );
    assert_eq!(
        Field::number("hltb_main", "Main", "duration", "stats", 0.0, "").state,
        STATE_UNKNOWN
    );
    let f = Field::number("playtime", "Played", "duration", "stats", 0.0, "0 h");
    assert!(f.has_value(), "a real zero with its text is a value");
    assert_eq!(f.num, 0.0);
}

#[test]
fn progress_clamps_and_nan_is_unknown() {
    assert_eq!(
        Field::progress_bar("a", "A", "stats", 1.7, "").progress,
        1.0
    );
    assert_eq!(
        Field::progress_bar("a", "A", "stats", f32::NAN, "").state,
        STATE_UNKNOWN
    );
    assert_eq!(Field::text("a", "A", "text", "stats", "x").progress, -1.0);
}

#[test]
fn good_data_is_not_replaced_by_unknown_or_loading() {
    let mut s = FieldSet::new();
    s.put(Field::text("genre", "Genre", "text", "about", "RPG").with_source("steam", "Steam"));
    s.put(Field::unknown("genre", "Genre", "text", "about"));
    s.put(Field::loading("genre", "Genre", "text", "about"));
    let v = s.into_vec();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].text, "RPG");
}

fn t(v: &str, source: &str) -> Field {
    Field::text("genre", "Genre", "text", "about", v).with_source(source, source)
}

#[test]
fn a_higher_ranked_source_wins_in_either_order() {
    let mut a = FieldSet::new();
    a.put(t("steam value", "steam"));
    a.put(t("lutris value", "lutris"));
    assert_eq!(a.into_vec()[0].text, "steam value");
    let mut b = FieldSet::new();
    b.put(t("lutris value", "lutris"));
    b.put(t("steam value", "steam"));
    assert_eq!(b.into_vec()[0].text, "steam value");
}

#[test]
fn an_older_value_does_not_replace_a_newer_one_of_the_same_rank() {
    let mut s = FieldSet::new();
    s.put_from(t("fresh", "steam"), 20, 2000);
    s.put_from(t("old", "steam"), 20, 1000);
    assert_eq!(s.clone().into_vec()[0].text, "fresh");
    s.put_from(t("newer", "steam"), 20, 3000);
    assert_eq!(s.into_vec()[0].text, "newer");
}

#[test]
fn a_stale_value_does_not_replace_a_fresh_one() {
    let mut s = FieldSet::new();
    s.put(t("fresh", "steam"));
    s.put(t("cached", "steam").stale());
    assert_eq!(s.into_vec()[0].text, "fresh");
}

#[test]
fn override_wins_and_survives_later_values() {
    let mut s = FieldSet::new();
    s.put(Field::text("genre", "Genre", "text", "about", "Mine").overridden());
    s.put(Field::text("genre", "Genre", "text", "about", "RPG"));
    assert_eq!(s.clone().into_vec()[0].text, "Mine");
    s.put(Field::text("genre", "Genre", "text", "about", "Mine 2").overridden());
    assert_eq!(s.into_vec()[0].text, "Mine 2");
}

#[test]
fn order_groups_known_first_then_extension_groups() {
    let mut s = FieldSet::new();
    s.put(Field::text("x.a.b", "B", "text", "zeta", "1"));
    s.put(Field::text("playtime", "Played", "text", "stats", "1 h").ordered(2));
    s.put(Field::text("genre", "Genre", "text", "about", "RPG"));
    s.put(Field::text("disk_size", "Disk", "text", "stats", "3 GB").ordered(1));
    s.put(Field::text("x.a.c", "C", "text", "alpha", "1"));
    let keys: Vec<_> = s.into_vec().into_iter().map(|f| f.key).collect();
    assert_eq!(keys, ["disk_size", "playtime", "genre", "x.a.c", "x.a.b"]);
}

#[test]
fn ensure_adds_unknown_placeholders_only_when_missing() {
    let mut s = FieldSet::new();
    s.put(Field::text("genre", "Genre", "text", "about", "RPG"));
    s.ensure(&[
        ("genre", "Genre", "text", "about"),
        ("developer", "Developer", "text", "about"),
    ]);
    let v = s.into_vec();
    assert_eq!(v.len(), 2);
    assert_eq!(
        v.iter().find(|f| f.key == "developer").unwrap().state,
        STATE_UNKNOWN
    );
    assert_eq!(v.iter().find(|f| f.key == "genre").unwrap().text, "RPG");
}

#[test]
fn unknown_groups_are_found_for_the_generic_list() {
    let v = vec![
        Field::text("a", "A", "text", "about", "1"),
        Field::text("b", "B", "text", "mystuff", "1"),
    ];
    assert_eq!(unknown_group(&v).len(), 1);
    assert_eq!(in_group(&v, "about").len(), 1);
}

#[test]
fn a_number_keeps_its_kind_and_unknown_rules() {
    let f = Field::number(
        "hltb_main",
        "Main story",
        "duration",
        "stats",
        38.5,
        "38.5 h",
    );
    assert_eq!(
        (f.kind.as_str(), f.num, f.state.as_str()),
        ("duration", 38.5, "value")
    );
    let f = Field::number("hltb_main", "Main story", "duration", "stats", f32::NAN, "");
    assert_eq!((f.kind.as_str(), f.state.as_str()), ("duration", "unknown"));
}

#[test]
fn ages_are_formatted_at_push_time_from_the_clock_and_as_of() {
    assert_eq!(format_age(1000, 1000), "just now");
    assert_eq!(
        format_age(1000, 2000),
        "just now",
        "a future time is not negative"
    );
    assert_eq!(format_age(10_000, 10_000 - 300), "5 min ago");
    assert_eq!(format_age(100_000, 100_000 - 3600), "1 hour ago");
    assert_eq!(format_age(100_000, 100_000 - 7200), "2 hours ago");
    assert_eq!(format_age(1_000_000, 1_000_000 - 2 * 86_400), "2 days ago");
    assert_eq!(
        format_age(40_000_000, 40_000_000 - 4 * 2_592_000),
        "4 months ago"
    );
    assert_eq!(
        format_age(100_000_000, 100_000_000 - 2 * 31_536_000),
        "2 years ago"
    );
    let make = || {
        vec![
            Field::text("genre", "Genre", "text", "about", "RPG")
                .with_source("steam", "Steam")
                .with_as_of(1_000_000 - 2 * 86_400),
            // no as_of: the label stays as it is, no age is invented
            Field::text("dev", "Developer", "text", "about", "X").with_source("steam", "Steam"),
        ]
    };
    let mut a = make();
    stamp_ages(&mut a, 1_000_000);
    assert_eq!(a[0].provenance, "Steam, 2 days ago");
    assert_eq!(a[1].provenance, "Steam");
    // the same field pushed a day later says 3 days: the text follows the clock
    let mut b = make();
    stamp_ages(&mut b, 1_000_000 + 86_400);
    assert_eq!(b[0].provenance, "Steam, 3 days ago");
    assert_eq!(Field::unknown("k", "K", "text", "about").as_of_s, -1);
}

#[test]
fn typed_constructors_never_make_up_a_value() {
    // duration: a missing or zero source value is unknown, not "0 h"
    for f in [
        Field::duration("hltb_main", "Main", "stats", None, true),
        Field::duration("hltb_main", "Main", "stats", Some(0), true),
        Field::duration("hltb_main", "Main", "stats", Some(-5), false),
    ] {
        assert_eq!((f.state.as_str(), f.text.as_str()), ("unknown", ""));
    }
    let f = Field::duration("playtime", "Played", "stats", Some(0), false);
    assert_eq!((f.state.as_str(), f.text.as_str()), ("value", "0 min"));
    assert_eq!(
        Field::duration("k", "K", "stats", Some(2700), true).text,
        "45 min"
    );
    assert_eq!(
        Field::duration("k", "K", "stats", Some(36_000), true).text,
        "10 h"
    );
    assert_eq!(
        Field::duration("k", "K", "stats", Some(138_600), true).text,
        "38.5 h"
    );
    assert_eq!(
        Field::duration("k", "K", "stats", Some(7200), true).kind,
        "duration"
    );
    // size
    assert_eq!(Field::size("s", "Disk", "system", None).state, "unknown");
    assert_eq!(Field::size("s", "Disk", "system", Some(0)).state, "unknown");
    assert_eq!(
        Field::size("s", "Disk", "system", Some(13_314_398_618)).text,
        "12.4 GB"
    );
    assert_eq!(Field::size("s", "Disk", "system", Some(900)).text, "900 B");
    // date: UTC, the Tekken 7 case (2017-03-20 23:00 UTC is already the 21st further east)
    let t = 1_490_050_800; // 2017-03-20T23:00:00Z
    assert_eq!(
        Field::date("d", "Released", "about", Some(t)).text,
        "2017-03-20"
    );
    assert_eq!(
        Field::date("d", "Released", "about", Some(0)).text,
        "1970-01-01"
    );
    assert_eq!(
        Field::date("d", "Released", "about", Some(-86_400)).text,
        "1969-12-31"
    );
    assert_eq!(
        Field::date("d", "Released", "about", Some(951_782_400)).text,
        "2000-02-29"
    );
    assert_eq!(Field::date("d", "Released", "about", None).state, "unknown");
    // tier: only the known ones, raw for colours
    let f = Field::tier("p", "ProtonDB", "badges", " Gold ");
    assert_eq!((f.text.as_str(), f.raw.as_str()), ("Gold", "gold"));
    for bad in ["", "pending", "great"] {
        assert_eq!(
            Field::tier("p", "ProtonDB", "badges", bad).state,
            "unknown",
            "{bad}"
        );
    }
    // controller
    assert_eq!(
        Field::controller("c", "Controller", "badges", "FULL").raw,
        "full"
    );
    assert_eq!(
        Field::controller("c", "Controller", "badges", "maybe").state,
        "unknown"
    );
    // edition: the marker only, standard is nothing
    assert_eq!(
        Field::edition("e", "Edition", "badges", "Deluxe Edition").text,
        "Deluxe Edition"
    );
    for none in ["", "  ", "Standard", "standard edition"] {
        assert_eq!(
            Field::edition("e", "Edition", "badges", none).state,
            "unknown",
            "{none:?}"
        );
    }
    // modes
    let f = Field::modes("m", "Modes", "about", &["Single-player", " ", "Co-op"]);
    assert_eq!(
        (f.text.as_str(), f.items.len()),
        ("Single-player, Co-op", 2)
    );
    assert_eq!(
        Field::modes("m", "Modes", "about", &["", " "]).state,
        "unknown"
    );
}
