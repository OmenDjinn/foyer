use super::*;

fn s(v: &str) -> Value {
    Value::String(v.into())
}

fn rows(m: &VecModel<Value>) -> Vec<String> {
    (0..m.row_count())
        .map(|i| match m.row_data(i) {
            Some(Value::String(x)) => x.to_string(),
            v => panic!("{v:?}"),
        })
        .collect()
}

/// Patch `old` (rows "k:v") into `new`; returns the rows and what was done.
fn run(old: &[&str], new: &[&str]) -> (Vec<String>, Done) {
    let key = |r: &&str| r.split(':').next().unwrap().to_string();
    let model = VecModel::from(old.iter().map(|r| s(r)).collect::<Vec<_>>());
    let ok: Vec<String> = old.iter().map(key).collect();
    let nk: Vec<String> = new.iter().map(key).collect();
    let ok: Vec<&str> = ok.iter().map(String::as_str).collect();
    let nk: Vec<&str> = nk.iter().map(String::as_str).collect();
    let done = patch_keyed(&model, &ok, &nk, &mut |o, n| old[o] != new[n], &mut |n| {
        s(new[n])
    })
    .expect("unique keys");
    (rows(&model), done)
}

#[test]
fn an_insert_at_the_front_is_one_write_not_a_rewrite_of_every_row() {
    let old = ["b:1", "c:1", "d:1", "e:1", "f:1", "g:1"];
    let new = ["a:1", "b:1", "c:1", "d:1", "e:1", "f:1", "g:1"];
    let (r, d) = run(&old, &new);
    assert_eq!(r, new);
    assert_eq!(
        d,
        Done {
            writes: 1,
            reset: false
        }
    );
    // the index patch rewrote all six rows and pushed one
    let m = VecModel::from(old.iter().map(|r| s(r)).collect::<Vec<_>>());
    let d = patch_values(&m, new.iter().map(|r| s(r)).collect());
    assert_eq!(d.writes, 7);
}

#[test]
fn removal_change_and_one_move_cost_one_two_and_two_writes() {
    let base = ["a:1", "b:1", "c:1", "d:1", "e:1", "f:1", "g:1", "h:1"];
    let (r, d) = run(&base, &["a:1", "b:1", "d:1", "e:1", "f:1", "g:1", "h:1"]);
    assert_eq!(r.len(), 7);
    assert_eq!(d.writes, 1, "a removal in the middle is one remove");
    let (_, d) = run(
        &base,
        &["a:1", "b:2", "c:1", "d:1", "e:1", "f:1", "g:1", "h:1"],
    );
    assert_eq!(d.writes, 1, "one changed row is one set");
    let moved_down = ["a:1", "c:1", "d:1", "e:1", "b:1", "f:1", "g:1", "h:1"];
    let (r, d) = run(&base, &moved_down);
    assert_eq!(r, moved_down);
    assert_eq!(
        d,
        Done {
            writes: 2,
            reset: false
        },
        "a move is a remove and an insert"
    );
    let moved_up = ["a:1", "f:2", "b:1", "c:1", "d:1", "e:1", "g:1", "h:1"];
    let (r, d) = run(&base, &moved_up);
    assert_eq!(r, moved_up);
    assert_eq!(d.writes, 3, "moved up and changed: remove, insert, set");
}

#[test]
fn a_sort_or_a_view_change_is_one_set_vec() {
    let base = ["a:1", "b:1", "c:1", "d:1", "e:1", "f:1"];
    let sorted = ["f:1", "e:1", "d:1", "c:1", "b:1", "a:1"];
    let (r, d) = run(&base, &sorted);
    assert_eq!(r, sorted);
    assert_eq!(
        d,
        Done {
            writes: 1,
            reset: true
        }
    );
    let other = ["x:1", "y:1", "z:1", "a:1"];
    let (r, d) = run(&base, &other);
    assert_eq!(r, other);
    assert_eq!(
        d,
        Done {
            writes: 1,
            reset: true
        }
    );
    // from or to an empty list there is nothing to rebuild
    let (_, d) = run(&[], &base);
    assert!(!d.reset);
    let (r, d) = run(&base, &[]);
    assert!(r.is_empty() && !d.reset);
}

#[test]
fn a_key_listed_twice_asks_for_the_index_patch() {
    let model = VecModel::from(vec![s("a"), s("a")]);
    assert_eq!(
        patch_keyed(&model, &["a", "a"], &["a"], &mut |_, _| false, &mut |_| s(
            "a"
        )),
        None
    );
    assert_eq!(
        patch_keyed(
            &model,
            &["a", "b"],
            &["b", "b"],
            &mut |_, _| false,
            &mut |_| s("b")
        ),
        None
    );
}

#[test]
fn random_edits_always_end_with_the_new_rows() {
    // a small deterministic generator: every edit of up to 12 rows ends in the new rows
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    let names: Vec<String> = (0..12).map(|i| format!("{}", (b'a' + i) as char)).collect();
    for _ in 0..3000 {
        let pick = |next: &mut dyn FnMut(u64) -> u64| {
            let mut v: Vec<String> = Vec::new();
            for k in &names {
                if next(3) > 0 {
                    let val = next(2);
                    v.push(format!("{k}:{val}"));
                }
            }
            for i in (1..v.len()).rev() {
                if next(4) == 0 {
                    let j = next(i as u64 + 1) as usize;
                    v.swap(i, j);
                }
            }
            v
        };
        let old = pick(&mut next);
        let new = pick(&mut next);
        let o: Vec<&str> = old.iter().map(String::as_str).collect();
        let n: Vec<&str> = new.iter().map(String::as_str).collect();
        let (r, _) = run(&o, &n);
        assert_eq!(r, new, "from {old:?}");
    }
}
