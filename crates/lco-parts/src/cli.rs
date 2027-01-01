//! `lutris-console --components`: the same as the pages, for a terminal, and for when no window opens.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::check::{self, Word, check};
use crate::details;
use crate::fits::Facts;
use crate::job::{self, From, Step};
use crate::list::Section;
use crate::page::{self, Busy, Do, View};
use crate::parts::{CONTROLLERS, KNOWN, RECORDER, STEAM_ADDON, known, with_lutris};
use crate::store::{Store, named};
use crate::words;
use crate::{links, root, steam};
use lco_update::fetch::Net;
use std::sync::atomic::AtomicBool;

pub const HELP: &str = "\
lutris-console --components list                 the parts and their versions
lutris-console --components look                 read which versions there are
lutris-console --components check [PART]         is it there, and is it the right one?
lutris-console --components install PART [VERSION]
lutris-console --components install PART PART...  several at once; one that fails does not stop the others
    --restart-steam   close Steam for its add-on and start it again. Never under a game
lutris-console --components update [PART]        without a part: all of them
lutris-console --components back PART            use the version before
lutris-console --components remove PART          an extension, or the controller service
lutris-console --components own PART             use the one you installed yourself again
lutris-console --components leave                 all of them go, with what they put elsewhere: Foyer is being removed
lutris-console --components reset                use the parts that came with Foyer
lutris-console --components details              the text for a bug report
";

const RESTART: &str = "--restart-steam";

/// The add-on goes into Steam now: Steam reads it only when it starts.
fn restart_steam(s: &Store, out: &mut dyn FnMut(&str)) -> Result<(), String> {
    let used = s.current(STEAM_ADDON);
    if used.is_none() || steam::waits(&s.dirs, used.as_deref()).is_none() {
        return Ok(());
    }
    let ran = steam::close(&s.dirs)?;
    s.catch_up();
    let waits = steam::waits(&s.dirs, used.as_deref());
    if ran {
        out("Steam starts again");
        steam::start(&s.dirs);
    }
    waits.map_or(Ok(()), |why| {
        Err(format!("The add-on is not in Steam yet: {why}"))
    })
}

/// Run one. What it says goes to `out`. An error is one sentence.
pub fn run(
    args: &[String],
    s: &mut Store,
    f: &Facts,
    from: &From,
    kind: &str,
    out: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let net = Net::default();
    let look = |s: &mut Store| job::look(s, &net, from).map_err(|e| words::trouble(&e));
    // two versions of it would write the library at once
    let closed = |id: &str| match with_lutris(id) && check::lutris_runs() {
        true => Err("Close Lutris and its games first, then try again.".to_string()),
        false => Ok(()),
    };
    match a.as_slice() {
        [] | ["list"] => {
            for k in &KNOWN {
                let r = check(s, k, f);
                let o = s.offer(k, f);
                let new = match (&o.fits, &o.not) {
                    (Some(r), _) => format!("  new: {}", r.version),
                    (None, Some((r, w))) => format!("  {}", words::unfit(&r.version, w)),
                    _ => String::new(),
                };
                let v = r.version.clone().unwrap_or_else(|| "-".into());
                out(&format!(
                    "{:<12} {v:<12} {}{new}",
                    k.id,
                    words::state(&r.word)
                ));
            }
            Ok(())
        }
        ["look"] => look(s),
        ["check", rest @ ..] => {
            let mut bad = 0;
            let one = rest.first().map(|id| named(id)).transpose()?;
            for k in KNOWN.iter().filter(|k| one.is_none_or(|o| o.id == k.id)) {
                let r = check(s, k, f);
                let why = words::why(&r.word);
                out(&format!(
                    "{}: {} {}{}{}",
                    k.id,
                    words::version(&r),
                    words::state(&r.word),
                    if why.is_empty() { "" } else { ". " },
                    why
                ));
                if let Some(p) = &r.path {
                    out(&format!("  {}", p.display()));
                }
                // an extension nobody wants is not wrong
                bad += i32::from(
                    !r.usable() && !(k.section == Section::Extension && r.word == Word::Missing),
                );
            }
            match bad {
                0 => Ok(()),
                n => Err(format!("{n} not in order")),
            }
        }
        ["install", rest @ ..] if rest.contains(&RESTART) => {
            let less: Vec<String> = (args.iter()).filter(|a| *a != RESTART).cloned().collect();
            let done = run(&less, s, f, from, kind, out);
            // the others are in place, whatever became of one of them
            done.and(restart_steam(s, out))
        }
        // each on its own: what one cannot do is no reason for the others
        ["install", rest @ ..] if rest.len() > 1 && known(rest[1]).is_some() => {
            let mut bad: Vec<String> = vec![];
            for id in rest {
                let one = ["install".to_string(), id.to_string()];
                bad.extend(run(&one, s, f, from, kind, out).err());
            }
            match bad.is_empty() {
                true => Ok(()),
                false => Err(bad.join("\n")),
            }
        }
        ["install" | "update", rest @ ..] => {
            let install = a[0] == "install";
            // without a network what came with Foyer can still be installed
            let looked = look(s);
            let one = rest.first().map(|id| named(id)).transpose()?;
            if install && one.is_none() {
                return Err("Which part?".into());
            }
            let mut any = false;
            for k in KNOWN.iter().filter(|k| one.is_none_or(|o| o.id == k.id)) {
                s.ask = k.id == CONTROLLERS;
                if install
                    && rest.len() == 1
                    && let Some(v) = s.aside(k).and_then(|o| o.version)
                {
                    s.take_aside(k, f)?;
                    any = true;
                    out(&format!("{} {v} is used now", k.id));
                    continue;
                }
                let r = match rest.get(1) {
                    Some(v) => Some(
                        s.release(k.id, v)
                            .cloned()
                            .ok_or_else(|| format!("There is no version {v} of {}.", k.name))?,
                    ),
                    // who names the part gets what its page offers: the newest, the same again when it is damaged, or the one they left
                    None if install => {
                        let rows = page::rows(k, &View::of(s, k, f), Busy::No);
                        let v = rows.into_iter().find_map(|r| match r.act {
                            Do::Get(v) => Some(v),
                            _ => None,
                        });
                        v.and_then(|v| s.release(k.id, &v).cloned())
                    }
                    None => s.offer(k, f).fits,
                };
                // an extension that is not there is not wanted
                let there = s.used(k).is_some() || s.outside(k).is_some();
                let Some(r) = r.filter(|_| install || there) else {
                    continue;
                };
                match closed(k.id) {
                    Err(e) if one.is_none() => {
                        out(&format!("{}: {e}", k.id));
                        continue;
                    }
                    closed => closed?,
                }
                if install {
                    s.prefer(k, true, f)?;
                }
                any = true;
                out(&format!("{} {}", k.id, r.version));
                let stop = AtomicBool::new(false);
                let mut said = false;
                job::get(s, &net, from, k, &r, f, &stop, &mut |step| {
                    if step == Step::Checking && !std::mem::replace(&mut said, true) {
                        out("  checking");
                    }
                })
                .map_err(|e| {
                    let used = s.used(k).is_some();
                    format!("{}: {}", k.name, words::trouble_of(&e, used))
                })?;
                out(&match s.used(k) {
                    Some(v) if v == r.version => format!("  {v} is used now"),
                    v => format!("  installed, but {} is used", v.unwrap_or_default()),
                });
            }
            // the one thing of it that only root can put in its place. It records without it too, after a question of the desktop
            if install
                && one.is_some_and(|k| k.id == RECORDER)
                && let Some(v) = s.current(RECORDER)
                && !root::has_helper(&s.dirs)
            {
                match root::helper(&s.dirs, &v) {
                    Ok(()) => {
                        links::set(RECORDER, &s.dirs, Some(&v));
                        out("  it may read the screen now");
                    }
                    Err(e) => out(&format!(
                        "  your desktop will ask which screen to record each time Foyer starts: {e}"
                    )),
                }
                any = true;
            }
            if any {
                return Ok(());
            }
            looked?;
            if let Some(k) = one.filter(|k| s.used(k).is_none() && s.outside(k).is_none()) {
                let why = (s.offer(k, f).not).map(|(r, w)| words::unfit(&r.version, &w));
                let why = why.unwrap_or_else(|| "No version of it was found.".into());
                return Err(format!("{}: {why}", k.name));
            }
            out("Nothing newer.");
            Ok(())
        }
        ["back", id] => {
            closed(id)?;
            s.ask = *id == CONTROLLERS;
            let v = s.back(named(id)?, f)?;
            out(&format!("{id} {v} is used now"));
            Ok(())
        }
        ["remove", id] => job::remove(s, named(id)?),
        ["own", id] => {
            closed(id)?;
            s.ask = *id == CONTROLLERS;
            s.prefer(named(id)?, false, f)
        }
        ["leave"] => job::leave_all(s, out),
        ["reset"] => {
            s.ask = true;
            for c in s.reset(f) {
                out(&format!(
                    "{}: {} is used now",
                    c.id,
                    c.to.as_deref().unwrap_or("the one that came with Foyer")
                ));
            }
            match s.refused.take() {
                Some(e) => Err(format!("controllers: {e}")),
                None => Ok(()),
            }
        }
        ["details"] => {
            out(details::text(s, f, kind).trim_end());
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}
