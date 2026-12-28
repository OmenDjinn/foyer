//! How wide and how tall a picture has to be for the clips: which clip reaches how far, for the
//! usual sizes and for the widest and tallest the form can make, with everything on that there is.
#[path = "../tests/common/reach.rs"]
mod reach;

use lco_avatar::builtin;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::Stage;
use lco_avatar::refused::Stop;

fn main() {
    let rows = builtin::rows();
    for which in ["a", "b"] {
        let l = Loaded::body(which, &Stop::new()).expect("the built-in figure");
        for (name, sizes) in [("usual", &[][..]), ("largest", &reach::LARGEST[..])] {
            let mut look = rows.usual();
            for (r, c) in [("body", which)].iter().chain(sizes) {
                look = rows.with(&look, r, c).expect("such a choice");
            }
            for r in &reach::reach(&l, &look, &[Stage::default()], 10.0)[0] {
                println!(
                    "body {which}, {name:7} {:12} needs an aspect of {:.3} (at {:.1} s), highest point at {:.3} (at {:.1} s)",
                    r.clip,
                    r.side.0 * 2.0,
                    r.side.1,
                    r.top.0,
                    r.top.1
                );
            }
        }
    }
}
