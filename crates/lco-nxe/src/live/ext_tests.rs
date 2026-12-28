//! The Extensions tile (Theme API 1.47): what it says and where it leads.
//! SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::captures::tests::rig_on;
use slint::Model;

fn installed(dir: &std::path::Path, id: &str) {
    std::fs::create_dir_all(dir.join(id)).unwrap();
    std::fs::write(dir.join(id).join("extension.toml"), "").unwrap();
}

fn info(id: &str) -> ExtInfo {
    ExtInfo {
        id: id.into(),
        name: id.into(),
        version: "1".into(),
        summary: String::new(),
        author: String::new(),
        kinds: vec![],
        origin: "bundled".into(),
        bundled: true,
        sandboxed: true,
        dir: PathBuf::new(),
        status: lco_ext::host::ExtStatus::NeedsConsent,
        enabled: false,
        running: false,
        backoff_s: None,
        failures: 0,
        last_error: String::new(),
        needs_setup: vec![],
        incompatible: None,
        diagnostics: vec![],
        warnings: vec![],
        capabilities: vec![],
        log_tail: vec![],
    }
}

#[test]
fn an_extension_is_counted_once_and_only_with_its_file() {
    let tmp = tempfile::tempdir().unwrap();
    let p = HostPaths::under(tmp.path());
    assert_eq!(installed_count(&p), 0, "no folder at all");
    installed(&p.bundled[0], "a.shipped");
    assert_eq!(installed_count(&p), 1);
    // the user's copy of a shipped one takes its place
    installed(&p.user, "a.shipped");
    installed(&p.user, "b.mine");
    std::fs::create_dir_all(p.user.join("c.empty")).unwrap();
    installed(&p.user, ".staging");
    assert_eq!(installed_count(&p), 2);
}

#[test]
fn the_system_row_has_the_tile_and_it_opens_the_page() {
    let r = rig_on("_golden-api146");
    let live = &r.live;
    // the row of NXE's own theme.toml
    let tile = || -> Value {
        let Value::Model(rows) = live.get("Channels", "list") else {
            panic!("no rows");
        };
        let row = rows
            .iter()
            .find(|c| text(&field(c, "id")) == "system")
            .expect("the System row");
        let Value::Model(items) = field(&row, "items") else {
            panic!("no items");
        };
        items
            .iter()
            .find(|i| text(&field(i, "id")) == "page:extensions")
            .expect("the Extensions tile")
    };
    live.channels();
    let word = |k: &str| text(&field(&tile(), k));
    assert_eq!(word("kind"), "page");
    assert_eq!(word("label"), "Extensions");
    assert_eq!(word("sign"), "extensions");
    // a trial run knows no folders
    assert_eq!(word("detail"), "None installed");

    // what the host lists is what the tile says next
    live.ext_done(Done {
        seq: 1,
        step: Step::Nothing,
        infos: vec![info("a.shipped")],
        rows: vec![],
        view: None,
        open: false,
    });
    assert_eq!(word("detail"), "1 installed");

    live.activate("page:extensions");
    assert_eq!(live.top().route, "extensions");
}
