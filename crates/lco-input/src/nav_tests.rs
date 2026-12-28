use super::*;

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

#[test]
fn single_shelf_clamps() {
    assert_eq!(move_index(0, Dir::Left, 5, 5), 0);
    assert_eq!(move_index(4, Dir::Right, 5, 5), 4);
    assert_eq!(move_index(2, Dir::Right, 5, 5), 3);
    assert_eq!(move_index(2, Dir::Down, 5, 5), 2);
}

#[test]
fn grid_short_last_row() {
    // 7 items, 3 columns: rows [0 1 2] [3 4 5] [6]
    assert_eq!(move_index(4, Dir::Down, 3, 7), 4); // 7 does not exist
    assert_eq!(move_index(3, Dir::Down, 3, 7), 6);
    assert_eq!(move_index(6, Dir::Right, 3, 7), 6);
    assert_eq!(move_index(1, Dir::Up, 3, 7), 1);
}

#[test]
fn degenerate_inputs() {
    for d in DIRS {
        assert_eq!(move_index(3, d, 0, 10), 3);
        assert_eq!(move_index(3, d, 4, 0), 3);
    }
    // index past the end is pulled in first
    assert_eq!(move_index(99, Dir::Left, 5, 5), 3);
    assert_eq!(move_index(99, Dir::Right, 5, 5), 4);
}

/// Reference model: coordinates on the grid.
fn model(index: usize, dir: Dir, cols: usize, len: usize) -> usize {
    let (r, c) = (index / cols, index % cols);
    let (nr, nc) = match dir {
        Dir::Up => (r.checked_sub(1), Some(c)),
        Dir::Down => (Some(r + 1), Some(c)),
        Dir::Left => (Some(r), c.checked_sub(1)),
        Dir::Right => (Some(r), Some(c + 1)),
    };
    match (nr, nc) {
        (Some(nr), Some(nc)) if nc < cols && nr * cols + nc < len => nr * cols + nc,
        _ => index,
    }
}

#[test]
fn move_index_matches_model_exhaustively() {
    for cols in 1..=8 {
        for len in 1..=40 {
            for index in 0..len {
                for d in DIRS {
                    let got = move_index(index, d, cols, len);
                    assert_eq!(
                        got,
                        model(index, d, cols, len),
                        "i={index} {d:?} c={cols} n={len}"
                    );
                    assert!(got < len);
                }
            }
        }
    }
}

#[test]
fn opposite_moves_undo_each_other_when_they_move() {
    for cols in 1..=6 {
        for len in 1..=30 {
            for i in 0..len {
                for (a, b) in [(Dir::Left, Dir::Right), (Dir::Up, Dir::Down)] {
                    let j = move_index(i, a, cols, len);
                    if j != i {
                        assert_eq!(move_index(j, b, cols, len), i);
                    }
                }
            }
        }
    }
}

#[test]
fn page_clamps_exhaustively() {
    assert_eq!(page(0, 5, true, 0), 0);
    assert_eq!(page(3, 5, true, 20), 8);
    assert_eq!(page(18, 5, true, 20), 19);
    assert_eq!(page(3, 5, false, 20), 0);
    assert_eq!(page(12, 5, false, 20), 7);
    for len in 1..=25 {
        for i in 0..len {
            for step in 0..=30 {
                let f = page(i, step, true, len);
                let b = page(i, step, false, len);
                assert!(f < len && b < len && f >= i && b <= i);
            }
        }
    }
}

#[test]
fn shelves_up_down_keep_nearest_column() {
    let lens = [3, 10, 6];
    assert_eq!(move_in_shelves(1, 8, Dir::Down, &lens), (2, 5)); // clamped to shorter shelf
    assert_eq!(move_in_shelves(1, 8, Dir::Up, &lens), (0, 2));
    assert_eq!(move_in_shelves(0, 2, Dir::Down, &lens), (1, 2));
    assert_eq!(move_in_shelves(2, 4, Dir::Up, &lens), (1, 4));
}

#[test]
fn shelves_stop_at_the_ends() {
    let lens = [3, 10];
    assert_eq!(move_in_shelves(0, 1, Dir::Up, &lens), (0, 1));
    assert_eq!(move_in_shelves(1, 7, Dir::Down, &lens), (1, 7));
}

#[test]
fn shelves_skip_empty_ones() {
    let lens = [4, 0, 0, 5];
    assert_eq!(move_in_shelves(0, 3, Dir::Down, &lens), (3, 3));
    assert_eq!(move_in_shelves(3, 4, Dir::Up, &lens), (0, 3));
    // nothing but empty shelves below: stay
    let lens = [4, 0];
    assert_eq!(move_in_shelves(0, 2, Dir::Down, &lens), (0, 2));
}

#[test]
fn shelves_left_right_clamp() {
    let lens = [3, 5];
    assert_eq!(move_in_shelves(0, 0, Dir::Left, &lens), (0, 0));
    assert_eq!(move_in_shelves(0, 2, Dir::Right, &lens), (0, 2));
    assert_eq!(move_in_shelves(1, 2, Dir::Right, &lens), (1, 3));
    assert_eq!(move_in_shelves(1, 2, Dir::Left, &lens), (1, 1));
}

#[test]
fn shelves_degenerate() {
    assert_eq!(move_in_shelves(0, 0, Dir::Down, &[]), (0, 0));
    assert_eq!(move_in_shelves(5, 2, Dir::Left, &[]), (5, 2));
    // out-of-range shelf is clamped
    assert_eq!(move_in_shelves(9, 1, Dir::Left, &[4, 4]), (1, 0));
    // empty current shelf, horizontal move: unchanged
    assert_eq!(move_in_shelves(0, 0, Dir::Right, &[0, 3]), (0, 0));
    // empty current shelf, vertical: leaves it
    assert_eq!(move_in_shelves(0, 0, Dir::Down, &[0, 3]), (1, 0));
}

#[test]
fn shelves_exhaustive_invariants() {
    let sets: [&[usize]; 5] = [&[1], &[3, 1, 7], &[0, 4, 0, 2], &[5, 5, 5], &[0]];
    for lens in sets {
        for shelf in 0..lens.len() {
            for index in 0..lens[shelf].max(1) {
                for d in DIRS {
                    let (s, i) = move_in_shelves(shelf, index, d, lens);
                    assert!(s < lens.len());
                    if lens[s] > 0 {
                        assert!(i < lens[s], "{lens:?} {shelf},{index} {d:?} -> {s},{i}");
                    }
                    match d {
                        Dir::Left | Dir::Right => assert_eq!(s, shelf),
                        Dir::Up => assert!(s <= shelf),
                        Dir::Down => assert!(s >= shelf),
                    }
                }
            }
        }
    }
}
