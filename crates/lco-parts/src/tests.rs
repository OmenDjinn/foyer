use crate::check::{Word, check};
use crate::fits::Unfit;
use crate::list::{Blocked, List, Unread};
use crate::make::{Sheet, add, release};
use crate::outside::Origin;
use crate::page::View;
use crate::parts::{
    BROWSER, CONTROLLERS, DETAILS, DOWNLOADS, IRIS, KNOWN, LUDUSAVI, LUMEN, LUTRIS, LUTRIS_BASE,
    MPV, NXE, PICTURES, PRESENTMON, RECORDER, SCSKILLER, SPOTIFY, STEAM_ADDON, STEAMINPUT, YT_DLP,
};
use crate::store::{Offer, Store, had_foyer};
use crate::testing::{Pc, k, pictures, program, put};
use crate::{cli, details, job, theme, words};
use lco_update::fetch::{Net, Trouble};
use std::path::Path;
use std::sync::atomic::AtomicBool;

const OLD: &str = "6.2.2-4";
const NEW: &str = "6.2.3-1";

fn word(pc: &Pc, s: &crate::store::Store, id: &str) -> Word {
    check(s, k(id), &pc.facts()).word
}

// ------------------------------------------------------------------ install, update, remove, back

#[test]
fn an_extension_is_installed_updated_and_removed() {
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let mut s = pc.start();
    assert_eq!(word(&pc, &s, PRESENTMON), Word::Missing);
    assert_eq!(pc.update(&mut s, PRESENTMON), "0.2.1");
    assert_eq!(pc.runs(&s, PRESENTMON).unwrap(), "presentmon-linux 0.2.1");
    assert_eq!(word(&pc, &s, PRESENTMON), Word::Ready);
    s.worked(k(PRESENTMON));

    let layer = pc
        .dirs
        .data
        .join("vulkan/implicit_layer.d/VkLayer_presentmon.json");
    let lib = |v: &str| {
        let j: serde_json::Value = serde_json::from_slice(&std::fs::read(&layer).unwrap()).unwrap();
        assert_eq!(j["layer"]["implementation_version"], v);
        std::fs::read_to_string(j["layer"]["library_path"].as_str().unwrap()).unwrap()
    };
    assert_eq!(lib("0.2.1"), "layer 0.2.1");

    pc.publish(PRESENTMON, "0.3.0");
    pc.look(&mut s).unwrap();
    assert_eq!(word(&pc, &s, PRESENTMON), Word::Older("0.3.0".into()));
    pc.update(&mut s, PRESENTMON);
    let s2 = pc.start();
    assert_eq!(pc.runs(&s2, PRESENTMON).unwrap(), "presentmon-linux 0.3.0");
    assert_eq!(lib("0.3.0"), "layer 0.3.0");
    assert_eq!(word(&pc, &s2, PRESENTMON), Word::Ready);

    s.remove(k(PRESENTMON)).unwrap();
    assert_eq!(pc.runs(&s, PRESENTMON), None);
    assert!(!layer.exists() && !pc.dirs.part(PRESENTMON).exists());
    assert_eq!(word(&pc, &pc.start(), PRESENTMON), Word::Missing);
}

#[test]
fn a_core_part_is_updated_and_goes_back_and_cannot_be_removed() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    let r = check(&s, k(RECORDER), &pc.facts());
    assert_eq!(
        (r.word, r.version.as_deref(), r.origin),
        (Word::Ready, Some(OLD), Some(Origin::Foyer))
    );
    assert_eq!(pc.update(&mut s, RECORDER), NEW);
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.3");
    // the copy that came with Foyer was not touched
    assert_eq!(
        s.outside(k(RECORDER)).unwrap().version.as_deref(),
        Some(OLD)
    );

    assert_eq!(s.back(k(RECORDER), &pc.facts()).unwrap(), OLD);
    let mut s = pc.start();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    // the one that was left is offered no more, a newer one is
    assert_eq!(s.offer(k(RECORDER), &pc.facts()).fits, None);
    pc.publish(RECORDER, "6.2.3-2");
    assert_eq!(pc.update(&mut s, RECORDER), "6.2.3-2");
    assert_eq!(s.current(RECORDER).as_deref(), Some("6.2.3-2"));

    assert!(
        s.remove(k(RECORDER))
            .unwrap_err()
            .contains("cannot be removed")
    );
    assert_eq!(s.current(RECORDER).as_deref(), Some("6.2.3-2"));
}

#[test]
fn going_back_works_between_two_versions_that_were_fetched_and_the_one_left_can_be_taken_again() {
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let mut s = pc.start();
    pc.update(&mut s, PRESENTMON);
    pc.publish(PRESENTMON, "0.3.0");
    pc.update(&mut s, PRESENTMON);
    assert_eq!(
        s.before(k(PRESENTMON), &pc.facts()).as_deref(),
        Some("0.2.1")
    );
    s.back(k(PRESENTMON), &pc.facts()).unwrap();
    let mut s = pc.start();
    assert_eq!(s.current(PRESENTMON).as_deref(), Some("0.2.1"));
    // there is nothing older
    assert!(s.back(k(PRESENTMON), &pc.facts()).is_err());
    // no news, but there is a way to it
    let o = s.offer(k(PRESENTMON), &pc.facts());
    assert_eq!(
        (o.fits, o.left.map(|r| r.version).as_deref()),
        (None, Some("0.3.0"))
    );
    pc.get(&mut s, PRESENTMON, "0.3.0").unwrap();
    assert_eq!(pc.start().current(PRESENTMON).as_deref(), Some("0.3.0"));
}

#[test]
fn only_what_can_be_gone_back_to_is_kept() {
    let pc = Pc::new();
    let mut s = pc.start();
    for v in ["0.1.0", "0.2.0", "0.2.1", "0.3.0"] {
        pc.publish(PRESENTMON, v);
        pc.update(&mut s, PRESENTMON);
        s.worked(k(PRESENTMON));
    }
    assert_eq!(s.installed(PRESENTMON), ["0.3.0", "0.2.1"]);
    let left = pc.files(&pc.dirs.download());
    assert!(
        left.keys().all(|p| p.extension().unwrap() == "lock"),
        "{left:?}"
    );
}

// ------------------------------------------------------------------ a later Foyer, an earlier Foyer

#[test]
fn a_later_foyer_with_an_older_copy_changes_nothing_and_one_with_a_newer_copy_wins() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, "6.2.2-6");
    let mut s = pc.start();
    pc.update(&mut s, RECORDER);
    pc.ship("6.2.2-5");
    assert_eq!(pc.start().used(k(RECORDER)).as_deref(), Some("6.2.2-6"));
    pc.ship("6.2.4-1");
    let s = pc.start();
    assert_eq!(s.current(RECORDER), None);
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.4");
    // Foyer itself goes back: so does the part
    pc.ship("6.2.2-5");
    assert_eq!(pc.start().used(k(RECORDER)).as_deref(), Some("6.2.2-6"));
}

#[test]
fn a_version_that_needs_a_later_foyer_is_not_offered_but_the_newest_that_fits_is() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, "6.2.2-5");
    pc.publish_with(RECORDER, NEW, |s| s.needs.foyer = "0.4.0".into());
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let o = s.offer(k(RECORDER), &pc.facts());
    assert_eq!(o.fits.unwrap().version, "6.2.2-5");
    let (r, why) = o.not.unwrap();
    assert_eq!(
        (r.version.as_str(), &why),
        (NEW, &Unfit::Foyer("0.4.0".into()))
    );
    assert_eq!(
        words::unfit(&r.version, &why),
        "Version 6.2.3-1 needs Foyer 0.4.0."
    );
    // and it is not installed when somebody asks for it by name
    let e = pc.get(&mut s, RECORDER, NEW).unwrap_err();
    assert!(matches!(e, Trouble::Unfit(_)), "{e:?}");
    assert_eq!(s.current(RECORDER), None);
}

#[test]
fn both_foyers_take_the_version_that_fits_them() {
    let mut pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let mut s = pc.start();
    pc.update(&mut s, PRESENTMON);
    s.worked(k(PRESENTMON));
    pc.foyer = "0.4.0".into();
    pc.publish_with(PRESENTMON, "0.4.0", |s| s.needs.foyer = "0.4.0".into());
    let mut s = pc.start();
    pc.update(&mut s, PRESENTMON);
    assert_eq!(s.current(PRESENTMON).as_deref(), Some("0.4.0"));
    // Foyer 0.4.0 fails its own trial and the one before comes back
    pc.foyer = "0.3.0".into();
    assert_eq!(pc.start().current(PRESENTMON).as_deref(), Some("0.2.1"));
    pc.foyer = "0.4.0".into();
    assert_eq!(pc.start().current(PRESENTMON).as_deref(), Some("0.4.0"));
}

#[test]
fn what_is_not_known_does_not_fit() {
    let pc = Pc::new();
    let f = pc.facts();
    let why = |v: &str, change: &dyn Fn(&mut crate::make::Sheet)| {
        pc.publish_with(PRESENTMON, v, |s| change(s));
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        s.offer(k(PRESENTMON), &f).not.unwrap().1
    };
    let api = |v: &'static str| move |s: &mut crate::make::Sheet| s.needs.api = v.into();
    assert_eq!(
        why("1.0", &api("presentmon 2.0")),
        Unfit::Api("presentmon 2.0".into())
    );
    assert_eq!(why("1.1", &api("")), Unfit::Api("".into()));
    assert_eq!(
        why("1.2", &api("recorder 1.0")),
        Unfit::Api("recorder 1.0".into())
    );
    let other = why("1.3", &|s| {
        s.needs.other.insert("moon".into(), "full".into());
    });
    assert_eq!(other, Unfit::Unknown("moon".into()));
    let part = why("1.4", &|s| {
        s.needs.parts.insert(RECORDER.into(), "7.0-1".into());
    });
    assert_eq!(part, Unfit::Part(RECORDER.into(), "7.0-1".into()));
    let lib = why("1.5", &|s| s.system.libs.push("libmoon.so.1".into()));
    assert_eq!(lib, Unfit::System("libmoon.so.1".into()));
    // two interfaces of one part: aria2 1.37 and aria2-next
    for (api, fits) in [("1.0", true), ("2.0", true), ("2.1", true), ("3.0", false)] {
        let n = crate::list::Needs {
            api: format!("downloads {api}"),
            ..Default::default()
        };
        assert_eq!(
            crate::fits::needs(&n, k(DOWNLOADS), &f).is_ok(),
            fits,
            "{api}"
        );
    }
    // a later minor number has all that this Foyer needs
    pc.publish_with(PRESENTMON, "1.6", |s| s.needs.api = "presentmon 1.7".into());
    assert_eq!(pc.update(&mut pc.start(), PRESENTMON), "1.6");
}

#[test]
fn a_newer_glibc_and_another_helper_protocol_do_not_fit() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let set = |glibc: &str, kms: &[u32]| {
        pc.list(|l| {
            let b = &mut l.components.get_mut(RECORDER).unwrap().releases[0].builds[0];
            b.system.glibc = glibc.into();
            b.system.kms = kms.to_vec();
            l.serial += 1;
        });
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        s.offer(k(RECORDER), &pc.facts())
    };
    assert_eq!(
        set("2.44", &[]).not.unwrap().1,
        Unfit::System("glibc 2.44 or newer".into())
    );
    assert!(set("2.43", &[]).fits.is_some());
    assert!(set("2.9", &[]).fits.is_some());
    // without a helper, or with one that does not say what it speaks, the trial decides
    assert!(set("2.43", &[7]).fits.is_some());
    put(&pc.dirs.system.join("usr/bin/gsr-kms-server"), "x", true);
    assert!(set("2.43", &[7]).fits.is_some());
    put(
        &pc.dirs
            .system
            .join("usr/lib/lutris-console/gsr/gsr-kms-server"),
        "x",
        true,
    );
    assert!(matches!(set("2.43", &[7]).not.unwrap().1, Unfit::System(_)));
    assert!(set("2.43", &[6, 7, 8]).fits.is_some());
}

#[test]
fn a_version_goes_when_the_system_loses_its_library_and_comes_back_with_it() {
    let pc = Pc::new();
    pc.ship(OLD);
    let lib = pc.dirs.system.join("usr/lib/libavcodec.so.63");
    put(&lib, "", false);
    pc.publish_with(RECORDER, NEW, |s| {
        s.system.libs.push("libavcodec.so.63".into())
    });
    let mut s = pc.start();
    pc.update(&mut s, RECORDER);
    std::fs::remove_file(&lib).unwrap();
    let mut s = crate::store::Store::open(pc.dirs.clone(), &[pc.public]);
    let c = s.settle(&pc.facts());
    assert_eq!(
        (c[0].from.as_deref(), c[0].to.as_deref()),
        (Some(NEW), None)
    );
    assert!(c[0].why.as_ref().unwrap().contains("libavcodec"));
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    put(&lib, "", false);
    assert_eq!(pc.start().current(RECORDER).as_deref(), Some(NEW));
}

#[test]
fn a_version_that_is_called_back_is_not_offered_and_not_used() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    pc.update(&mut s, RECORDER);
    let block = |from: &str| {
        pc.list(|l| {
            l.components.get_mut(RECORDER).unwrap().releases[0].blocked = Some(Blocked {
                from_foyer: from.into(),
                why: "it eats clips".into(),
            });
            l.serial += 1;
        });
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        s.settle(&pc.facts());
        s
    };
    assert_eq!(block("0.4.0").current(RECORDER).as_deref(), Some(NEW));
    let s = block("");
    assert_eq!(s.used(k(RECORDER)).as_deref(), Some(OLD));
    assert_eq!(s.offer(k(RECORDER), &pc.facts()), Default::default());
}

// ------------------------------------------------------------------ downloads that go wrong, no network

/// Nothing of what is in use may be different after `f`.
fn nothing_changes(pc: &Pc, f: impl FnOnce(&mut crate::store::Store) -> Trouble) -> Trouble {
    let mut s = pc.start();
    let used = |pc: &Pc| {
        let mut m = pc.files(&pc.dirs.root());
        m.retain(|p, _| {
            let t = p.to_string_lossy();
            !t.contains("/download/")
                && !t.ends_with("components.list")
                && !t.ends_with("state.json")
                && !t.ends_with("lock")
        });
        (
            m,
            pc.files(&pc.dirs.home),
            pc.files(&pc.dirs.data.join("vulkan")),
        )
    };
    let before = used(pc);
    let e = f(&mut s);
    assert!(used(pc) == before);
    pc.start();
    assert!(used(pc) == before);
    e
}

#[test]
fn a_download_that_is_cut_or_changed_changes_nothing_and_the_next_one_works() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let zip = pc.at(&format!("web/foyer-recorder-{NEW}-x86_64.zip"));
    let good = std::fs::read(&zip).unwrap();

    std::fs::write(&zip, &good[..good.len() / 2]).unwrap();
    let e = nothing_changes(&pc, |s| {
        pc.look(s).unwrap();
        pc.get(s, RECORDER, NEW).unwrap_err()
    });
    assert!(matches!(e, Trouble::Cut | Trouble::Broken(_)), "{e:?}");

    let mut bad = good.clone();
    let i = bad.len() / 2;
    bad[i] ^= 1;
    std::fs::write(&zip, &bad).unwrap();
    let e = nothing_changes(&pc, |s| pc.get(s, RECORDER, NEW).unwrap_err());
    assert!(matches!(e, Trouble::Broken(_)), "{e:?}");

    std::fs::remove_file(&zip).unwrap();
    let e = nothing_changes(&pc, |s| pc.get(s, RECORDER, NEW).unwrap_err());
    assert_eq!(e, Trouble::Gone);

    std::fs::write(&zip, &good).unwrap();
    let mut s = pc.start();
    pc.get(&mut s, RECORDER, NEW).unwrap();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.3");
}

#[test]
fn a_download_that_is_stopped_changes_nothing() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let e = nothing_changes(&pc, |s| {
        pc.look(s).unwrap();
        let r = s.release(RECORDER, NEW).unwrap().clone();
        let stop = AtomicBool::new(true);
        job::get(
            s,
            &Net::quick(),
            &pc.from(),
            k(RECORDER),
            &r,
            &pc.facts(),
            &stop,
            &mut |_| {},
        )
        .unwrap_err()
    });
    assert_eq!(e, Trouble::Stopped);
}

#[test]
fn a_version_that_does_not_start_here_never_gets_in_use_and_is_not_offered_again() {
    let pc = Pc::new();
    pc.ship(OLD);
    let bad = pc.tree(RECORDER, NEW);
    for (text, says) in [
        ("#!/bin/sh\n# set-paused settle\nexit 127\n", "exit"),
        (
            "#!/bin/sh\n# set-paused settle\necho 6.2.2\n",
            "instead of 6.2.3-1",
        ),
        ("#!/bin/sh\necho 6.2.3\n", "cannot do"),
    ] {
        let _ = std::fs::remove_file(pc.at("web/plain.json"));
        std::fs::remove_dir_all(pc.dirs.root()).ok();
        let (p, _) = {
            put(&bad.join(k(RECORDER).program), text, true);
            crate::make::release(
                &Pc::sheet(RECORDER, NEW),
                std::slice::from_ref(&bad),
                &pc.at("web"),
                "",
                1,
            )
            .unwrap()
        };
        pc.publish_list(&crate::make::add(None, RECORDER, p, 1, false).unwrap());
        let e = nothing_changes(&pc, |s| {
            pc.look(s).unwrap();
            pc.get(s, RECORDER, NEW).unwrap_err()
        });
        assert!(matches!(&e, Trouble::Unfit(t) if t.contains(says)), "{e:?}");
        let s = pc.start();
        assert_eq!(s.offer(k(RECORDER), &pc.facts()).fits, None);
        assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    }
}

#[test]
fn without_a_network_everything_works_and_the_last_list_is_still_known() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    std::fs::rename(pc.at("web"), pc.at("gone")).unwrap();
    let mut s = pc.start();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    assert!(pc.look(&mut s).is_err());
    assert_eq!(s.offer(k(RECORDER), &pc.facts()).fits.unwrap().version, NEW);
    // what came with Foyer as a package needs no network
    let name = format!("foyer-recorder-{NEW}-x86_64.zip");
    std::fs::copy(pc.at("gone").join(&name), pc.at("shipped").join(&name)).unwrap();
    pc.get(&mut s, RECORDER, NEW).unwrap();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.3");
}

// ------------------------------------------------------------------ the list

#[test]
fn only_a_list_with_our_signature_counts_and_never_an_older_one() {
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let file = pc.at("web/components.list");
    let first = std::fs::read(&file).unwrap();
    pc.publish(PRESENTMON, "0.3.0");
    let second = std::fs::read(&file).unwrap();

    let mut s = pc.start();
    let mut take = |b: &[u8], keys: &[crate::list::Key]| s.take_list(b, keys, 5);
    let (_, other) = crate::list::new_key().unwrap();
    assert_eq!(take(&second, &[]), Err(Unread::Unsigned));
    assert_eq!(take(&second, &[other]), Err(Unread::Unsigned));
    for i in [0, 30, 60, second.len() / 2, second.len() - 1] {
        let mut t = second.clone();
        t[i] ^= 1;
        assert!(take(&t, &[pc.public]).is_err(), "byte {i}");
    }
    assert!(take(b"", &[pc.public]).is_err());
    assert!(
        take(
            &second[second.iter().position(|b| *b == b'\n').unwrap() + 1..],
            &[pc.public]
        )
        .is_err()
    );
    // one of two keys is enough: that is how a key is replaced
    assert_eq!(take(&second, &[other, pc.public]), Ok(()));
    assert!(matches!(take(&first, &[pc.public]), Err(Unread::Broken(e)) if e.contains("older")));
    let mut s = pc.start();
    assert!(
        s.take_list(&first, &[pc.public], 5).is_err(),
        "also after a new start"
    );
    assert_eq!(
        s.offer(k(PRESENTMON), &pc.facts()).fits.unwrap().version,
        "0.3.0"
    );
}

#[test]
fn a_list_of_a_later_foyer_is_read_as_far_as_it_is_known() {
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let l: List = serde_json::from_slice(&std::fs::read(pc.at("web/plain.json")).unwrap()).unwrap();
    let mut v = serde_json::to_value(&l).unwrap();
    v["components"]["hologram"] =
        serde_json::json!({"name":"Hologram","section":"moon","releases":[]});
    v["news"] = "x".into();
    assert!(List::parse(v.to_string().as_bytes()).is_ok());
    v["format"] = 2.into();
    assert_eq!(List::parse(v.to_string().as_bytes()), Err(Unread::Newer(2)));
}

#[test]
fn names_that_lead_out_of_the_folder_are_refused() {
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let t = std::fs::read_to_string(pc.at("web/plain.json")).unwrap();
    for bad in [
        "../../x", "/etc", "a/b", "", ".", "..", "a..b", "-x", "a\u{0}b",
    ] {
        let quoted = serde_json::to_string(bad).unwrap();
        let v = t.replacen("\"version\":\"0.2.1\"", &format!("\"version\":{quoted}"), 1);
        assert_ne!(v, t);
        assert!(List::parse(v.as_bytes()).is_err(), "{bad:?}");
        let v = t.replacen("\"presentmon\":{", &format!("{quoted}:{{"), 1);
        assert!(List::parse(v.as_bytes()).is_err(), "{bad:?}");
    }
}

#[test]
fn a_package_with_more_or_other_files_than_its_card_is_refused() {
    use std::io::Write;
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.2.1");
    let zip = pc.at("web/foyer-presentmon-0.2.1-x86_64.zip");
    let mut z = zip::ZipWriter::new_append(
        std::fs::File::options()
            .read(true)
            .write(true)
            .open(&zip)
            .unwrap(),
    )
    .unwrap();
    z.start_file("tree/bin/more", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(b"x").unwrap();
    z.finish().unwrap();
    // even when the list says that this package is the right one
    pc.list(|l| {
        let b = &mut l.components.get_mut(PRESENTMON).unwrap().releases[0].builds[0];
        let (sum, size) = lco_update::sums::of_file(&zip, None).unwrap();
        b.package.sha256 = sum;
        b.package.size = size;
        l.serial += 1;
    });
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let e = pc.get(&mut s, PRESENTMON, "0.2.1").unwrap_err();
    assert!(
        matches!(&e, Trouble::Broken(t) if t.contains("not in its card")),
        "{e:?}"
    );
    assert_eq!(s.installed(PRESENTMON), Vec::<String>::new());
}

// ------------------------------------------------------------------ a version that fails later

#[test]
fn a_new_version_that_fails_twice_goes_back_by_itself() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    s.worked(k(RECORDER));
    pc.update(&mut s, RECORDER);
    let f = pc.facts();
    assert_eq!(s.failed(k(RECORDER), "it ended", false, &f), None);
    let mut s = pc.start();
    let c = s.failed(k(RECORDER), "it ended", false, &f).unwrap();
    assert_eq!((c.from.as_deref(), c.to.as_deref()), (Some(NEW), Some(OLD)));
    let s = pc.start();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    assert_eq!(s.offer(k(RECORDER), &f).fits, None);
    assert!(details::text(&s, &f, "test").contains("6.2.3-1 did not work: it ended"));
}

#[test]
fn a_version_that_did_its_work_once_is_not_thrown_out_for_a_failure() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    s.worked(k(RECORDER));
    pc.update(&mut s, RECORDER);
    let f = pc.facts();
    s.failed(k(RECORDER), "no screen was picked", false, &f);
    s.worked(k(RECORDER));
    for _ in 0..5 {
        assert_eq!(
            s.failed(k(RECORDER), "no screen was picked", false, &f),
            None
        );
    }
    assert_eq!(s.current(RECORDER).as_deref(), Some(NEW));
    // but at once when it does not even start
    assert!(
        s.failed(k(RECORDER), "libmoon.so.1 is missing", true, &f)
            .is_some()
    );
    assert_eq!(s.used(k(RECORDER)).as_deref(), Some(OLD));
}

#[test]
fn one_that_never_worked_here_is_not_blamed_on_the_new_version() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    pc.update(&mut s, RECORDER);
    for _ in 0..5 {
        assert_eq!(
            s.failed(
                k(RECORDER),
                "no graphics card can do it",
                false,
                &pc.facts()
            ),
            None
        );
    }
    assert_eq!(s.current(RECORDER).as_deref(), Some(NEW));
}

#[test]
fn an_update_that_is_cut_off_anywhere_leaves_a_part_that_works() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    pc.update(&mut s, RECORDER);
    let part = pc.dirs.part(RECORDER);
    // half unpacked, half renamed, a link that was not finished
    put(
        &part.join("new-6.2.4-1-77/tree/bin/gpu-screen-recorder"),
        "half",
        true,
    );
    put(
        &part.join("versions/6.2.5-1/tree/bin/gpu-screen-recorder"),
        "no card",
        true,
    );
    std::os::unix::fs::symlink("versions/6.2.5-1", part.join("current.new")).unwrap();
    std::fs::write(pc.dirs.root().join("state.json.tmp"), "half").unwrap();
    assert_eq!(pc.runs(&pc.start(), RECORDER).unwrap(), "6.2.3");
    // the state is lost
    std::fs::write(pc.dirs.root().join("state.json"), "{").unwrap();
    assert_eq!(pc.runs(&pc.start(), RECORDER).unwrap(), "6.2.3");
    // the link is lost, or leads nowhere
    std::fs::remove_file(part.join("current")).unwrap();
    assert_eq!(pc.runs(&pc.start(), RECORDER).unwrap(), "6.2.3");
    std::fs::remove_file(part.join("current")).unwrap();
    std::os::unix::fs::symlink("versions/6.2.5-1", part.join("current")).unwrap();
    assert_eq!(pc.runs(&pc.start(), RECORDER).unwrap(), "6.2.3");
    // the version itself is lost: what came with Foyer is used
    std::fs::remove_dir_all(part.join("versions")).unwrap();
    assert_eq!(pc.runs(&pc.start(), RECORDER).unwrap(), "6.2.2");
}

#[test]
fn the_mpv_and_the_yt_dlp_of_the_system_do_until_ours_are_there() {
    let pc = Pc::new();
    for id in [MPV, YT_DLP] {
        assert_eq!(word(&pc, &pc.start(), id), Word::Missing, "{id}");
    }
    let bin = pc.at("system/usr/bin");
    put(
        &bin.join("mpv"),
        "#!/bin/sh\necho 'mpv v0.41.0 Copyright © 2000-2026 mpv/MPlayer/mplayer2 projects'\n",
        true,
    );
    put(&bin.join("yt-dlp"), "#!/bin/sh\necho 2026.11.20\n", true);
    for (id, theirs, ours) in [
        (MPV, "0.41.0", "0.42.0-1"),
        (YT_DLP, "2026.11.20", "2026.12.12-1"),
    ] {
        let r = check(&pc.start(), k(id), &pc.facts());
        assert_eq!((r.word, r.version.as_deref()), (Word::Spare, Some(theirs)));
        pc.publish(id, ours);
        pc.update(&mut pc.start(), id);
        let r = check(&pc.start(), k(id), &pc.facts());
        assert_eq!((r.word, r.version.as_deref()), (Word::Ready, Some(ours)));
    }
}

#[test]
fn a_part_is_refused_when_a_program_beside_its_main_one_does_not_start() {
    for (id, v, beside) in [
        (MPV, "0.42.0-1", "ffmpeg"),
        (MPV, "0.42.0-1", "ffprobe"),
        (YT_DLP, "2026.12.12-1", "qjs"),
    ] {
        let pc = Pc::new();
        let tree = pc.tree(id, v);
        put(&tree.join("bin").join(beside), "#!/bin/sh\nexit 1\n", true);
        pc.publish_tree(id, v, &tree);
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        let e = pc.get(&mut s, id, v).unwrap_err();
        assert!(format!("{e:?}").contains(beside), "{e:?}");
        assert_eq!(pc.start().current(id), None, "{beside}");
    }
}

#[test]
fn a_new_version_is_tried_as_deep_as_it_will_stand() {
    // our Lutris finds its base by "../../../../../lutris-base/current": with one folder less it ran on the Python of the system instead,
    // and was refused on every PC where that one has no GTK (2027-01-01)
    let pc = Pc::new();
    let s = pc.start();
    let there = s.dirs.version(LUTRIS, "0.5.23-4");
    let room = s.room_for(LUTRIS, "0.5.23-4").unwrap();
    assert!(room.is_dir());
    assert_eq!(room.components().count(), there.components().count());
    Store::leave_room(&room).unwrap();
    assert_eq!(std::fs::read_dir(s.dirs.part(LUTRIS)).unwrap().count(), 0);
    Store::leave_room(&room).unwrap();
}

// ------------------------------------------------------------------ is it the right one

#[test]
fn a_changed_or_missing_file_is_found_and_repaired() {
    let pc = Pc::new();
    pc.publish(PRESENTMON, "0.3.0");
    let mut s = pc.start();
    pc.update(&mut s, PRESENTMON);
    let tree = pc.dirs.version(PRESENTMON, "0.3.0").join("tree");
    let lib = tree.join("lib/libVkLayer_presentmon.so");
    let layer = pc
        .dirs
        .data
        .join("vulkan/implicit_layer.d/VkLayer_presentmon.json");
    let same_size = "layer 0.3.9";
    let hurt: [&dyn Fn(); 5] = [
        &|| put(&lib, same_size, true),
        &|| std::fs::remove_file(&lib).unwrap(),
        &|| {
            put(
                &tree.join("bin/presentmon"),
                &program(PRESENTMON, "0.3.0", "9.9.9"),
                true,
            )
        },
        &|| {
            put(
                &tree.join("bin/presentmon"),
                &program(PRESENTMON, "0.3.0", "0.3.0"),
                false,
            )
        },
        &|| std::fs::remove_file(&layer).unwrap(),
    ];
    for (i, h) in hurt.iter().enumerate() {
        h();
        assert!(
            matches!(word(&pc, &s, PRESENTMON), Word::Damaged(_)),
            "{i}: {:?}",
            word(&pc, &s, PRESENTMON)
        );
        pc.get(&mut s, PRESENTMON, "0.3.0").unwrap();
        assert_eq!(word(&pc, &s, PRESENTMON), Word::Ready, "{i}");
    }
    // somebody changes a file and the card with it
    let card = pc.dirs.version(PRESENTMON, "0.3.0").join("component.json");
    let t = std::fs::read_to_string(&card).unwrap();
    let old = lco_update::sums::of(b"layer 0.3.0");
    let new = lco_update::sums::of(same_size.as_bytes());
    std::fs::write(&card, t.replace(&old, &new)).unwrap();
    put(&lib, same_size, true);
    assert!(matches!(word(&pc, &s, PRESENTMON), Word::Damaged(_)));
}

#[test]
fn the_users_own_build_is_left_alone_until_the_user_wants_ours() {
    let pc = Pc::new();
    let own = pc.dirs.home.join(".local/bin/presentmon");
    put(&own, &program(PRESENTMON, "0.1.9", "mine"), true);
    let layer = pc
        .dirs
        .data
        .join("vulkan/implicit_layer.d/VkLayer_presentmon.json");
    put(&layer, r#"{"layer":{"library_path":"/mine.so"}}"#, false);
    let mine = std::fs::read(&layer).unwrap();
    pc.publish(PRESENTMON, "0.3.0");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let r = check(&s, k(PRESENTMON), &pc.facts());
    assert_eq!(
        (r.word, r.version.as_deref(), r.origin),
        (Word::Own, Some("0.1.9"), Some(Origin::Own))
    );
    // fetching it alone does not put it in use
    pc.get(&mut s, PRESENTMON, "0.3.0").unwrap();
    assert_eq!(pc.runs(&s, PRESENTMON).unwrap(), "presentmon-linux 0.1.9");
    assert_eq!(std::fs::read(&layer).unwrap(), mine);
    let f = pc.facts();
    s.prefer(k(PRESENTMON), true, &f).unwrap();
    assert_eq!(pc.runs(&s, PRESENTMON).unwrap(), "presentmon-linux 0.3.0");
    assert_eq!(word(&pc, &s, PRESENTMON), Word::Ready);
    s.prefer(k(PRESENTMON), false, &f).unwrap();
    assert_eq!(pc.runs(&s, PRESENTMON).unwrap(), "presentmon-linux 0.1.9");
    assert_eq!(std::fs::read(&layer).unwrap(), mine);
    s.prefer(k(PRESENTMON), true, &f).unwrap();
    s.remove(k(PRESENTMON)).unwrap();
    assert_eq!(std::fs::read(&layer).unwrap(), mine);
    assert!(own.is_file());
}

#[test]
fn one_that_cannot_do_what_foyer_needs_is_told_apart() {
    let pc = Pc::new();
    let f = pc.dirs.libs[0].join("gsr/gpu-screen-recorder");
    put(&f, "#!/bin/sh\necho 6.2.2\n", true);
    assert_eq!(word(&pc, &pc.start(), RECORDER), Word::Other);
    put(&f, "#!/bin/sh\nexit 1\n", true);
    assert!(matches!(word(&pc, &pc.start(), RECORDER), Word::Broken(_)));
    put(&f, &program(RECORDER, OLD, "mine"), true);
    assert_eq!(word(&pc, &pc.start(), RECORDER), Word::Own);
}

#[test]
fn a_program_that_runs_from_before_the_update_is_seen() {
    let pc = Pc::new();
    // a real program, so that the kernel names its file
    let f = pc.dirs.libs[0].join("gsr/gpu-screen-recorder");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::copy("/usr/bin/sleep", &f).unwrap();
    // (another test that starts a program at this moment may still hold the file)
    let mut old = loop {
        match std::process::Command::new(&f).arg("60").spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {}
            c => break c.unwrap(),
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    s.prefer(k(RECORDER), true, &pc.facts()).unwrap();
    pc.update(&mut s, RECORDER);
    let w = word(&pc, &s, RECORDER);
    old.kill().unwrap();
    old.wait().unwrap();
    assert_eq!(w, Word::StillOld);
    assert_eq!(word(&pc, &s, RECORDER), Word::Ready);
}

// ------------------------------------------------------------------ people who have Foyer already

#[test]
fn what_was_there_before_there_were_parts_is_used_as_before() {
    let pc = Pc::new();
    pc.ship(OLD);
    let before = (pc.files(&pc.dirs.home), pc.files(&pc.dirs.data));
    let s = pc.start();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    // a start alone writes nothing
    assert_eq!((pc.files(&pc.dirs.home), pc.files(&pc.dirs.data)), before);
    // PresentMon from our system package is known by its checksum
    let f = pc.dirs.system.join("usr/bin/presentmon");
    put(&f, &program(PRESENTMON, "0.2.1", "0.2.1"), true);
    pc.publish(PRESENTMON, "0.2.1");
    pc.publish(PRESENTMON, "0.3.0");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let r = check(&s, k(PRESENTMON), &pc.facts());
    assert_eq!(
        (r.word, r.origin),
        (Word::Older("0.3.0".into()), Some(Origin::System))
    );
    pc.update(&mut s, PRESENTMON);
    assert_eq!(pc.runs(&s, PRESENTMON).unwrap(), "presentmon-linux 0.3.0");
    // the package is there still, and is the way back
    assert_eq!(s.back(k(PRESENTMON), &pc.facts()).unwrap(), "0.2.1");
    assert_eq!(pc.runs(&s, PRESENTMON).unwrap(), "presentmon-linux 0.2.1");
}

#[test]
fn each_part_is_updated_without_a_change_to_the_others_or_to_foyer() {
    let pc = Pc::new();
    pc.ship(OLD);
    let versions = [
        (RECORDER, NEW),
        (DOWNLOADS, "1.37.0-4"),
        (PRESENTMON, "0.3.0"),
        (SCSKILLER, "1.4.10-1"),
        (LUDUSAVI, "0.32.2-1"),
        (LUTRIS_BASE, "1.0.0-1"),
        (LUTRIS, "0.5.23-4"),
        (PICTURES, "0.3.0-6"),
        (CONTROLLERS, "0.85.0-5"),
        (STEAMINPUT, "0.1.1-1"),
        (MPV, "0.42.0-1"),
        (YT_DLP, "2026.12.12-1"),
        (STEAM_ADDON, "0.3.0-1"),
        (NXE, "1.0.1"),
        (LUMEN, "1.1.0"),
        (IRIS, "1.0.1"),
        (BROWSER, "1.0.1"),
        (DETAILS, "9.0.1"),
        (SPOTIFY, "1.0.1"),
    ];
    pc.service("0.85.0-4");
    pc.steam(&[]);
    assert_eq!(versions.len(), KNOWN.len());
    for (id, v) in versions {
        pc.publish(id, v);
    }
    for (id, _) in versions {
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        let others = |pc: &Pc| {
            let mut m = pc.files(&pc.dirs.data);
            m.extend(pc.files(&pc.dirs.home));
            let mine = pc.dirs.part(id);
            m.retain(|p, _| {
                let t = p.to_string_lossy();
                !p.starts_with(&mine)
                    && !t.ends_with("state.json")
                    && !t.ends_with("lock")
                    && !(id == PRESENTMON && t.contains("/vulkan/"))
                    && !(id == LUDUSAVI && t.contains("/applications/"))
                    && !(id == STEAMINPUT && t.contains("/systemd/user/"))
                    && !(id == STEAM_ADDON && t.contains("/millennium/"))
            });
            m
        };
        let before = others(&pc);
        pc.update(&mut s, id);
        assert!(others(&pc) == before, "{id}");
        assert_eq!(word(&pc, &s, id), Word::Ready);
    }
}

#[test]
fn the_same_version_made_twice_is_still_the_one_that_came_with_foyer() {
    let pc = Pc::new();
    for (id, now, next) in [(RECORDER, OLD, NEW), (DOWNLOADS, "1.37.0-3", "1.37.0-4")] {
        // the copy of this Foyer was made on another PC than the one that is published: another checksum
        pc.ships(id, now, "made here");
        pc.publish(id, now);
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        let r = check(&s, k(id), &pc.facts());
        assert_eq!(
            (r.word, r.origin),
            (Word::Ready, Some(Origin::Foyer)),
            "{id}"
        );
        assert_eq!(r.version.as_deref(), Some(now));
        // so it goes on to the next one by itself
        pc.publish(id, next);
        assert_eq!(pc.update(&mut s, id), next);
        assert_eq!(s.current(id).as_deref(), Some(next));
        assert_eq!(s.back(k(id), &pc.facts()).unwrap(), now);
    }
}

#[test]
fn the_download_engine_of_the_system_serves_until_ours_is_there() {
    let pc = Pc::new();
    let theirs = pc.dirs.path[0].join("aria2c");
    put(&theirs, &program(DOWNLOADS, "1.36.0-1", "theirs"), true);
    let before = std::fs::read(&theirs).unwrap();
    pc.publish(DOWNLOADS, "1.37.0-3");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let r = check(&s, k(DOWNLOADS), &pc.facts());
    assert!(r.usable());
    assert_eq!(
        (r.word, r.version.as_deref(), r.origin),
        (Word::Spare, Some("1.36.0"), Some(Origin::Spare))
    );
    // ours is used once it is there, without another question
    pc.update(&mut s, DOWNLOADS);
    let s = pc.start();
    assert_eq!(
        pc.runs(&s, DOWNLOADS).unwrap(),
        "aria2 version 1.37.0\nmore"
    );
    assert_eq!(word(&pc, &s, DOWNLOADS), Word::Ready);
    assert_eq!(std::fs::read(&theirs).unwrap(), before);
    // and one that Foyer brings comes before that of the system, too
    let pc = Pc::new();
    put(&pc.dirs.path[0].join("aria2c"), "#!/bin/sh\nexit 1\n", true);
    pc.ships(DOWNLOADS, "1.37.0-3", "ours");
    assert_eq!(word(&pc, &pc.start(), DOWNLOADS), Word::Ready);
}

#[test]
fn one_of_the_system_serves_again_when_ours_does_not_work() {
    let pc = Pc::new();
    let theirs = pc.dirs.path[0].join("aria2c");
    put(&theirs, &program(DOWNLOADS, "1.36.0-1", "theirs"), true);
    pc.publish(DOWNLOADS, "1.37.0-3");
    let mut s = pc.start();
    pc.update(&mut s, DOWNLOADS);
    let c = s.failed(k(DOWNLOADS), "it did not start", true, &pc.facts());
    assert_eq!(c.unwrap().from.as_deref(), Some("1.37.0-3"));
    assert_eq!(word(&pc, &pc.start(), DOWNLOADS), Word::Spare);
    // and it is not offered a second time
    assert!(s.offer(k(DOWNLOADS), &pc.facts()).fits.is_none());
}

#[test]
fn of_two_builds_of_a_version_the_one_for_this_pc_is_fetched() {
    let lib = |pc: &Pc, name: &str| put(&pc.dirs.system.join("usr/lib").join(name), "", false);
    for (there, n) in [("libssl.so.4", "four"), ("libssl.so.3", "three")] {
        let pc = Pc::new();
        lib(&pc, there);
        let v = "1.37.0-3";
        let trees = ["four", "three"].map(|n| {
            let d = pc.at(&format!("build/{n}"));
            put(&d.join("bin/aria2c"), &program(DOWNLOADS, v, n), true);
            d
        });
        let (p, made) = release(&Pc::sheet(DOWNLOADS, v), &trees, &pc.at("web"), "", 1).unwrap();
        assert_eq!(made.len(), 2);
        assert_ne!(made[0], made[1]);
        let mut l = add(None, DOWNLOADS, p, 1, false).unwrap();
        let r = &mut l.components.get_mut(DOWNLOADS).unwrap().releases[0];
        r.builds[0].system.libs = vec!["libssl.so.4".into()];
        r.builds[1].system.libs = vec!["libssl.so.3".into()];
        pc.publish_list(&l);
        let mut s = pc.start();
        pc.update(&mut s, DOWNLOADS);
        let f = pc.dirs.version(DOWNLOADS, v).join("tree/bin/aria2c");
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.contains(n), "{there}: {t}");
        assert_eq!(word(&pc, &pc.start(), DOWNLOADS), Word::Ready);
        // either of them is known when it comes with a package
        let pc2 = Pc::new();
        put(&pc2.dirs.libs[0].join("aria2c/aria2c"), &t, true);
        std::fs::write(
            pc2.at("shipped/components.json"),
            serde_json::to_vec(&l).unwrap(),
        )
        .unwrap();
        assert_eq!(
            pc2.start()
                .outside(k(DOWNLOADS))
                .unwrap()
                .version
                .as_deref(),
            Some(v)
        );
    }
    // none of them for this one
    let pc = Pc::new();
    lib(&pc, "libssl.so.5");
    pc.publish_with(DOWNLOADS, "1.37.0-3", |_| {});
    pc.list(|l| {
        let r = &mut l.components.get_mut(DOWNLOADS).unwrap().releases[0];
        r.builds[0].system.libs = vec!["libssl.so.4".into()];
    });
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let o = s.offer(k(DOWNLOADS), &pc.facts());
    assert!(o.fits.is_none());
    assert_eq!(o.not.unwrap().1, Unfit::System("libssl.so.4".into()));
}

/// One line in a terminal, and what it said.
fn line(pc: &Pc, s: &mut crate::store::Store, a: &[&str]) -> (Result<(), String>, String) {
    let a: Vec<String> = a.iter().map(|t| t.to_string()).collect();
    let mut said = vec![];
    let r = cli::run(&a, s, &pc.facts(), &pc.from(), "test", &mut |l| {
        said.push(l.to_string())
    });
    (r, said.join("\n"))
}

#[test]
fn several_parts_in_one_command_and_one_that_fails_stops_no_other() {
    let pc = Pc::new();
    pc.publish(RECORDER, NEW);
    pc.publish(PRESENTMON, "0.3.0");
    let mut s = pc.start();
    // nobody published SCSKiller
    let (r, _) = line(&pc, &mut s, &["install", RECORDER, SCSKILLER, PRESENTMON]);
    assert_eq!(r.unwrap_err(), "SCSKiller: No version of it was found.");
    assert_eq!(s.current(RECORDER).as_deref(), Some(NEW));
    assert_eq!(s.current(PRESENTMON).as_deref(), Some("0.3.0"));
    let (r, _) = line(&pc, &mut s, &["install", RECORDER, "something", PRESENTMON]);
    assert!(r.unwrap_err().contains("something"));
}

#[test]
fn the_add_on_goes_into_a_steam_that_runs_only_when_it_may_be_closed() {
    let pc = Pc::new();
    pc.steam(&[]);
    pc.publish(STEAM_ADDON, "0.3.0-1");
    pc.steam_runs();
    let mut s = pc.start();
    let (r, _) = line(&pc, &mut s, &["install", STEAM_ADDON]);
    r.unwrap();
    assert!(crate::steam::version(&crate::steam::place(&pc.dirs)).is_none());
    let (r, said) = line(&pc, &mut s, &["install", STEAM_ADDON, "--restart-steam"]);
    r.unwrap();
    assert!(said.contains("Steam starts again"), "{said}");
    assert!(crate::steam::version(&crate::steam::place(&pc.dirs)).is_some());
    assert!(crate::steam::enabled(&pc.dirs));
    // it is there: nobody closes Steam for nothing
    pc.steam_runs();
    let (_, said) = line(&pc, &mut s, &["install", STEAM_ADDON, "--restart-steam"]);
    assert!(!said.contains("Steam starts again"), "{said}");
}

#[test]
fn an_extension_that_missed_something_here_can_be_tried_again() {
    let pc = Pc::new();
    pc.publish_tree(PRESENTMON, "0.3.0", &{
        let d = pc.tree(PRESENTMON, "0.3.0");
        put(
            &d.join(k(PRESENTMON).program),
            &format!(
                "#!/bin/sh\n[ -e {0}/came ] && echo presentmon-linux 0.3.0\n",
                pc.at("").display()
            ),
            true,
        );
        d
    });
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    assert!(matches!(
        pc.get(&mut s, PRESENTMON, "0.3.0"),
        Err(Trouble::Unfit(_))
    ));
    let mut s = pc.start();
    let v = View::of(&s, k(PRESENTMON), &pc.facts());
    assert_eq!(v.report.word, Word::Missing);
    assert_eq!(v.failed.as_ref().unwrap().0, "0.3.0");
    let r = v.offer.fits.expect("it is still offered");
    // what it missed is installed
    std::fs::write(pc.at("came"), "").unwrap();
    pc.get(&mut s, PRESENTMON, &r.version).unwrap();
    let v = View::of(&pc.start(), k(PRESENTMON), &pc.facts());
    assert_eq!((v.report.word, v.failed), (Word::Ready, None));
}

#[test]
fn pictures_without_a_lutris_are_not_written_off() {
    let pc = Pc::new();
    pc.packs(PICTURES, "0.3.0-6");
    let mut s = pc.start();
    let e = pc.get(&mut s, PICTURES, "0.3.0-6").unwrap_err();
    assert!(words::trouble(&e).contains("Lutris has to be there first"));
    assert!(s.remembered(PICTURES).failed.is_empty());
}

fn bring(pc: &Pc, s: &mut Store) -> Vec<&'static str> {
    job::bring(s, &pc.facts(), &AtomicBool::new(false))
}

#[test]
fn lutris_comes_with_what_it_runs_on() {
    let pc = Pc::new();
    let needs = |s: &mut Sheet| _ = s.needs.parts.insert(LUTRIS_BASE.into(), "1.0.0-2".into());
    pc.packs_with(LUTRIS, "0.5.23-4", needs);
    // without it, or with an older one, nothing would start
    let mut s = pc.start();
    assert!(!job::bring_lutris(&mut s, &pc.facts()));
    pc.packs(LUTRIS_BASE, "1.0.0-1");
    let mut s = pc.start();
    assert!(!job::bring_lutris(&mut s, &pc.facts()));
    assert!(s.current(LUTRIS).is_none());
    pc.packs(LUTRIS_BASE, "1.0.0-2");
    let mut s = pc.start();
    assert!(job::bring_lutris(&mut s, &pc.facts()));
    assert_eq!(s.current(LUTRIS_BASE).as_deref(), Some("1.0.0-2"));
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
    // the one that has to go in first stands first
    let at = |id| KNOWN.iter().position(|k| k.id == id);
    assert!(at(LUTRIS_BASE) < at(LUTRIS));
}

#[test]
fn an_update_of_lutris_brings_what_it_needs_with_it() {
    let pc = Pc::new();
    let needs = |v: &'static str| {
        move |s: &mut Sheet| _ = s.needs.parts.insert(LUTRIS_BASE.into(), v.into())
    };
    pc.publish(LUTRIS_BASE, "1.0.0-1");
    pc.publish_with(LUTRIS, "0.5.23-4", needs("1.0.0-1"));
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    // one press for both
    pc.update(&mut s, LUTRIS);
    assert_eq!(s.current(LUTRIS_BASE).as_deref(), Some("1.0.0-1"));
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
    // a later one that gets on with the base there is leaves it alone
    pc.publish(LUTRIS_BASE, "1.0.0-2");
    pc.publish_with(LUTRIS, "0.5.23-5", needs("1.0.0-1"));
    pc.look(&mut s).unwrap();
    pc.update(&mut s, LUTRIS);
    assert_eq!(s.current(LUTRIS_BASE).as_deref(), Some("1.0.0-1"));
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-5"));
    // the way back is open, and the base stays
    assert_eq!(s.back(k(LUTRIS), &pc.facts()).as_deref(), Ok("0.5.23-4"));
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
    assert_eq!(s.current(LUTRIS_BASE).as_deref(), Some("1.0.0-1"));
    pc.get(&mut s, LUTRIS, "0.5.23-5").unwrap();
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-5"));
    // and one that needs a base nobody has is not offered
    pc.publish_with(LUTRIS, "0.5.23-6", needs("1.0.0-3"));
    pc.look(&mut s).unwrap();
    let o = s.offer(k(LUTRIS), &pc.facts());
    assert!(o.fits.is_none());
    assert_eq!(
        o.not.unwrap().1,
        Unfit::Part(LUTRIS_BASE.into(), "1.0.0-3".into())
    );
}

#[test]
fn a_new_foyer_puts_in_the_parts_it_brings_without_the_network() {
    let pc = Pc::new();
    pc.packs(PICTURES, "0.3.0-6");
    pc.packs(DOWNLOADS, "1.37.0-3");
    pc.packs(PRESENTMON, "0.3.0");
    pc.packs(CONTROLLERS, "0.85.0-5");
    pc.packs(RECORDER, "6.2.2-5");
    pc.packs(LUTRIS, "0.5.23-4");
    let mut s = pc.start();
    // our Lutris first, whatever the system has: nothing starts a game without it
    put(
        &pc.dirs.system.join("usr/bin/lutris"),
        "#!/bin/sh\necho lutris-0.5.30\n",
        true,
    );
    assert!(job::bring_lutris(&mut s, &pc.facts()));
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
    assert!(!job::bring_lutris(&mut s, &pc.facts()));
    // not an extension, and not the one that takes the password
    let mut rest = bring(&pc, &mut s);
    rest.sort();
    assert_eq!(rest, [DOWNLOADS, PICTURES, RECORDER]);
    assert_eq!(s.current(DOWNLOADS).as_deref(), Some("1.37.0-3"));
    assert_eq!(word(&pc, &s, DOWNLOADS), Word::Ready);
    // once
    let mut s = pc.start();
    assert!(bring(&pc, &mut s).is_empty());
    // the next Foyer has newer ones
    pc.packs(DOWNLOADS, "1.37.0-4");
    let mut s = pc.start();
    assert_eq!(bring(&pc, &mut s), [DOWNLOADS]);
    // and one that was fetched is newer than what the one after that brings
    pc.publish(DOWNLOADS, "1.38.0-1");
    pc.update(&mut s, DOWNLOADS);
    pc.packs(DOWNLOADS, "1.37.0-5");
    let mut s = pc.start();
    assert!(bring(&pc, &mut s).is_empty());
    assert_eq!(s.current(DOWNLOADS).as_deref(), Some("1.38.0-1"));
}

/// Our package of a Foyer before there were parts stays where it is, and the newer recorder of this one is used.
#[test]
fn a_recorder_of_an_older_foyer_is_replaced_without_the_network() {
    let mut pc = Pc::new();
    let lib = pc.dirs.system.join("usr/lib/lutris-console");
    pc.dirs.libs.push(lib.clone());
    let old = lib.join("gsr/gpu-screen-recorder");
    put(&old, &program(RECORDER, "6.2.2", "old"), true);
    let db = pc
        .dirs
        .system
        .join("var/lib/pacman/local/foyer-recorder-6.2.2-4");
    std::fs::create_dir_all(db).unwrap();
    pc.packs(RECORDER, "6.2.2-5");
    let mut s = pc.start();
    assert_eq!(s.used(k(RECORDER)).as_deref(), Some("6.2.2-4"));
    assert_eq!(bring(&pc, &mut s), [RECORDER]);
    let s = pc.start();
    assert_eq!(s.used(k(RECORDER)).as_deref(), Some("6.2.2-5"));
    assert!(old.is_file());
}

#[test]
fn what_somebody_chose_is_not_replaced_by_what_foyer_brings() {
    // a build of their own
    let pc = Pc::new();
    pc.packs(DOWNLOADS, "1.37.0-3");
    let own = pc.dirs.libs[0].join("aria2c/aria2c");
    put(&own, &program(DOWNLOADS, "1.37.0", "mine"), true);
    let mut s = pc.start();
    assert_eq!(word(&pc, &s, DOWNLOADS), Word::Own);
    assert!(bring(&pc, &mut s).is_empty());

    // the version before, after going back
    let pc = Pc::new();
    pc.packs(DOWNLOADS, "1.37.0-2");
    let mut s = pc.start();
    bring(&pc, &mut s);
    pc.packs(DOWNLOADS, "1.37.0-3");
    let mut s = pc.start();
    bring(&pc, &mut s);
    s.back(k(DOWNLOADS), &pc.facts()).unwrap();
    let mut s = pc.start();
    assert!(bring(&pc, &mut s).is_empty());
    assert_eq!(s.current(DOWNLOADS).as_deref(), Some("1.37.0-2"));

    // one that did not work here
    pc.packs(DOWNLOADS, "1.37.0-4");
    let mut s = pc.start();
    assert_eq!(bring(&pc, &mut s), [DOWNLOADS]);
    s.failed(k(DOWNLOADS), "no answer", true, &pc.facts());
    let mut s = pc.start();
    assert!(bring(&pc, &mut s).is_empty());
}

#[test]
fn foyer_goes_and_takes_all_of_its_parts_along() {
    let pc = Pc::new();
    pc.steam(&["something"]);
    pc.publish(RECORDER, NEW);
    pc.publish(PRESENTMON, "0.3.0");
    pc.publish(STEAM_ADDON, "0.3.0-1");
    pc.publish(STEAMINPUT, "0.1.1-1");
    let mut s = pc.start();
    for id in [RECORDER, PRESENTMON, STEAM_ADDON, STEAMINPUT] {
        pc.update(&mut s, id);
    }
    let layer = (pc.dirs.data).join("vulkan/implicit_layer.d/VkLayer_presentmon.json");
    let timer = pc.dirs.config.join("systemd/user/steaminput-shim.timer");
    assert!(layer.is_file() && timer.is_file() && crate::steam::enabled(&pc.dirs));
    let (r, said) = line(&pc, &mut s, &["leave"]);
    r.unwrap();
    assert!(!layer.exists() && !timer.exists(), "{said}");
    assert!(!crate::steam::enabled(&pc.dirs));
    assert!(!crate::steam::place(&pc.dirs).exists());
    assert!(!pc.dirs.root().exists());
}

#[test]
fn a_part_that_cannot_undo_its_work_stays_until_it_can() {
    let pc = Pc::new();
    pc.steam(&[]);
    pc.publish(PRESENTMON, "0.3.0");
    pc.publish(STEAM_ADDON, "0.3.0-1");
    let mut s = pc.start();
    pc.update(&mut s, PRESENTMON);
    pc.update(&mut s, STEAM_ADDON);
    pc.steam_runs();
    // and a game holds on to the other one's file
    pc.publish(STEAMINPUT, "0.1.1-1");
    pc.update(&mut s, STEAMINPUT);
    let shim = pc.dirs.part(STEAMINPUT);
    let shim = shim.join("current/tree/bin/steaminput-shim");
    let beside = |end: &str| std::path::PathBuf::from(format!("{}.{end}", shim.display()));
    put(&beside("game"), "", false);
    put(&beside("busy"), "", false);
    let (r, said) = line(&pc, &mut s, &["leave"]);
    assert_eq!(r.unwrap_err(), "Still here: Steam Input fix, Steam add-on.");
    assert!(said.contains("Close your games, then try again."), "{said}");
    assert!(said.contains("Close it, then try again."), "{said}");
    assert!(crate::steam::enabled(&pc.dirs));
    // whole, so that it can be tried again; the others are gone
    let mut s = pc.start();
    assert_eq!(s.current(STEAM_ADDON).as_deref(), Some("0.3.0-1"));
    assert!(s.current(PRESENTMON).is_none());
    std::fs::remove_dir_all(pc.dirs.system.join("proc/77")).unwrap();
    std::fs::remove_file(beside("busy")).unwrap();
    let (r, _) = line(&pc, &mut s, &["leave"]);
    r.unwrap();
    assert!(!pc.dirs.root().exists() && !crate::steam::enabled(&pc.dirs));
}

#[test]
fn the_rescue_uses_what_came_with_foyer_and_deletes_nothing() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.ships(DOWNLOADS, "1.37.0-3", "ours");
    pc.publish(RECORDER, NEW);
    pc.publish(PRESENTMON, "0.3.0");
    let mut s = pc.start();
    pc.update(&mut s, RECORDER);
    pc.update(&mut s, PRESENTMON);
    let mut said = vec![];
    let mut run = |s: &mut crate::store::Store, a: &[&str]| {
        let a: Vec<String> = a.iter().map(|t| t.to_string()).collect();
        said.clear();
        let r = cli::run(&a, s, &pc.facts(), &pc.from(), "test", &mut |l| {
            said.push(l.to_string())
        });
        r.map(|()| said.join("\n"))
    };
    assert_eq!(
        run(&mut s, &["reset"]).unwrap(),
        "recorder: the one that came with Foyer is used now"
    );
    let mut s = pc.start();
    assert_eq!(pc.runs(&s, RECORDER).unwrap(), "6.2.2");
    assert_eq!(s.installed(RECORDER), [NEW]);
    assert_eq!(s.current(PRESENTMON).as_deref(), Some("0.3.0"));
    assert_eq!(run(&mut s, &["update"]).unwrap(), "Nothing newer.");
    // the command line does what the pages do
    assert!(
        run(&mut s, &["install", RECORDER, NEW])
            .unwrap()
            .contains("is used now")
    );
    assert_eq!(
        run(&mut s, &["back", RECORDER]).unwrap(),
        "recorder 6.2.2-4 is used now"
    );
    assert!(
        run(&mut s, &["install", RECORDER])
            .unwrap()
            .contains("is used now")
    );
    let file = pc
        .dirs
        .version(RECORDER, NEW)
        .join("tree/bin/gpu-screen-recorder");
    put(&file, "something else", true);
    assert!(run(&mut s, &["check", RECORDER]).is_err());
    assert!(
        run(&mut s, &["install", RECORDER])
            .unwrap()
            .contains("is used now")
    );
    run(&mut s, &["check", RECORDER]).unwrap();
    assert!(run(&mut s, &["remove", RECORDER]).is_err());
    run(&mut s, &["remove", PRESENTMON]).unwrap();
    assert!(
        run(&mut s, &["list"])
            .unwrap()
            .contains("Not installed  new: 0.3.0")
    );
    for id in [NXE, LUMEN, IRIS] {
        pc.ships_theme(id, "1.0.0");
    }
    // a part of Foyer that is missing is a fault, an extension is not
    let e = run(&mut s, &["check"]).unwrap_err();
    assert_eq!(e, "7 not in order");
    pc.service("0.85.0-4");
    for (id, v) in [
        (LUTRIS_BASE, "1.0.0-1"),
        (LUTRIS, "0.5.23-4"),
        (PICTURES, "0.3.0-6"),
        (STEAMINPUT, "0.1.1-1"),
        (MPV, "0.42.0-1"),
        (YT_DLP, "2026.12.12-1"),
    ] {
        pc.publish(id, v);
        run(&mut s, &["install", id]).unwrap();
    }
    assert!(run(&mut s, &["check"]).is_ok());
    assert!(run(&mut s, &["install", "moon"]).unwrap_err().contains(
        "There are: recorder, downloads, lutris-base, lutris, pictures, controllers, steaminput, mpv, yt-dlp"
    ));
    assert!(run(&mut s, &["dance"]).is_err());
}

#[test]
fn the_text_for_a_bug_report_names_no_folder_of_the_user() {
    let pc = Pc::new();
    let f = pc.dirs.libs[0].join("gsr/gpu-screen-recorder");
    put(&f, "#!/bin/sh\nexit 3\n", true);
    put(
        &pc.dirs.system.join("etc/os-release"),
        "PRETTY_NAME=\"Test Linux\"\n",
        false,
    );
    let mut s = pc.start();
    s.refuse(
        k(RECORDER),
        "7",
        &format!("{}/x is gone", pc.dirs.home.display()),
    )
    .unwrap();
    let t = details::text(&s, &pc.facts(), "AppImage");
    assert!(t.starts_with("Foyer 0.3.0 (AppImage)\nRecorder: "), "{t}");
    assert!(
        t.contains("System: Test Linux") && t.contains("~/x is gone"),
        "{t}"
    );
    assert!(!t.contains(pc.dirs.home.to_str().unwrap()), "{t}");
}

#[test]
fn two_programs_at_once_do_not_disturb_each_other() {
    let pc = Pc::new();
    pc.ship(OLD);
    pc.publish(RECORDER, NEW);
    pc.publish(PRESENTMON, "0.3.0");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    std::thread::scope(|t| {
        for (id, v) in [(RECORDER, NEW), (PRESENTMON, "0.3.0"), (RECORDER, NEW)] {
            let pc = &pc;
            t.spawn(move || {
                let mut s = crate::store::Store::open(pc.dirs.clone(), &[pc.public]);
                // two that fetch the same one: one of them may lose, but not break it
                let _ = pc.get(&mut s, id, v);
            });
        }
    });
    let s = pc.start();
    assert_eq!(word(&pc, &s, RECORDER), Word::Ready);
    assert_eq!(word(&pc, &s, PRESENTMON), Word::Ready);
    assert_eq!(
        (s.used(k(RECORDER)), s.used(k(PRESENTMON))),
        (Some(NEW.into()), Some("0.3.0".into()))
    );
}

#[test]
fn scskiller_leaves_the_games_first_and_takes_its_entries_with_it() {
    let pc = Pc::new();
    pc.publish(SCSKILLER, "1.4.10-1");
    let mut s = pc.start();
    pc.update(&mut s, SCSKILLER);
    assert!(pc.runs(&s, SCSKILLER).is_some());
    // it writes itself into the menu, with the full path of this version
    let program = |v: &str| {
        pc.dirs
            .version(SCSKILLER, v)
            .join("tree/bin/SCSKiller-x86_64.AppImage")
    };
    let menu = pc
        .dirs
        .data
        .join("applications/com.BlueHeisenberg.SCSKiller.desktop");
    let entry = |at: &std::path::Path| {
        format!(
            "Exec=\"{0}\"\nTryExec={0}\nX-SCSKiller-AppImage=true\n",
            at.display()
        )
    };
    put(&menu, &entry(&program("1.4.10-1")), false);
    // one of the user's own of that name is none of our business
    let other = pc
        .dirs
        .config
        .join("autostart/com.BlueHeisenberg.SCSKiller.desktop");
    put(&other, "Exec=mine\nTryExec=/mine\n", false);
    pc.publish(SCSKILLER, "1.4.10-2");
    let mut s = pc.start();
    pc.update(&mut s, SCSKILLER);
    assert_eq!(
        std::fs::read_to_string(&menu).unwrap(),
        entry(&program("1.4.10-2"))
    );
    s.back(k(SCSKILLER), &pc.facts()).unwrap();
    assert_eq!(
        std::fs::read_to_string(&menu).unwrap(),
        entry(&program("1.4.10-1"))
    );
    // a game holds its recorder: nothing is removed
    let busy = program("1.4.10-1").with_extension("AppImage.busy");
    put(&busy, "", false);
    assert!(
        crate::job::remove(&mut s, k(SCSKILLER))
            .unwrap_err()
            .contains("Close your games")
    );
    assert!(pc.runs(&s, SCSKILLER).is_some() && menu.exists());
    std::fs::remove_file(&busy).unwrap();
    let asked =
        std::fs::read_to_string(program("1.4.10-1").with_extension("AppImage.asked")).unwrap();
    assert_eq!(asked, "record remove-all\n");
    crate::job::remove(&mut s, k(SCSKILLER)).unwrap();
    assert!(!pc.dirs.part(SCSKILLER).exists() && !menu.exists());
    assert!(other.exists());
}

#[test]
fn the_scskiller_that_the_setup_put_there_is_taken_over_and_can_be_removed() {
    let pc = Pc::new();
    let at = pc.dirs.home.join(crate::outside::SETUP);
    put(&at, &program(SCSKILLER, "1.4.10-1", "1.4.10-1"), true);
    // nobody has told us of it yet: it works all the same
    assert_eq!(word(&pc, &pc.start(), SCSKILLER), Word::Own);
    pc.publish(SCSKILLER, "1.4.10-1");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    assert_eq!(word(&pc, &s, SCSKILLER), Word::Ready);
    let v = crate::page::View::of(&s, k(SCSKILLER), &pc.facts());
    assert!(v.goes);
    // an update goes beside it, and Foyer uses that one
    pc.publish(SCSKILLER, "1.4.10-2");
    pc.update(&mut s, SCSKILLER);
    assert_eq!(s.current(SCSKILLER).unwrap(), "1.4.10-2");
    crate::job::remove(&mut s, k(SCSKILLER)).unwrap();
    assert!(!at.exists());
    assert_eq!(word(&pc, &pc.start(), SCSKILLER), Word::Missing);
    // a build of the user's own stays, and what it does in the games too
    put(&at, &program(SCSKILLER, "1.4.10-1", "mine"), true);
    pc.update(&mut s, SCSKILLER);
    s.prefer(k(SCSKILLER), true, &pc.facts()).unwrap();
    crate::job::remove(&mut s, k(SCSKILLER)).unwrap();
    assert!(at.exists() && !at.with_extension("AppImage.asked").exists());
    assert_eq!(word(&pc, &pc.start(), SCSKILLER), Word::Own);
}

#[test]
fn a_scskiller_without_our_changes_is_told_apart_and_one_without_fuse_is_not_offered() {
    let pc = Pc::new();
    put(
        &pc.dirs.home.join("Applications/SCSKiller-1.5.0.AppImage"),
        "#!/bin/sh\necho 1.5.0\n",
        true,
    );
    assert_eq!(word(&pc, &pc.start(), SCSKILLER), Word::Other);
    pc.publish_with(SCSKILLER, "1.4.10-1", |s| {
        s.system.programs = vec!["fusermount3|fusermount".into()]
    });
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let o = s.offer(k(SCSKILLER), &pc.facts());
    let why = o.not.map(|(r, w)| crate::words::unfit(&r.version, &w));
    assert_eq!(
        why.unwrap(),
        "Version 1.4.10-1 needs the system package fuse3 on this PC."
    );
    put(&pc.dirs.system.join("usr/bin/fusermount"), "", true);
    assert!(s.offer(k(SCSKILLER), &pc.facts()).fits.is_some());
}

#[test]
fn an_older_ludusavi_gets_its_settings_back_when_it_cannot_read_those_of_the_newer_one() {
    let pc = Pc::new();
    let config = pc.dirs.config.join("ludusavi/config.yaml");
    put(&config, "of the first\n", false);
    pc.publish(LUDUSAVI, "0.32.2-1");
    let mut s = pc.start();
    pc.update(&mut s, LUDUSAVI);
    let menu = pc
        .dirs
        .data
        .join("applications/org.lutrisconsole.Ludusavi.desktop");
    let entry = std::fs::read_to_string(&menu).unwrap();
    let now = pc
        .dirs
        .part(LUDUSAVI)
        .join("current/tree/bin/ludusavi-smartsync");
    assert!(
        entry.contains(&format!("Exec=\"{}\" gui\n", now.display())),
        "{entry}"
    );
    pc.publish(LUDUSAVI, "0.33.0-1");
    pc.update(&mut s, LUDUSAVI);
    // the entry goes through the link and needs no change
    assert_eq!(std::fs::read_to_string(&menu).unwrap(), entry);
    // the pretend program looks beside itself for what it is given to read
    let beside = |v: &str| {
        pc.dirs
            .version(LUDUSAVI, v)
            .join("tree/bin/ludusavi-smartsync.config")
    };
    put(
        &config,
        "changed by the second, which both can read\n",
        false,
    );
    put(&beside("0.32.2-1"), "fine\n", false);
    s.back(k(LUDUSAVI), &pc.facts()).unwrap();
    assert!(
        std::fs::read_to_string(&config)
            .unwrap()
            .starts_with("changed by the second")
    );
    s.back(k(LUDUSAVI), &pc.facts()).unwrap_err();
    pc.get(&mut s, LUDUSAVI, "0.33.0-1").unwrap();
    put(&config, "only the second can read this\n", false);
    put(&beside("0.32.2-1"), "newer than 0.32.2\n", false);
    s.back(k(LUDUSAVI), &pc.facts()).unwrap();
    assert!(
        std::fs::read_to_string(&config)
            .unwrap()
            .starts_with("changed by the second")
    );
    let aside = config.with_extension("yaml.of-a-newer-version");
    assert_eq!(
        std::fs::read_to_string(aside).unwrap(),
        "only the second can read this\n"
    );
    job::remove(&mut s, k(LUDUSAVI)).unwrap();
    assert!(!menu.exists() && config.exists());
}

#[test]
fn the_normal_ludusavi_serves_until_ours_is_there() {
    let pc = Pc::new();
    put(
        &pc.dirs.system.join("usr/bin/ludusavi"),
        "#!/bin/sh\necho ludusavi 0.31.0\n",
        true,
    );
    assert_eq!(word(&pc, &pc.start(), LUDUSAVI), Word::Spare);
    pc.publish(LUDUSAVI, "0.32.2-1");
    let mut s = pc.start();
    pc.update(&mut s, LUDUSAVI);
    assert_eq!(word(&pc, &pc.start(), LUDUSAVI), Word::Ready);
    // the entry of a user's own in the menu is not touched
    job::remove(&mut s, k(LUDUSAVI)).unwrap();
    assert_eq!(word(&pc, &pc.start(), LUDUSAVI), Word::Spare);
    let menu = pc
        .dirs
        .data
        .join("applications/org.lutrisconsole.Ludusavi.desktop");
    put(&menu, "[Desktop Entry]\nExec=mine\n", false);
    pc.update(&mut s, LUDUSAVI);
    job::remove(&mut s, k(LUDUSAVI)).unwrap();
    assert!(
        std::fs::read_to_string(&menu)
            .unwrap()
            .contains("Exec=mine")
    );
}

#[test]
fn lutris_of_the_system_serves_until_ours_is_there_and_never_takes_its_place() {
    let pc = Pc::new();
    let there = pc.dirs.system.join("usr/bin/lutris");
    put(&there, "#!/bin/sh\necho lutris-0.5.19\n", true);
    let r = check(&pc.start(), k(LUTRIS), &pc.facts());
    assert_eq!(
        (r.word, r.version.as_deref()),
        (Word::Spare, Some("0.5.19"))
    );
    // our package: pacman says which version it is
    std::fs::create_dir_all(
        pc.dirs
            .system
            .join("var/lib/pacman/local/foyer-lutris-0.5.23-3"),
    )
    .unwrap();
    put(&there, "#!/bin/sh\necho lutris-0.5.23\n", true);
    let r = check(&pc.start(), k(LUTRIS), &pc.facts());
    assert_eq!(
        (r.word, r.version.as_deref()),
        (Word::Ready, Some("0.5.23-3"))
    );
    // ours stands beside it, with a library of its own
    let mut s = pc.start();
    pc.publish(LUTRIS, "0.5.23-4");
    pc.update(&mut s, LUTRIS);
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
    let own = pc.dirs.data.join(lco_base::parts::OWN_LUTRIS);
    put(&own.join("pga.db"), "library", false);
    put(&pc.dirs.data.join("lutris/pga.db"), "another", false);
    // the system gets a newer one: ours stays
    put(&there, "#!/bin/sh\necho lutris-0.5.30\n", true);
    let mut s = pc.start();
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
    // there is no way back to that of the system, only to one of ours, and its library is kept
    assert!(s.back(k(LUTRIS), &pc.facts()).is_err());
    pc.publish(LUTRIS, "0.5.24-1");
    pc.update(&mut s, LUTRIS);
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.24-1"));
    assert_eq!(word(&pc, &s, LUTRIS), Word::Ready);
    let kept = pc.dirs.part(LUTRIS).join("settings/0.5.23-4");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "library");
    assert_eq!(s.back(k(LUTRIS), &pc.facts()).unwrap(), "0.5.23-4");
    assert_eq!(s.current(LUTRIS).as_deref(), Some("0.5.23-4"));
}

#[test]
fn a_starter_of_the_picture_program_hides_no_lutris_and_one_of_the_users_own_counts() {
    let mut pc = Pc::new();
    pc.dirs.path.insert(0, pc.dirs.home.join(".local/bin"));
    put(
        &pc.dirs.system.join("usr/bin/lutris"),
        "#!/bin/sh\necho lutris-0.5.23\n",
        true,
    );
    let own = pc.dirs.home.join(".local/bin/lutris");
    let starter = |of: &Path| {
        format!(
            "#!/bin/sh\nMOD_LAUNCHER='{}/bin/lutris-steamgrid'\necho lutris-0.5.23\n",
            of.display()
        )
    };
    // the one of our package
    let package = pc.dirs.system.join("usr/lib/lutris-steamgrid");
    put(&own, &starter(&package), true);
    assert_eq!(word(&pc, &pc.start(), LUTRIS), Word::Spare);
    // somebody builds the picture program, and Lutris with it
    let mine = pc.at("mine");
    put(&own, &starter(&mine), true);
    put(
        &mine.join("bin/lutris-steamgrid-heroes"),
        &program(PICTURES, "0.3.0", ""),
        true,
    );
    put(
        &mine.join("lutris_steamgrid/__init__.py"),
        &pictures("0.3.0"),
        false,
    );
    assert_eq!(word(&pc, &pc.start(), LUTRIS), Word::Own);
    assert_eq!(word(&pc, &pc.start(), PICTURES), Word::Own);
    // nothing takes the place of the pictures unasked. Our Lutris takes nobody's: it has its own library
    for (id, v) in [(LUTRIS, "0.5.24-1"), (PICTURES, "0.4.0-1")] {
        pc.publish(id, v);
        let mut s = pc.start();
        pc.look(&mut s).unwrap();
        pc.get(&mut s, id, v).unwrap();
        assert_eq!(s.current(id).is_some(), id == LUTRIS);
        s.prefer(k(id), true, &pc.facts()).unwrap();
        assert_eq!(s.current(id).as_deref(), Some(v));
    }
}

#[test]
fn a_lutris_whose_helper_uses_another_one_is_not_taken() {
    let pc = Pc::new();
    let mut s = pc.start();
    let tree = pc.tree(LUTRIS, "0.5.24-1");
    put(
        &tree.join("helper/lco_lutris_helper.py"),
        "print('LCO1 {\"ok\": true, \"lutris_from\": \"/usr/lib/lutris/lutris\"}')\n",
        true,
    );
    pc.publish_tree(LUTRIS, "0.5.24-1", &tree);
    pc.look(&mut s).unwrap();
    let e = pc.get(&mut s, LUTRIS, "0.5.24-1").unwrap_err();
    assert_eq!(
        e,
        Trouble::Unfit("its helper uses the Lutris in /usr/lib/lutris/lutris".into())
    );
    assert_eq!(s.current(LUTRIS), None);
    assert_eq!(s.remembered(LUTRIS).failed.len(), 1);
}

// ------------------------------------------------------------------ the controller service, which runs as root

const IP: &str = "0.85.0-4";
const IP_NEW: &str = "0.86.1-1";

fn drop_in(pc: &Pc) -> std::path::PathBuf {
    let d = &pc.dirs.system;
    d.join("etc/systemd/system/inputplumber.service.d/zz-foyer-part.conf")
}

#[test]
fn the_controller_service_is_exchanged_beside_the_package_and_comes_back() {
    let pc = Pc::new();
    pc.service(IP);
    let package = pc.files(&pc.dirs.system.join("usr"));
    let r = check(&pc.start(), k(CONTROLLERS), &pc.facts());
    assert_eq!((r.word, r.version.as_deref()), (Word::Ready, Some(IP)));
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    pc.update(&mut s, CONTROLLERS);
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Ready);
    assert_eq!(
        (s.current(CONTROLLERS).as_deref(), pc.answers()),
        (Some(IP_NEW), "0.86.1".into())
    );
    let t = std::fs::read_to_string(drop_in(&pc)).unwrap();
    assert!(t.contains(&format!(
        "ExecStart=\nExecStart=/usr/local/lib/foyer-parts/controllers/{IP_NEW}/bin/inputplumber\n"
    )));
    assert!(
        t.contains(&format!("controllers/{IP_NEW}/share:")) && t.contains("Restart=on-failure")
    );
    // it answered, so there is no trial
    assert_eq!(s.remembered(CONTROLLERS).worked.as_deref(), Some(IP_NEW));
    // nothing of the package was touched
    let now = pc.files(&pc.dirs.system.join("usr"));
    assert!(package.iter().all(|(p, t)| now.get(p) == Some(t)));
    // the next start changes nothing, and asks nobody
    let mut s = pc.start();
    assert_eq!(s.current(CONTROLLERS).as_deref(), Some(IP_NEW));
    assert_eq!(s.back(k(CONTROLLERS), &pc.facts()).unwrap(), IP);
    assert_eq!(
        (s.current(CONTROLLERS), pc.answers()),
        (None, "0.85.0".into())
    );
    assert!(!drop_in(&pc).exists() && !pc.dirs.system.join("usr/local/lib/foyer-parts").exists());
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Ready);
}

#[test]
fn a_controller_service_that_does_not_answer_leaves_the_one_before() {
    let pc = Pc::new();
    pc.service(IP);
    pc.publish(CONTROLLERS, "0.85.1-1");
    let mut s = pc.start();
    pc.update(&mut s, CONTROLLERS);
    std::fs::write(pc.dirs.system.join("bad"), "0.86.1\n").unwrap();
    pc.publish(CONTROLLERS, IP_NEW);
    pc.look(&mut s).unwrap();
    let e = pc.get(&mut s, CONTROLLERS, IP_NEW).unwrap_err();
    assert!(
        matches!(&e, Trouble::Unused(t) if t.contains("did not answer")),
        "{e:?}"
    );
    assert_eq!(
        (s.current(CONTROLLERS).as_deref(), pc.answers()),
        (Some("0.85.1-1"), "0.85.1".into())
    );
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Ready);
    // it is not offered again
    assert!(s.offer(k(CONTROLLERS), &pc.facts()).fits.is_none());
}

#[test]
fn without_the_password_nothing_changes_and_nobody_is_asked_at_the_start() {
    let pc = Pc::new();
    pc.service(IP);
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    s.ask = false;
    pc.look(&mut s).unwrap();
    let asked = || std::fs::read_to_string(pc.dirs.system.join("asked")).unwrap_or_default();
    // (here the store does not even try, as at the start)
    pc.get(&mut s, CONTROLLERS, IP_NEW).unwrap();
    assert_eq!((s.current(CONTROLLERS), asked()), (None, String::new()));
    let s = pc.start();
    assert_eq!((s.current(CONTROLLERS), asked()), (None, String::new()));
}

#[test]
fn a_service_that_keeps_ending_was_taken_back_by_systemd_and_foyer_remembers_it() {
    let pc = Pc::new();
    pc.service(IP);
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    pc.update(&mut s, CONTROLLERS);
    // what foyer-controllers-back.service does
    std::fs::remove_file(drop_in(&pc)).unwrap();
    let at = pc
        .dirs
        .system
        .join("usr/local/lib/foyer-parts/controllers/failed");
    std::fs::write(at, format!("{IP_NEW}\n")).unwrap();
    let mut s = pc.start();
    assert_eq!(s.current(CONTROLLERS), None);
    pc.look(&mut s).unwrap();
    assert!(s.offer(k(CONTROLLERS), &pc.facts()).fits.is_none());
    assert_eq!(s.remembered(CONTROLLERS).failed[0].version, IP_NEW);
}

#[test]
fn a_changed_file_never_reaches_the_folder_of_root() {
    let pc = Pc::new();
    pc.service(IP);
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    s.ask = false;
    pc.look(&mut s).unwrap();
    pc.get(&mut s, CONTROLLERS, IP_NEW).unwrap();
    let tree = pc.dirs.version(CONTROLLERS, IP_NEW).join("tree");
    let none = |s: &str| {
        let e = crate::root::switch(&pc.dirs, Some(IP_NEW)).unwrap_err();
        assert!(e.contains(s), "{e}");
        assert!(!drop_in(&pc).exists() && !crate::root::path(&pc.dirs, IP_NEW).exists());
    };
    // one file more
    put(&tree.join("share/more"), "x", false);
    none("a file too many");
    std::fs::remove_file(tree.join("share/more")).unwrap();
    // a link
    std::os::unix::fs::symlink("/etc/shadow", tree.join("share/link")).unwrap();
    none("something else than files");
    std::fs::remove_file(tree.join("share/link")).unwrap();
    put(
        &tree.join("bin/inputplumber"),
        "#!/bin/sh\necho evil\n",
        true,
    );
    none("a file was changed");
}

/// The files of the system that the service could touch.
fn etc(pc: &Pc) -> Vec<(String, String)> {
    let top = &pc.dirs.system;
    let mut l: Vec<(String, String)> = ["etc", "usr"]
        .iter()
        .flat_map(|d| pc.files(&top.join(d)))
        .map(|(p, t)| {
            (
                p.to_string_lossy().into_owned(),
                String::from_utf8_lossy(&t).into_owned(),
            )
        })
        .collect();
    l.sort();
    l
}

#[test]
fn on_a_system_without_our_package_the_service_brings_its_own_files_and_takes_them_out_again() {
    let pc = Pc::new();
    pc.systemd();
    // a file of the user's in the place of one of ours, and a polkit that reads its actions in /usr/share only
    let rules = pc.dirs.system.join("etc/udev/rules.d/60-pads.rules");
    put(&rules, "mine\n", false);
    std::fs::create_dir_all(pc.dirs.system.join("usr/share/polkit-1/actions")).unwrap();
    let pkaction = pc.dirs.system.join("usr/bin/pkaction");
    put(&pkaction, "#!/bin/sh\necho pkaction version 124\n", true);
    let before = etc(&pc);
    pc.publish(CONTROLLERS, "0.86.0-1");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Missing);
    pc.get(&mut s, CONTROLLERS, "0.86.0-1").unwrap();
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Ready);
    let on = || pc.dirs.system.join("enabled").exists();
    assert_eq!((pc.answers(), on()), ("0.86.0".into(), true));
    let text = |p: &str| std::fs::read_to_string(pc.dirs.system.join(p)).unwrap_or_default();
    assert_eq!(text("etc/udev/rules.d/60-pads.rules"), "# 0.86.0-1\n");
    for d in ["etc", "usr/share"] {
        let t = text(&format!("{d}/polkit-1/actions/ip.policy"));
        assert_eq!(t, "<!-- 0.86.0-1 -->\n", "{d}");
    }
    // the next version brings its own, and what only this one had goes
    pc.publish(CONTROLLERS, IP_NEW);
    pc.update(&mut s, CONTROLLERS);
    assert_eq!(pc.answers(), "0.86.1");
    let hwdb = |v: &str| text(&format!("etc/udev/hwdb.d/{v}.hwdb"));
    assert_eq!(
        (hwdb("0.86.0-1"), hwdb(IP_NEW)),
        (String::new(), "only here\n".into())
    );
    // one that does not answer leaves the files of the one before
    std::fs::write(pc.dirs.system.join("bad"), "0.87.0\n").unwrap();
    pc.publish(CONTROLLERS, "0.87.0-1");
    pc.look(&mut s).unwrap();
    pc.get(&mut s, CONTROLLERS, "0.87.0-1").unwrap_err();
    assert_eq!(pc.answers(), "0.86.1");
    assert_eq!(
        (hwdb("0.87.0-1"), hwdb(IP_NEW)),
        (String::new(), "only here\n".into())
    );
    assert_eq!(
        text("etc/udev/rules.d/60-pads.rules"),
        format!("# {IP_NEW}\n")
    );
    // and out again: everything is as it was, and it does not run
    crate::job::remove(&mut s, k(CONTROLLERS)).unwrap();
    assert_eq!(etc(&pc), before);
    assert!(!on() && !pc.dirs.system.join("answers").exists());
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Missing);
}

#[test]
fn a_service_that_does_not_answer_the_first_time_leaves_nothing_behind() {
    let pc = Pc::new();
    pc.systemd();
    let before = etc(&pc);
    std::fs::write(pc.dirs.system.join("bad"), "0.86.1\n").unwrap();
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    let e = pc.get(&mut s, CONTROLLERS, IP_NEW).unwrap_err();
    assert!(
        matches!(&e, Trouble::Unused(t) if t.contains("did not answer")),
        "{e:?}"
    );
    assert_eq!(etc(&pc), before);
    assert_eq!(s.current(CONTROLLERS), None);
}

#[test]
fn ours_stands_before_the_service_of_the_distribution_until_it_is_taken_out() {
    let pc = Pc::new();
    pc.service(IP);
    std::fs::remove_dir(
        pc.dirs
            .system
            .join(format!("var/lib/pacman/local/foyer-inputplumber-{IP}")),
    )
    .unwrap();
    put(&pc.dirs.system.join("enabled"), "", false);
    let before = etc(&pc);
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    // it is there for who asks, and no news by itself
    let v = crate::page::View::of(&s, k(CONTROLLERS), &pc.facts());
    assert_eq!(v.report.word, Word::Spare);
    assert!(v.newer().is_none() && v.offer.fits.is_some());
    pc.get(&mut s, CONTROLLERS, IP_NEW).unwrap();
    assert_eq!(
        (word(&pc, &s, CONTROLLERS), pc.answers()),
        (Word::Ready, "0.86.1".into())
    );
    // Foyer is gone already: the file it left does it
    let by_hand = pc.dirs.system.join("usr/local/lib/foyer-parts/remove");
    let t = std::fs::read_to_string(by_hand).unwrap();
    let first = "set -- '' '' '' \"${1:-all}\" ''";
    assert!(t.starts_with("#!/bin/sh\n") && t.contains(first));
    let t = t.replace(
        first,
        &format!("set -- '{}' '' '' all ''", pc.dirs.system.display()),
    );
    let done = std::process::Command::new("sh").arg("-c").arg(t).status();
    assert!(done.unwrap().success());
    assert_eq!(etc(&pc), before);
    assert!(pc.dirs.system.join("enabled").exists());
    assert_eq!(pc.answers(), "0.85.0");
}

#[test]
fn the_recorders_helper_gets_its_right_from_root_and_goes_with_the_rest() {
    let pc = Pc::new();
    let before = etc(&pc);
    pc.publish(RECORDER, NEW);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    pc.get(&mut s, RECORDER, NEW).unwrap();
    let link = pc
        .dirs
        .version(RECORDER, NEW)
        .join("tree/bin/gsr-kms-server");
    let at = "usr/local/lib/foyer-parts/recorder/bin/gsr-kms-server";
    // without the program that gives the right there is no helper
    let e = crate::root::helper(&pc.dirs, NEW).unwrap_err();
    assert!(
        e.contains("setcap") && !crate::root::has_helper(&pc.dirs),
        "{e}"
    );
    assert_eq!(etc(&pc).len(), before.len());
    let setcap = pc.dirs.system.join("usr/sbin/setcap");
    let said = pc.dirs.system.join("said");
    put(
        &setcap,
        &format!("#!/bin/sh\necho \"$1\" >{}\n", said.display()),
        true,
    );
    let before = etc(&pc);
    // one that was changed does not reach root's folder
    let file = pc
        .dirs
        .version(RECORDER, NEW)
        .join("tree/system/gsr-kms-server");
    let right = std::fs::read_to_string(&file).unwrap();
    put(&file, "evil", true);
    let e = crate::root::helper(&pc.dirs, NEW).unwrap_err();
    assert!(
        e.contains("a file was changed") && !crate::root::has_helper(&pc.dirs),
        "{e}"
    );
    put(&file, &right, true);
    crate::root::helper(&pc.dirs, NEW).unwrap();
    assert_eq!(
        std::fs::read_to_string(&said).unwrap(),
        "cap_sys_admin+ep\n"
    );
    let s = pc.start();
    assert_eq!(std::fs::read_link(&link).unwrap(), pc.dirs.system.join(at));
    assert_eq!(pc.facts().kms, Some(6));
    assert_eq!(s.current(RECORDER).as_deref(), Some(NEW));
    let conf = pc
        .dirs
        .system
        .join("etc/modprobe.d/foyer-recorder-nvidia.conf");
    assert!(conf.is_file());
    crate::root::away(&pc.dirs).unwrap();
    assert_eq!(etc(&pc), before);
}

#[test]
fn an_older_version_of_the_service_needs_our_package_and_the_users_own_is_left_alone() {
    const IP_NEW: &str = "0.85.0-5";
    let pc = Pc::new();
    pc.publish(CONTROLLERS, IP_NEW);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    // none at all
    let o = s.offer(k(CONTROLLERS), &pc.facts());
    assert!(
        o.fits.is_none()
            && matches!(o.not.unwrap().1, Unfit::System(t) if t.contains("Foyer Setup"))
    );
    // the normal one of the distribution
    pc.service(IP);
    std::fs::remove_dir(
        pc.dirs
            .system
            .join(format!("var/lib/pacman/local/foyer-inputplumber-{IP}")),
    )
    .unwrap();
    assert_eq!(word(&pc, &s, CONTROLLERS), Word::Spare);
    assert!(s.offer(k(CONTROLLERS), &pc.facts()).fits.is_none());
    // one the user builds, which a file of their own tells systemd to start
    pc.service(IP);
    let own = pc.dirs.system.join("usr/local/bin/inputplumber-mine");
    put(&own, &program(CONTROLLERS, "0.85.0", "mine"), true);
    put(
        &pc.dirs
            .system
            .join("etc/systemd/system/inputplumber.service.d/mine.conf"),
        "[Service]\nExecStart=\nExecStart=/usr/local/bin/inputplumber-mine\n",
        false,
    );
    let r = check(&s, k(CONTROLLERS), &pc.facts());
    assert_eq!((r.word, r.path), (Word::Own, Some(own)));
}

#[test]
fn a_newer_package_of_the_controller_service_takes_its_place_again() {
    let pc = Pc::new();
    pc.service(IP);
    pc.publish(CONTROLLERS, "0.85.0-5");
    let mut s = pc.start();
    pc.update(&mut s, CONTROLLERS);
    // what the package does when it is installed (foyer-inputplumber.install)
    std::fs::remove_file(drop_in(&pc)).unwrap();
    std::fs::remove_dir(
        pc.dirs
            .system
            .join(format!("var/lib/pacman/local/foyer-inputplumber-{IP}")),
    )
    .unwrap();
    pc.service("0.85.0-6");
    let s = pc.start();
    assert_eq!(s.current(CONTROLLERS), None);
    assert_eq!(s.used(k(CONTROLLERS)).as_deref(), Some("0.85.0-6"));
}

// ------------------------------------------------------------------ the Steam Input fix, which a timer of the user's runs

#[test]
fn the_timer_of_the_steam_input_fix_leads_to_the_version_in_use() {
    let pc = Pc::new();
    let there = pc.dirs.system.join("usr/bin/steaminput-shim");
    put(&there, &program(STEAMINPUT, "0.1.1", "package"), true);
    std::fs::create_dir_all(
        pc.dirs
            .system
            .join("var/lib/pacman/local/foyer-steaminput-0.1.1-1"),
    )
    .unwrap();
    pc.publish(STEAMINPUT, "0.1.2-1");
    let mut s = pc.start();
    pc.update(&mut s, STEAMINPUT);
    assert_eq!(word(&pc, &s, STEAMINPUT), Word::Ready);
    let units = pc.dirs.config.join("systemd/user");
    let service = units.join("steaminput-shim.service");
    let t = std::fs::read_to_string(&service).unwrap();
    let program = pc
        .dirs
        .part(STEAMINPUT)
        .join("current/tree/bin/steaminput-shim");
    assert!(
        t.contains(&format!("ExecStart=\"{}\" apply", program.display())),
        "{t}"
    );
    assert!(units.join("steaminput-shim.timer").is_file());
    // back to the package: its own files count again
    s.back(k(STEAMINPUT), &pc.facts()).unwrap();
    assert!(!service.exists() && !units.join("steaminput-shim.timer").exists());
    // one that the user wrote stays theirs
    put(&service, "[Service]\nExecStart=/mine\n", false);
    pc.publish(STEAMINPUT, "0.1.3-1");
    pc.update(&mut s, STEAMINPUT);
    assert_eq!(
        std::fs::read_to_string(&service).unwrap(),
        "[Service]\nExecStart=/mine\n"
    );
}

// ------------------------------------------------------------------ the add-on in Steam, of which there is one

const AD: &str = "0.3.0-1";
const AD_NEW: &str = "0.4.0-1";

/// What Foyer Setup of Foyer 0.2 put into Steam.
fn by_the_setup(pc: &Pc, version: &str) {
    let at = crate::steam::place(&pc.dirs);
    let from = pc.tree(STEAM_ADDON, version).join("plugin");
    for (p, t) in pc.files(&from) {
        put(
            &at.join(p.strip_prefix(&from).unwrap()),
            std::str::from_utf8(&t).unwrap(),
            false,
        );
    }
}

#[test]
fn the_steam_addon_is_put_in_switched_on_and_taken_out_again() {
    let pc = Pc::new();
    pc.publish(STEAM_ADDON, AD);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    // no Steam, no Millennium: there is nothing to install, and it says what is missing
    let not = |s: &Store| match s.offer(k(STEAM_ADDON), &pc.facts()) {
        Offer {
            fits: None,
            not: Some((_, Unfit::System(t))),
            ..
        } => t,
        o => panic!("{o:?}"),
    };
    assert!(not(&s).contains("Millennium"));
    pc.steam(&["other", "global_launch_options"]);
    pc.update(&mut s, STEAM_ADDON);
    assert_eq!(pc.in_steam().as_deref(), Some(AD));
    assert_eq!(word(&pc, &s, STEAM_ADDON), Word::Ready);
    // what else is in Millennium's settings stays, but for the one that does the same work
    let at = pc.dirs.config.join("millennium/config.json");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    assert_eq!(
        v["plugins"]["enabledPlugins"],
        serde_json::json!(["other", "lutris-console"])
    );
    assert_eq!(v["general"], serde_json::json!({"z": 1, "a": 2}));
    job::remove(&mut s, k(STEAM_ADDON)).unwrap();
    assert_eq!(
        (pc.in_steam(), word(&pc, &s, STEAM_ADDON)),
        (None, Word::Missing)
    );
    assert!(!crate::steam::place(&pc.dirs).exists() && !pc.dirs.part(STEAM_ADDON).exists());
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    assert_eq!(v["plugins"]["enabledPlugins"], serde_json::json!(["other"]));
}

#[test]
fn while_steam_runs_its_addon_stays_and_the_new_one_waits() {
    let pc = Pc::new();
    pc.steam(&[]);
    pc.publish(STEAM_ADDON, AD);
    let mut s = pc.start();
    pc.steam_runs();
    pc.update(&mut s, STEAM_ADDON);
    let later = Word::Later(crate::steam::RUNS.into());
    assert_eq!(
        (pc.in_steam(), word(&pc, &s, STEAM_ADDON)),
        (None, later.clone())
    );
    // Foyer closes Steam when it is asked to
    assert!(crate::steam::close(&pc.dirs).unwrap());
    s.catch_up();
    assert_eq!(
        (pc.in_steam().as_deref(), word(&pc, &s, STEAM_ADDON)),
        (Some(AD), Word::Ready)
    );
    // an update: the one before goes on until then
    pc.steam_runs();
    pc.publish(STEAM_ADDON, AD_NEW);
    pc.update(&mut s, STEAM_ADDON);
    assert_eq!(
        (pc.in_steam().as_deref(), word(&pc, &s, STEAM_ADDON)),
        (Some(AD), later)
    );
    // it cannot be taken away under Steam, and says why
    let e = job::remove(&mut s, k(STEAM_ADDON)).unwrap_err();
    assert!(e.contains("Steam is running"), "{e}");
    assert_eq!(pc.in_steam().as_deref(), Some(AD));
    // Steam ended by itself, and Foyer starts
    std::fs::remove_dir_all(pc.dirs.system.join("proc/77")).unwrap();
    let mut s = pc.start();
    assert_eq!(
        (pc.in_steam().as_deref(), word(&pc, &s, STEAM_ADDON)),
        (Some(AD_NEW), Word::Ready)
    );
    // and back
    s.back(k(STEAM_ADDON), &pc.facts()).unwrap();
    assert_eq!(pc.in_steam().as_deref(), Some(AD));
}

#[test]
fn under_a_game_steam_is_not_closed() {
    let pc = Pc::new();
    pc.steam(&[]);
    pc.steam_runs();
    put(
        &pc.dirs.system.join("proc/78/cmdline"),
        "/home/x/.steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=1\0",
        false,
    );
    assert!(crate::steam::close(&pc.dirs).unwrap_err().contains("game"));
    assert!(crate::steam::runs(&pc.dirs));
}

#[test]
fn the_addon_that_foyer_setup_put_in_is_taken_over_and_comes_back() {
    let pc = Pc::new();
    pc.steam(&["lutris-console"]);
    by_the_setup(&pc, "0.2.0-1");
    pc.publish(STEAM_ADDON, "0.2.0-1");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    // nothing has to be fetched for it
    let r = check(&s, k(STEAM_ADDON), &pc.facts());
    assert_eq!(
        (r.word, r.version.as_deref(), r.origin),
        (Word::Ready, Some("0.2.0-1"), Some(Origin::Foyer))
    );
    pc.publish(STEAM_ADDON, AD);
    pc.update(&mut s, STEAM_ADDON);
    assert_eq!(pc.in_steam().as_deref(), Some(AD));
    assert_eq!(
        s.before(k(STEAM_ADDON), &pc.facts()).as_deref(),
        Some("0.2.0-1")
    );
    s.back(k(STEAM_ADDON), &pc.facts()).unwrap();
    assert_eq!(
        (pc.in_steam().as_deref(), s.current(STEAM_ADDON)),
        (Some("0.2.0-1"), None)
    );
    // the other way: a Foyer that brings a newer one puts it over ours
    let mut s = pc.start();
    pc.publish(STEAM_ADDON, "0.3.1-1");
    pc.update(&mut s, STEAM_ADDON);
    by_the_setup(&pc, AD_NEW);
    let s = pc.start();
    assert_eq!(
        (pc.in_steam().as_deref(), s.current(STEAM_ADDON)),
        (Some(AD_NEW), None)
    );
    // all of it goes with a removal
    let mut s = pc.start();
    job::remove(&mut s, k(STEAM_ADDON)).unwrap();
    assert!(!crate::steam::place(&pc.dirs).exists());
}

#[test]
fn an_addon_that_was_switched_off_in_millennium_is_left_off_until_somebody_asks() {
    let pc = Pc::new();
    pc.steam(&[]);
    pc.publish(STEAM_ADDON, AD);
    let mut s = pc.start();
    pc.update(&mut s, STEAM_ADDON);
    pc.steam(&["other"]);
    let mut s2 = pc.start();
    assert!(matches!(word(&pc, &s2, STEAM_ADDON), Word::Broken(t) if t.contains("switched off")));
    let v = View::of(&s2, k(STEAM_ADDON), &pc.facts());
    let l = crate::page::rows(k(STEAM_ADDON), &v, crate::page::Busy::No);
    assert_eq!(
        (l[0].label.as_str(), &l[0].act),
        ("Switch it on again", &crate::page::Do::Get(AD.into()))
    );
    // a newer one that comes by itself does not switch it on
    pc.publish(STEAM_ADDON, AD_NEW);
    pc.update(&mut s2, STEAM_ADDON);
    assert_eq!(pc.in_steam(), None);
    // the press of that row does
    pc.get(&mut s2, STEAM_ADDON, AD_NEW).unwrap();
    assert_eq!(
        (pc.in_steam().as_deref(), word(&pc, &s2, STEAM_ADDON)),
        (Some(AD_NEW), Word::Ready)
    );
}

#[test]
fn an_addon_somebody_builds_and_one_that_owes_steam_something() {
    let pc = Pc::new();
    pc.steam(&["lutris-console"]);
    by_the_setup(&pc, AD);
    put(
        &crate::steam::place(&pc.dirs).join(".millennium/Dist/index.js"),
        "// mine: ShowEula ShowLaunchOption",
        false,
    );
    pc.publish(STEAM_ADDON, AD);
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    assert_eq!(word(&pc, &s, STEAM_ADDON), Word::Own);
    // published ones, and options of a game that it has still to put back
    by_the_setup(&pc, AD);
    let owes = pc
        .dirs
        .state
        .join("lutris-console/steam-plugin/originals.json");
    put(&owes, r#"{"apps":{"620":{"original":"-novid"}}}"#, false);
    let e = job::remove(&mut s, k(STEAM_ADDON)).unwrap_err();
    assert!(e.contains("launch options"), "{e}");
    assert_eq!(pc.in_steam().as_deref(), Some(AD));
    put(&owes, r#"{"apps":{}}"#, false);
    job::remove(&mut s, k(STEAM_ADDON)).unwrap();
}

// ---- the themes

/// A theme that came with Foyer is exchanged on its own, and the newer of the two is used, whoever brings it.
#[test]
fn a_theme_is_updated_and_a_later_foyer_brings_a_newer_one() {
    let pc = Pc::new();
    for id in [NXE, LUMEN, IRIS] {
        pc.ships_theme(id, "1.0.0");
    }
    let mut s = pc.start();
    let f = pc.facts();
    let (lumen, nxe) = (k(LUMEN), k(NXE));
    assert_eq!(s.used(lumen).as_deref(), Some("1.0.0"));
    let r = check(&s, lumen, &f);
    assert_eq!((&r.word, r.origin), (&Word::Ready, Some(Origin::Foyer)));
    pc.publish(LUMEN, "1.0.1");
    assert_eq!(pc.update(&mut s, LUMEN), "1.0.1");
    assert_eq!(check(&s, lumen, &f).word, Word::Ready);
    let at = pc.dirs.part(LUMEN).join("current/tree/lumen/theme.toml");
    assert_eq!(theme::read(&at).unwrap().version, "1.0.1");
    // the others are what they were
    assert_eq!(
        (s.used(nxe).as_deref(), s.current(NXE)),
        (Some("1.0.0"), None)
    );
    // it cannot be taken away, and the way back is the one that came with Foyer
    assert!(s.remove(lumen).is_err());
    assert_eq!(s.back(lumen, &f).unwrap(), "1.0.0");
    assert_eq!(s.current(LUMEN), None);
    pc.get(&mut s, LUMEN, "1.0.1").unwrap();
    assert_eq!(s.current(LUMEN).as_deref(), Some("1.0.1"));
    // an update of Foyer that brings an older one, then one that brings a newer one
    pc.ships_theme(LUMEN, "1.0.1");
    assert_eq!(pc.start().used(lumen).as_deref(), Some("1.0.1"));
    pc.ships_theme(LUMEN, "1.0.2");
    let s = pc.start();
    assert_eq!(
        (s.used(lumen).as_deref(), s.current(LUMEN)),
        (Some("1.0.2"), None)
    );
}

/// A theme for a later Theme API is not offered; one that does not compile is not used, and not offered again.
#[test]
fn a_theme_that_does_not_fit_or_compile_is_not_used() {
    let pc = Pc::new();
    pc.ships_theme(IRIS, "1.0.0");
    let mut s = pc.start();
    let (iris, f) = (k(IRIS), pc.facts());
    let later = format!("theme 1.{}", crate::parts::THEME_API.1 + 1);
    pc.publish_with(IRIS, "1.2.0", |s| s.needs.api = later.clone());
    pc.look(&mut s).unwrap();
    let o = s.offer(iris, &f);
    assert_eq!(o.fits, None);
    assert_eq!(o.not.unwrap().1, Unfit::Api(later));
    // the checker of the themes, which finds a fault
    let checker = pc.dirs.path[0].join("lco-theme");
    put(
        &checker,
        "#!/bin/sh\n[ \"$1\" = check ] && ! grep -q '1.1.0' \"$2/theme.slint\"\n",
        true,
    );
    pc.publish(IRIS, "1.1.0");
    pc.look(&mut s).unwrap();
    assert!(matches!(
        pc.get(&mut s, IRIS, "1.1.0"),
        Err(Trouble::Unfit(_))
    ));
    assert_eq!(s.used(iris).as_deref(), Some("1.0.0"));
    assert_eq!(s.offer(iris, &f).fits, None);
    pc.publish(IRIS, "1.1.1");
    assert_eq!(pc.update(&mut s, IRIS), "1.1.1");
}

/// It compiled, but the console does not come up with it: the one before is used at once.
#[test]
fn a_theme_that_does_not_start_goes_back() {
    let pc = Pc::new();
    pc.ships_theme(NXE, "1.0.0");
    let mut s = pc.start();
    s.worked(k(NXE));
    pc.publish(NXE, "1.0.1");
    pc.update(&mut s, NXE);
    let c = s
        .failed(k(NXE), "no component Scene", true, &pc.facts())
        .unwrap();
    assert_eq!(
        (c.from.as_deref(), c.to.as_deref()),
        (Some("1.0.1"), Some("1.0.0"))
    );
    assert_eq!(pc.start().used(k(NXE)).as_deref(), Some("1.0.0"));
}

/// Not whole, or another theme under its name.
#[test]
fn a_theme_is_the_right_one() {
    let pc = Pc::new();
    let whole = |id: &str, version: &str| {
        let at = pc.tree(id, version).join(k(id).program);
        move |want: &str| theme::whole(k(want), &at, Some("1.0.0"))
    };
    assert_eq!(whole(NXE, "1.0.0")(NXE).as_deref(), Ok("1.0.0"));
    assert!(whole(LUMEN, "1.0.0")(IRIS).is_err());
    assert!(whole(LUMEN, "1.0.1")(LUMEN).is_err());
    let lumen = whole(LUMEN, "1.0.0");
    std::fs::remove_file(pc.at("build/lumen-1.0.0/lumen/theme.slint")).unwrap();
    assert_eq!(lumen(LUMEN), Err("theme.slint is missing".into()));
}

// ---- the web browser

/// It is files that Foyer reads: new ones are used from the next start of the browser on, and the built-in ones are always there.
#[test]
fn the_browser_files_are_updated_and_the_built_in_ones_stay() {
    let pc = Pc::new();
    let mut s = pc.start();
    let (k, f) = (k(BROWSER), pc.facts());
    let r = check(&s, k, &f);
    assert_eq!((&r.word, r.origin), (&Word::Ready, Some(Origin::Foyer)));
    assert_eq!(r.version.as_deref(), Some("1.0.0"));
    // another address, and one more file in the add-on
    let tree = pc.tree(BROWSER, "1.0.1");
    let sheet = tree.join(k.program);
    let text = std::fs::read_to_string(&sheet).unwrap();
    put(
        &sheet,
        &text.replace("youtube.com/tv", "youtube.com/tv2"),
        false,
    );
    put(&tree.join("browser/ext/more.js"), "// more", false);
    pc.publish_tree(BROWSER, "1.0.1", &tree);
    assert_eq!(pc.update(&mut s, BROWSER), "1.0.1");
    let used = pc.dirs.part(BROWSER).join("current/tree/browser");
    let set = lco_web::Set::read(&used).unwrap();
    assert_eq!(set.page("youtube").url, "https://www.youtube.com/tv2");
    assert_eq!(set.addon.len(), 4);
    assert_eq!(check(&s, k, &f).word, Word::Ready);
    // one that this Foyer cannot read is not taken
    let tree = pc.tree(BROWSER, "1.0.2");
    std::fs::remove_file(tree.join("browser/ext/page.js")).unwrap();
    pc.publish_tree(BROWSER, "1.0.2", &tree);
    pc.look(&mut s).unwrap();
    let e = pc.get(&mut s, BROWSER, "1.0.2").unwrap_err();
    assert!(
        matches!(&e, Trouble::Unfit(t) if t.contains("page.js")),
        "{e:?}"
    );
    assert_eq!(s.used(k).as_deref(), Some("1.0.1"));
    // its helper says nothing, twice: back to what is built in
    assert!(s.remove(k).is_err());
    s.worked(k);
    assert_eq!(s.back(k, &f).unwrap(), "1.0.0");
    assert_eq!(check(&s, k, &f).version.as_deref(), Some("1.0.0"));
}

// ---- the game details

/// Its program has to greet as the version it says it is, and speak what this Foyer knows; what is built in is always there.
#[test]
fn the_game_details_are_updated_and_the_built_in_ones_stay() {
    let pc = Pc::new();
    let mut s = pc.start();
    let (k, f) = (k(DETAILS), pc.facts());
    let r = check(&s, k, &f);
    assert_eq!((&r.word, r.origin), (&Word::Ready, Some(Origin::Foyer)));
    assert_eq!(r.version.as_deref(), Some("1.1.0"));
    pc.publish(DETAILS, "9.0.1");
    assert_eq!(pc.update(&mut s, DETAILS), "9.0.1");
    assert_eq!(check(&s, k, &f).word, Word::Ready);
    // a sheet with something this Foyer does not know, a program that is another version, and one that does not greet
    let sheet = |t: &std::path::Path| t.join(lco_details::SHEET);
    let program = |t: &std::path::Path| t.join(k.program);
    let no = |s: &mut Store, v: &str, says: &str, spoil: &dyn Fn(&std::path::Path)| {
        let tree = pc.tree(DETAILS, v);
        spoil(&tree);
        pc.publish_tree(DETAILS, v, &tree);
        pc.look(s).unwrap();
        let e = pc.get(s, DETAILS, v).unwrap_err();
        assert!(matches!(&e, Trouble::Unfit(t) if t.contains(says)), "{e:?}");
        assert_eq!(s.used(k).as_deref(), Some("9.0.1"));
    };
    let change = |p: std::path::PathBuf, a: &str, b: &str| {
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains(a));
        let run = p.ends_with(k.program);
        put(&p, &t.replace(a, b), run);
    };
    no(&mut s, "9.0.2", "allowed:epic", &|t| {
        change(sheet(t), "allowed:xbox", "allowed:epic")
    });
    no(&mut s, "9.0.3", "instead of 9.0.3", &|t| {
        change(program(t), "9.0.3", "9.0.2")
    });
    no(&mut s, "9.0.4", "ended at once", &|t| {
        put(&program(t), "#!/bin/sh\nexit 1\n", true)
    });
    // it cannot do its work: back to what is built in
    s.worked(k);
    assert_eq!(s.back(k, &f).unwrap(), "1.1.0");
    assert_eq!(check(&s, k, &f).version.as_deref(), Some("1.1.0"));
}

// ---- Spotify

/// It was a piece of Foyer once: whoever had Foyer has it, and on a new PC it waits until it is wanted. It lies there in both cases.
#[test]
fn spotify_stays_with_those_who_had_it_and_is_offered_to_the_others() {
    let k = k(SPOTIFY);
    let view = |pc: &Pc| View::of(&pc.start(), k, &pc.facts());
    let first = |pc: &Pc| {
        let v = view(pc);
        let r = crate::page::rows(k, &v, crate::page::Busy::No);
        (v.report.word.clone(), r[0].act.clone(), v.goes)
    };
    let brought = |pc: &Pc| {
        let f = pc.dirs.libs[0].join(lco_spotify::BESIDE);
        put(&f, &program(SPOTIFY, "1.0.0", "brought"), true);
        f
    };
    use crate::page::Do;
    // somebody who had Foyer before
    let old = Pc::new();
    let data = |pc: &Pc| pc.dirs.data.join("lutris-console");
    let start = |pc: &Pc| {
        let had = had_foyer(&data(pc));
        put(&data(pc).join("app.lock"), "", false);
        pc.start().settle_on(had);
    };
    put(&data(&old).join("app.lock"), "", false);
    let f = brought(&old);
    start(&old);
    assert_eq!(first(&old), (Word::Ready, Do::Nothing, true));
    assert_eq!(crate::store::program(&old.dirs, k), Some(f.clone()));
    // it is updated, and is taken away: then it is off, also at later starts
    old.publish(SPOTIFY, "1.0.1");
    let mut s = old.start();
    assert_eq!(old.update(&mut s, SPOTIFY), "1.0.1");
    let ours = crate::store::program(&old.dirs, k).unwrap();
    assert!(ours.starts_with(old.dirs.part(SPOTIFY)));
    job::remove(&mut s, k).unwrap();
    start(&old);
    assert_eq!(first(&old), (Word::Missing, Do::Aside, false));
    assert_eq!(crate::store::program(&old.dirs, k), None);
    assert!(f.is_file() && !old.dirs.part(SPOTIFY).exists());

    // a new PC: Foyer has no files there yet when it is asked first, and has some later
    let new = Pc::new();
    brought(&new);
    // (its setup was there first, and is no sign of it)
    put(&data(&new).join("setup.json"), "{}", false);
    start(&new);
    start(&new);
    assert_eq!(first(&new), (Word::Missing, Do::Aside, false));
    assert!(view(&new).newer().is_none());
    // it is installed without a network, and the next version comes as with the others
    let mut s = new.start();
    s.take_aside(k, &new.facts()).unwrap();
    assert_eq!(first(&new), (Word::Ready, Do::Nothing, true));
    new.publish(SPOTIFY, "1.0.1");
    assert_eq!(new.update(&mut s, SPOTIFY), "1.0.1");
    // the one that came along is the way back
    assert_eq!(s.back(k, &new.facts()).unwrap(), "1.0.0");
    assert_eq!(first(&new).0, Word::Ready);
    // a later Foyer brings a newer one than was fetched: that one is used
    assert_eq!(s.outside(k).unwrap().origin, Origin::Foyer);
}

/// Without the copy that comes along (an image that was made without it) it is fetched like the others.
#[test]
fn spotify_is_fetched_where_none_came_along() {
    let pc = Pc::new();
    pc.start().settle_on(false);
    pc.publish(SPOTIFY, "1.0.1");
    let mut s = pc.start();
    pc.look(&mut s).unwrap();
    assert!(s.aside(k(SPOTIFY)).is_none());
    pc.get(&mut s, SPOTIFY, "1.0.1").unwrap();
    assert_eq!(word(&pc, &pc.start(), SPOTIFY), Word::Ready);
    // one that speaks something this Foyer does not know is not taken
    let tree = pc.tree(SPOTIFY, "1.0.2");
    let p = tree.join(k(SPOTIFY).program);
    let t = std::fs::read_to_string(&p).unwrap();
    put(&p, &t.replace("\"1.0\"", "\"2.0\""), true);
    pc.publish_tree(SPOTIFY, "1.0.2", &tree);
    pc.look(&mut s).unwrap();
    let e = pc.get(&mut s, SPOTIFY, "1.0.2").unwrap_err();
    assert!(
        matches!(&e, Trouble::Unfit(t) if t.contains("interface 2.0")),
        "{e:?}"
    );
    assert_eq!(s.used(k(SPOTIFY)).as_deref(), Some("1.0.1"));
}
