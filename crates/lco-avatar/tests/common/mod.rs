//! What the tests share: a builder of GLB files (good and bad ones), a card that is made up, and a
//! theme that shows places.
#![allow(dead_code)]
pub mod bad;
pub mod glb;
pub mod reach;
pub mod stage;

use lco_avatar::loaded::Loaded;
use lco_avatar::refused::{Refused, Stop};
use std::sync::OnceLock;

/// a body of the built-in figure, read once for a whole test program
pub fn body(which: &'static str) -> &'static Loaded {
    static A: OnceLock<Loaded> = OnceLock::new();
    static B: OnceLock<Loaded> = OnceLock::new();
    let slot = if which == "b" { &B } else { &A };
    slot.get_or_init(|| {
        Loaded::body(if which == "b" { "b" } else { "a" }, &Stop::new())
            .expect("the built-in figure can be read")
    })
}

/// Bytes of memory this process holds now. `smaps_rollup` counts the pages; `statm` is an estimate
/// that can be 8 MB off with many cores.
pub fn rss() -> usize {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let line = s.lines().find(|l| l.starts_with("Rss:")).unwrap_or("");
    line.split_whitespace()
        .nth(1)
        .and_then(|x| x.parse::<usize>().ok())
        .unwrap_or(0)
        << 10
}

/// Seconds this thread has been on a core. The machine may be busy with other things: the clock on
/// the wall says little.
pub fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/thread-self/stat").unwrap_or_default();
    // the second field is the name in brackets, which may hold blanks
    let f: Vec<&str> = s
        .rsplit(')')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect();
    let t = |k: usize| f.get(k).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    (t(11) + t(12)) / 100.0
}

/// What the app would do with a file: read it, fit our clips to it, draw a still, play it a little.
/// Single-threaded, so that `cpu` sees all.
pub fn swallow(data: &[u8], height: u32) -> Result<(), Refused> {
    use lco_avatar::host::Play;
    use lco_avatar::live::{Changed, Live};
    use lco_avatar::loaded::FileKey;
    use lco_avatar::look::View;
    use lco_avatar::plan::Layer;
    use lco_avatar::still::{self, Spec, Want};
    let stop = Stop::new();
    let l = Loaded::user(FileKey::User("x".into(), 0), data, body("a"), &stop)?;
    let d = Spec::file("x", 0).dress(&l);
    let s = still::draw(
        &l,
        &d,
        &Want {
            height,
            ..Want::default()
        },
        &stop,
    )?;
    assert_eq!(s.px.len(), s.w as usize * s.h as usize * 4);
    still::draw(
        &l,
        &d,
        &Want {
            view: View::Head,
            height,
            ..Want::default()
        },
        &stop,
    )?;
    let mut live = Live::new(&l, &d);
    for k in 0..24 {
        let clip = k % l.info.len().max(1);
        let at = l.info.get(clip).map_or(0.0, |c| c.len * k as f32 / 23.0);
        let face: &'static [&'static str] = if k % 3 == 0 { &["happy", "e0"] } else { &[] };
        let play = Play {
            layers: vec![
                Layer {
                    clip,
                    at,
                    weight: 1.0,
                },
                Layer {
                    clip: 0,
                    at: 0.0,
                    weight: 0.5,
                },
            ],
            breath: 1.0,
            look: (20.0, 10.0),
            blink: 0.5,
            face,
            turn: 30.0,
            own: 1.0,
            floor: 1.0,
            rest: 0.3,
            time: k as f64,
            eyes: (0.0, 0.0),
            held: (k % 2 == 0).then(|| lco_avatar::held::Held {
                k: 1.0,
                t: k as f32 * 0.13,
                land: k as f32 * 0.06 - 0.3,
                kind: (k % 4) as u8,
                bend: 1.0,
                swing: (k as f32 * 0.7).sin(),
            }),
        };
        if live.play(&l, &d, View::Body, &play) == Changed::Unfit {
            break;
        }
        assert!(
            live.rig.pal.iter().flatten().all(|x| !x.is_nan()),
            "a joint that is not a number"
        );
    }
    Ok(())
}
