//! `lco-theme new <id> [--extends <theme>]`: a small, valid scaffold of an API theme (manifest, an
//! entry file in the shape of the `_golden-api*` themes, README). Since 2026-12-19 no theme ships
//! with a screen set to extend, so a new theme stands on its own and on the library `lco/`;
//! `--extends` names an existing theme (a built-in or one in the target folder) and is an error
//! when that theme is not there. Themes read the console through the Theme API (`@lco/api.slint`)
//! and draw what it gives them; see docs/themes/guide.md.

use crate::vocab;
use anyhow::{Result, bail};
use std::path::Path;

pub fn is_valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    (2..=41).contains(&b.len())
        && !id.contains("--")
        && !id.ends_with('-')
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn title(id: &str) -> String {
    id.split('-')
        .filter(|p| !p.is_empty())
        .map(|p| p[..1].to_uppercase() + &p[1..])
        .collect::<Vec<_>>()
        .join(" ")
}

/// The entry file: the shape of the golden themes, a `Theme` window that takes the focus and goes
/// back on Escape. Draw the console in it from the globals of `@lco/api.slint`.
pub fn theme_slint(id: &str) -> String {
    format!(
        "// {name}: a Foyer theme (Theme API 1.x). Draw the console from the globals of\n\
         // @lco/api.slint (Library, Nav, Forms, ...); read docs/themes/guide.md.\n\
         import {{ Nav }} from \"@lco/api.slint\";\n\
         export * from \"@lco/api.slint\";\n\
         \n\
         export component Theme inherits Window {{\n\
         \x20   in property <string> theme-name: \"{name}\";\n\
         \x20   public function lco-focus() {{ scope.focus(); }}\n\
         \x20   public function lco-clear-focus() {{ scope.clear-focus(); }}\n\
         \x20   scope := FocusScope {{\n\
         \x20       key-pressed(e) => {{\n\
         \x20           if e.text == Key.Escape {{\n\
         \x20               if Nav.layer != \"none\" {{ Nav.close-layer(); }} else {{ Nav.back(); }}\n\
         \x20               return accept;\n\
         \x20           }}\n\
         \x20           return reject;\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n",
        name = title(id)
    )
}

/// Create `<parent>/<id>/`. Fails if it exists, if `id` is a built-in theme, or if `extends` names a
/// theme that is not there (a built-in beside `lib_dir`, or a folder of `parent`).
pub fn write_new(
    parent: &Path,
    id: &str,
    extends: Option<&str>,
    lib_dir: &Path,
) -> Result<std::path::PathBuf> {
    if !is_valid_id(id) {
        bail!(
            "'{id}' is not a valid theme id (2 to 41 characters: a-z, 0-9, single dashes, not at the end; starts with a letter)"
        );
    }
    // lib_dir is `<builtin>/lco`: a built-in theme id cannot be created
    if lib_dir
        .parent()
        .is_some_and(|b| b.join(id).join("theme.toml").is_file())
    {
        bail!("'{id}' is the id of a built-in theme; pick another id");
    }
    // `extends` is written into the manifest: it must be a valid id of a theme that exists
    if let Some(e) = extends {
        let there = is_valid_id(e)
            && (parent.join(e).join("theme.toml").is_file()
                || lib_dir
                    .parent()
                    .is_some_and(|b| b.join(e).join("theme.toml").is_file()));
        if !there {
            bail!(
                "cannot extend '{e}': there is no such theme (none ships with the console any more); leave out --extends for a theme of your own"
            );
        }
    }
    let dir = parent.join(id);
    if dir.exists() {
        bail!("{} already exists", dir.display());
    }
    std::fs::create_dir_all(&dir)?;
    let res = write_files(&dir, id, extends);
    if res.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    res.map(|_| dir)
}

fn write_files(dir: &Path, id: &str, extends: Option<&str>) -> Result<()> {
    let ext = extends
        .map(|e| format!("extends = \"{e}\"\n"))
        .unwrap_or_default();
    std::fs::write(
        dir.join("theme.toml"),
        format!(
            "id = \"{id}\"\nname = \"{}\"\nversion = \"0.1.0\"\napi = \"1.{}\"\nentry = \"theme.slint\"\n{ext}summary = \"\"\nlicense = \"\"\n\n[screens]\nimplemented = []\n",
            title(id),
            vocab::API_MINOR
        ),
    )?;
    std::fs::write(dir.join("theme.slint"), theme_slint(id))?;
    std::fs::write(
        dir.join("README.md"),
        format!(
            "# {}\n\nA Foyer theme.\n\n- `theme.toml`: manifest (docs/themes/theme.schema.json)\n- `theme.slint`: entry, exports the `Theme` component\n\nCheck it with `lco-theme check .`.\n",
            title(id)
        ),
    )?;
    Ok(())
}
