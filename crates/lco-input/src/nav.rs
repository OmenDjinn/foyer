//! Pure 2D index movement on a grid, for list and shelf navigation.

use crate::Dir;

/// Move `index` one step in `dir` on a grid with `cols` columns and `len` items laid out
/// row by row (the last row may be short). Edges clamp: the index never changes when the
/// move would leave the grid, and Down from a column never lands past `len - 1`
/// (it stops on the last item of a short last row only if that row has a cell in or left
/// of the column; otherwise it stays). `cols == 0` or `len == 0` returns `index`.
///
/// A single shelf is `cols = len` (Left/Right move, Up/Down stay).
pub fn move_index(index: usize, dir: Dir, cols: usize, len: usize) -> usize {
    if cols == 0 || len == 0 {
        return index;
    }
    let index = index.min(len - 1);
    match dir {
        Dir::Left => {
            if index.is_multiple_of(cols) {
                index
            } else {
                index - 1
            }
        }
        Dir::Right => {
            if (index + 1).is_multiple_of(cols) || index + 1 >= len {
                index
            } else {
                index + 1
            }
        }
        Dir::Up => index.checked_sub(cols).unwrap_or(index),
        Dir::Down => {
            let n = index + cols;
            if n < len { n } else { index }
        }
    }
}

/// Jump by `step` items (PageUp/PageDown), clamped to `0..len`. `forward` = PageDown.
pub fn page(index: usize, step: usize, forward: bool, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    if forward {
        (index + step).min(len - 1)
    } else {
        index.saturating_sub(step)
    }
}

/// Move between shelves: Up/Down change the shelf and keep the nearest column.
/// `shelf_lens[s]` is the number of items on shelf `s` (empty shelves are skipped).
/// Returns the new `(shelf, index)`. Left/Right move within the shelf, clamped.
/// At the first or last non-empty shelf Up/Down stay on the shelf (index still clamped).
/// An out-of-range `shelf` is clamped; with no shelves the input is returned unchanged.
pub fn move_in_shelves(
    shelf: usize,
    index: usize,
    dir: Dir,
    shelf_lens: &[usize],
) -> (usize, usize) {
    let Some(last) = shelf_lens.len().checked_sub(1) else {
        return (shelf, index);
    };
    let shelf = shelf.min(last);
    match dir {
        Dir::Left | Dir::Right => {
            let len = shelf_lens[shelf];
            if len == 0 {
                return (shelf, index);
            }
            (shelf, move_index(index, dir, len, len))
        }
        Dir::Up | Dir::Down => {
            let target = if dir == Dir::Up {
                (0..shelf).rev().find(|&s| shelf_lens[s] > 0)
            } else {
                (shelf + 1..=last).find(|&s| shelf_lens[s] > 0)
            };
            let s = target.unwrap_or(shelf);
            match shelf_lens[s] {
                0 => (s, index),
                len => (s, index.min(len - 1)),
            }
        }
    }
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
