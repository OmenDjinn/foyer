//! The order of the rows of a settings page: what is chosen, typed or pressed first, the switches under it.
//! SPDX-License-Identifier: GPL-3.0-only

/// The rows with the switches (`"toggle"`) after the others, within each part of the page: a heading (`"section"`) begins a new part
/// and stays where it is. The order among the switches and among the others stays. Lines that only tell something (`"info"`) at the
/// end of a part stay its end.
pub fn switches_last<T>(rows: Vec<T>, kind: impl Fn(&T) -> String) -> Vec<T> {
    let mut out = Vec::with_capacity(rows.len());
    let mut part: Vec<T> = vec![];
    for r in rows {
        if kind(&r) == "section" {
            part_done(&mut out, std::mem::take(&mut part), &kind);
            out.push(r);
        } else {
            part.push(r);
        }
    }
    part_done(&mut out, part, &kind);
    out
}

fn part_done<T>(out: &mut Vec<T>, mut part: Vec<T>, kind: &impl Fn(&T) -> String) {
    let told = (part.iter().rposition(|r| kind(r) != "info")).map_or(0, |i| i + 1);
    let told = part.split_off(told);
    let (switches, others): (Vec<T>, Vec<T>) = part.into_iter().partition(|r| kind(r) == "toggle");
    out.extend(others);
    out.extend(switches);
    out.extend(told);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(rows: &str) -> String {
        let l = rows.split(' ').map(String::from).collect();
        let kind = |r: &String| {
            match r.as_bytes()[0] {
                b't' => "toggle",
                b's' => "section",
                b'i' => "info",
                b'b' => "button",
                _ => "choice",
            }
            .to_string()
        };
        switches_last(l, kind).join(" ")
    }

    #[test]
    fn switches_stand_under_the_other_settings() {
        assert_eq!(sorted("t1 c1 t2 c2 b1"), "c1 c2 b1 t1 t2");
        // nothing to do
        assert_eq!(sorted("c1 b1 t1"), "c1 b1 t1");
        assert_eq!(sorted("t1 t2"), "t1 t2");
        assert_eq!(sorted("i1 i2"), "i1 i2");
    }

    #[test]
    fn each_heading_keeps_its_own() {
        assert_eq!(sorted("t1 c1 s1 t2 c2 s2 c3 t3"), "c1 t1 s1 c2 t2 s2 c3 t3");
        assert_eq!(sorted("s1 t1 b1"), "s1 b1 t1");
        assert_eq!(sorted("s1 s2 t1"), "s1 s2 t1");
    }

    #[test]
    fn a_line_at_the_end_stays_there() {
        assert_eq!(sorted("t1 b1 i1"), "b1 t1 i1");
        // one between settings belongs to them
        assert_eq!(sorted("t1 i1 c1"), "i1 c1 t1");
        assert_eq!(sorted("t1 i1 s1 t2 c1 i2"), "t1 i1 s1 c1 t2 i2");
    }
}
