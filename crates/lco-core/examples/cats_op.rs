//! A test driver for `tests/integration-core/cats-restore.sh` (spec 10.1 `it_cats_restore_cli`): the
//! console's own category writer ([`lco_core::categories::Writer`]) on a fixture, so the script can make the
//! state that `lutris-console cats restore` then repairs.
//!
//!   cats_op add <category> <game id>...   adds the games to the category (made by name when missing)
//!   cats_op delete <category>             deletes the category; prints `snapshot <path>` and the members
//!
//! The Lutris folder is `LCO_LUTRIS_DATA_DIR`. It writes only in test mode (`LCO_TEST_MODE=1` or the
//! sandbox) under a `.lco-fixture` marker: the policy is `lco_core::policy::resolve_cli`, so anything else
//! is `Off` and the driver exits 1 before it opens the database.

use lco_core::categories::{CatRef, Writer};
use lco_core::paths::{ENV_DATA_DIR, LutrisPaths};
use lco_core::policy::{self, WritePolicy};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let test_mode = policy::is_test_mode(&[], lco_desktop::fakes_required());
    let var = std::env::var_os(ENV_DATA_DIR).map(PathBuf::from);
    let Some(root) = var.clone() else {
        eprintln!("cats_op: {ENV_DATA_DIR} is not set");
        return ExitCode::from(1);
    };
    let pol = policy::resolve_cli(
        test_mode,
        &root,
        var.as_deref(),
        policy::passwd_home().as_deref(),
        false,
    );
    if !matches!(pol, WritePolicy::Fixture(_)) {
        eprintln!("cats_op: not a test run on a fixture: {pol:?}");
        return ExitCode::from(1);
    }
    let paths = LutrisPaths::for_data_dir(&root);
    let writer = Writer::new(paths.clone(), pol.backup_dir(), pol);
    let find = |name: &str| -> Option<CatRef> {
        let (id, exact) = writer
            .pga_categories()
            .ok()?
            .into_iter()
            .find(|(_, n)| n == name)?;
        Some(CatRef {
            name: name.to_string(),
            lutris_id: Some(id),
            lutris_name: Some(exact),
        })
    };
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["add", name, ids @ ..] if !ids.is_empty() => {
            for id in ids.iter() {
                let Ok(id) = id.parse::<i64>() else {
                    eprintln!("cats_op: {id} is not a game id");
                    return ExitCode::from(2);
                };
                let cat = find(name).unwrap_or_else(|| CatRef::new(*name));
                match writer.add_game(id, &cat) {
                    Ok(a) => println!("added {id} to {} (id {})", a.lutris_name, a.lutris_id),
                    Err(e) => {
                        eprintln!("cats_op: add {id}: {e}");
                        return ExitCode::from(1);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        ["delete", name] => {
            let Some(cat) = find(name) else {
                eprintln!("cats_op: no category {name:?}");
                return ExitCode::from(1);
            };
            match writer.delete(&cat) {
                Ok(d) => {
                    if let Some(s) = &d.snapshot {
                        println!("snapshot {}", s.display());
                    }
                    let m: Vec<String> = d.members.iter().map(i64::to_string).collect();
                    println!("members {}", m.join(" "));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("cats_op: delete: {e}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: cats_op add <category> <game id>... | delete <category>");
            ExitCode::from(2)
        }
    }
}
