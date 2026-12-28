use super::*;

pub(crate) fn row(id: i64, name: &str) -> Row {
    Row::new(id, &format!("k{id}"), name)
}

fn list(rows: &[(i64, &str)], prev: Option<&ViewList>) -> ViewList {
    ViewList::build(rows.iter().map(|(i, n)| row(*i, n)).collect(), prev)
}

fn shown(m: &LazyRows) -> Vec<(i64, String)> {
    (0..m.row_count())
        .map(|i| {
            let Some(Value::Struct(s)) = m.row_data(i) else {
                panic!()
            };
            let name = match s.get_field("name") {
                Some(Value::String(n)) => n.to_string(),
                _ => panic!(),
            };
            (m.id_at(i).unwrap(), name)
        })
        .collect()
}

fn want(rows: &[(i64, &str)]) -> Vec<(i64, String)> {
    rows.iter().map(|(i, n)| (*i, n.to_string())).collect()
}

#[test]
fn a_row_is_the_game_the_old_row_builder_made() {
    let r0 = row(7, "Alpha");
    let g = r0.game(None);
    assert_eq!(g.key, "k7");
    assert_eq!(g.sort_name, "alpha");
    assert!(g.tile_generated && !g.has_cover);
    assert_eq!((g.playtime_s, g.last_played_s, g.progress), (-1, -1, -1.0));
    // every field of the row reaches its own field of the game
    let mut r = r0.clone();
    r.sort_name = "sort".into();
    r.slug = "slug".into();
    r.runner = "wine".into();
    r.runner_label = "Wine".into();
    r.platform = "Windows".into();
    r.store = "gog".into();
    r.state = "installed".into();
    r.installed = true;
    r.running = true;
    r.favourite = true;
    r.hidden = true;
    r.is_new = true;
    r.playtime_s = 3600;
    r.last_played_s = 99;
    r.playtime_text = "1 h".into();
    r.last_played_text = "yesterday".into();
    r.badges = vec![Badge::new("b", "B", "status", "good")];
    r.progress = 0.5;
    r.subtitle = "sub".into();
    let g = r.game(None);
    assert_eq!(
        (
            g.name.as_str(),
            g.sort_name.as_str(),
            g.slug.as_str(),
            g.runner.as_str(),
            g.runner_label.as_str(),
            g.platform.as_str(),
            g.store.as_str(),
            g.state.as_str()
        ),
        (
            "Alpha",
            "sort",
            "slug",
            "wine",
            "Wine",
            "Windows",
            "gog",
            "installed"
        )
    );
    assert_eq!(
        (g.installed, g.running, g.favourite, g.hidden, g.is_new),
        (true, true, true, true, true)
    );
    assert_eq!(
        (
            g.playtime_s,
            g.last_played_s,
            g.playtime_text.as_str(),
            g.last_played_text.as_str()
        ),
        (3600, 99, "1 h", "yesterday")
    );
    assert_eq!((g.badges.len(), g.progress), (1, 0.5));
    assert_eq!(g.subtitle, "sub");
    let mut r = r0.clone();
    r.runner = "wine".into();
    r.favourite = true;
    let mut px = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(60, 90);
    px.make_mut_slice().fill(slint::Rgba8Pixel {
        r: 1,
        g: 2,
        b: 3,
        a: 255,
    });
    let g = r.game(Some(Image::from_rgba8(px)));
    assert!(g.has_cover && !g.tile_generated);
}

#[test]
fn revisions_follow_every_field_and_versions_follow_ids_and_revisions() {
    let a = row(1, "A");
    let mut b = a.clone();
    assert_eq!(a.rev(), b.rev());
    b.badges.push(Badge::new("x", "X", "status", "good"));
    assert_ne!(a.rev(), b.rev(), "a badge");
    // each field alone changes the revision
    type Edit = fn(&mut Row);
    let edits: [(&str, Edit); 21] = [
        ("id", |r| r.id = 2),
        ("key", |r| r.key = "k".into()),
        ("name", |r| r.name = "B".into()),
        ("sort_name", |r| r.sort_name = "b".into()),
        ("slug", |r| r.slug = "s".into()),
        ("runner", |r| r.runner = "wine".into()),
        ("runner_label", |r| r.runner_label = "Wine".into()),
        ("platform", |r| r.platform = "Linux".into()),
        ("store", |r| r.store = "gog".into()),
        ("state", |r| r.state = "running".into()),
        ("playtime_text", |r| r.playtime_text = "1 h".into()),
        ("last_played_text", |r| r.last_played_text = "today".into()),
        ("subtitle", |r| r.subtitle = "s".into()),
        ("installed", |r| r.installed = !r.installed),
        ("running", |r| r.running = !r.running),
        ("favourite", |r| r.favourite = !r.favourite),
        ("hidden", |r| r.hidden = !r.hidden),
        ("is_new", |r| r.is_new = !r.is_new),
        ("playtime_s", |r| r.playtime_s = 60),
        ("last_played_s", |r| r.last_played_s = 60),
        ("progress", |r| r.progress = 0.25),
    ];
    for (what, edit) in edits {
        let mut c = a.clone();
        edit(&mut c);
        assert_ne!(a.rev(), c.rev(), "{what}");
    }
    let l1 = list(&[(1, "A"), (2, "B")], None);
    let l2 = list(&[(1, "A"), (2, "B")], None);
    assert_eq!(l1.version, l2.version);
    let l3 = list(&[(2, "B"), (1, "A")], None);
    assert_ne!(l1.version, l3.version);
    assert_ne!(l1.order, l3.order);
    let l4 = list(&[(1, "A"), (2, "b")], None);
    assert_ne!(l1.version, l4.version);
    assert_eq!(l1.order, l4.order, "a rename keeps the order");
}

/// Apply `to` over a model showing `from` and check the model ends on `to` (and that the
/// shown rows after every splice are a valid list).
fn run(from: &[(i64, &str)], to: &[(i64, &str)]) -> (Begin, usize, ViewList) {
    let a = Arc::new(list(from, None));
    let b = list(to, Some(&a));
    let m = LazyRows::new(a.clone(), RowSource::new());
    let begin = m.begin(Arc::new(b.clone()));
    let splices = match &b.diff {
        Diff::Splices { splices, .. } => splices.clone(),
        Diff::Reset => Vec::new(),
    };
    // the shown ids after each splice, by the splices' own meaning
    let mut expect = a.ids.clone();
    let mut steps = 0;
    while m.step() {
        let new = |from: u32, n: u32| b.ids[from as usize..(from + n) as usize].to_vec();
        match splices[steps] {
            Splice::Remove { at, n } => drop(expect.drain(at as usize..(at + n) as usize)),
            Splice::Insert { at, from, n } => {
                expect.splice(at as usize..at as usize, new(from, n));
            }
            Splice::Change { at, from, n } => {
                expect.splice(at as usize..(at + n) as usize, new(from, n));
            }
        }
        steps += 1;
        let ids: Vec<i64> = (0..m.row_count()).filter_map(|i| m.id_at(i)).collect();
        let uniq: HashSet<i64> = ids.iter().copied().collect();
        assert_eq!(uniq.len(), ids.len(), "a game shown twice after a splice");
        assert_eq!(ids, expect, "after splice {steps} of {splices:?}");
    }
    assert_eq!(shown(&m), want(to), "from {from:?}");
    assert_eq!(m.version(), Some(b.version));
    (begin, steps, b)
}

#[test]
fn splices_turn_the_shown_list_into_the_new_one() {
    let base = [(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")];
    // one insert at the front
    let (b, n, _) = run(
        &base,
        &[(9, "z"), (1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")],
    );
    assert_eq!((b, n), (Begin::Steps, 1));
    // one removal in the middle, one renamed row
    let (_, n, l) = run(&base, &[(1, "a"), (2, "B"), (4, "d"), (5, "e")]);
    assert_eq!(n, 2);
    assert_eq!(l.compared, 4, "one revision per kept row: {l:?}");
    // three rows inserted at one place and one at the end: two splices, the rows in order
    // (the model shows the splices one by one, so the first one is seen alone)
    let (b, n, _) = run(
        &base,
        &[
            (1, "a"),
            (2, "b"),
            (7, "x"),
            (8, "y"),
            (9, "z"),
            (3, "c"),
            (4, "d"),
            (5, "e"),
            (6, "f"),
        ],
    );
    assert_eq!((b, n), (Begin::Steps, 2));
    // a move down and one up
    run(&base, &[(1, "a"), (3, "c"), (4, "d"), (2, "b"), (5, "e")]);
    run(&base, &[(1, "a"), (5, "e"), (2, "b"), (3, "c"), (4, "d")]);
    // a sort: a reset
    let (b, n, _) = run(&base, &[(5, "e"), (4, "d"), (3, "c"), (2, "b"), (1, "a")]);
    assert_eq!((b, n), (Begin::Reset, 0));
    // the same list: nothing
    let (b, n, _) = run(&base, &base);
    assert_eq!((b, n), (Begin::Same, 0));
    // from and to empty
    run(&[], &base);
    run(&base, &[]);
}

#[test]
fn more_than_64_splices_are_one_reset() {
    let from: Vec<(i64, String)> = (0..400).map(|i| (i, format!("g{i}"))).collect();
    // every other row renamed: 200 runs of one
    let to: Vec<(i64, String)> = from
        .iter()
        .map(|(i, n)| {
            (
                *i,
                if i % 2 == 0 {
                    format!("{n}!")
                } else {
                    n.clone()
                },
            )
        })
        .collect();
    let f: Vec<(i64, &str)> = from.iter().map(|(i, n)| (*i, n.as_str())).collect();
    let t: Vec<(i64, &str)> = to.iter().map(|(i, n)| (*i, n.as_str())).collect();
    let (b, n, l) = run(&f, &t);
    assert_eq!((b, n, l.diff), (Begin::Reset, 0, Diff::Reset));
    // 65 runs: one past the limit, a reset too
    let to: Vec<(i64, String)> = from
        .iter()
        .map(|(i, n)| {
            (
                *i,
                if i % 2 == 0 && *i < 130 {
                    format!("{n}!")
                } else {
                    n.clone()
                },
            )
        })
        .collect();
    let t: Vec<(i64, &str)> = to.iter().map(|(i, n)| (*i, n.as_str())).collect();
    let (b, n, l) = run(&f, &t);
    assert_eq!((b, n, l.diff), (Begin::Reset, 0, Diff::Reset), "65 splices");
    // 64 runs still go as rows
    let to: Vec<(i64, String)> = from
        .iter()
        .map(|(i, n)| {
            (
                *i,
                if i % 2 == 0 && *i < 128 {
                    format!("{n}!")
                } else {
                    n.clone()
                },
            )
        })
        .collect();
    let t: Vec<(i64, &str)> = to.iter().map(|(i, n)| (*i, n.as_str())).collect();
    let (b, n, _) = run(&f, &t);
    assert_eq!((b, n), (Begin::Steps, 64));
}

#[test]
fn random_edits_always_end_with_the_new_rows() {
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    for _ in 0..3000 {
        let mut pick = || {
            let mut v: Vec<(i64, String)> = Vec::new();
            for id in 0..14i64 {
                if next(3) > 0 {
                    v.push((id, format!("n{}", next(2))));
                }
            }
            for i in (1..v.len()).rev() {
                if next(5) == 0 {
                    let j = next(i as u64 + 1) as usize;
                    v.swap(i, j);
                }
            }
            v
        };
        let a = pick();
        let b = pick();
        let fa: Vec<(i64, &str)> = a.iter().map(|(i, n)| (*i, n.as_str())).collect();
        let fb: Vec<(i64, &str)> = b.iter().map(|(i, n)| (*i, n.as_str())).collect();
        run(&fa, &fb);
    }
}

#[test]
fn a_diff_from_another_version_is_a_reset() {
    let a = Arc::new(list(&[(1, "a"), (2, "b")], None));
    let b = list(&[(1, "a"), (2, "b"), (3, "c")], Some(&a));
    let m = LazyRows::new(Arc::new(list(&[(5, "x")], None)), RowSource::new());
    assert_eq!(m.begin(Arc::new(b)), Begin::Reset);
    assert_eq!(m.row_count(), 3);
}

/// E3-2a: a row says the words of a game's tile and page with the helpers the live host uses, and the bars of its playtime
/// out of the measures the row carries.
#[test]
fn a_row_says_its_hours_and_its_share_of_the_playtime() {
    let mut r = row(1, "Alpha");
    r.playtime_s = 7200;
    r.runner_label = "Wine".into();
    r.subtitle = "Wine 9".into();
    r.playtime_text = "2 h".into();
    r.last_played_text = "Yesterday".into();
    r.totals = lco_core::profile_page::Totals {
        longest: 7200.0,
        all: 28800.0,
    };
    let g = r.game(None);
    assert_eq!(g.hours_text.as_str(), "2 h");
    assert_eq!(g.second_line.as_str(), "Wine");
    assert!(!g.last_text.is_empty());
    assert!(!g.played_line.is_empty());
    assert!(
        g.playtime_part > 0.99 && g.playtime_part <= 1.0,
        "{}",
        g.playtime_part
    );
    assert!(
        (g.playtime_share - 0.25).abs() < 0.01,
        "{}",
        g.playtime_share
    );
    assert!(!g.playtime_share_text.is_empty());
    // a row that carries no measures keeps the bars away
    let g0 = row(2, "Beta").game(None);
    assert!(g0.playtime_part < 0.0 && g0.playtime_share < 0.0);
}
