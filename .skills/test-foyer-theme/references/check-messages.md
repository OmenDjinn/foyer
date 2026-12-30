# What the check says

A message looks like this: `my-theme/screens/home.slint:12:5: error: ... [compile-error]`. The word in brackets is its kind. All kinds are in
`crates/lco-themes/src/diag.rs`.

| Kind | What it means | What to do |
|---|---|---|
| `manifest-missing`, `manifest-parse`, `manifest-invalid` | `theme.toml` is missing, is no TOML, or has a wrong value | compare with `docs/themes/theme.schema.json` |
| `unknown-key` | a key the app does not know | correct the spelling, or delete it |
| `id-mismatch` | the folder has another name than `id` | rename one |
| `id-duplicate` | two themes have the same id | choose another |
| `api-major-mismatch`, `api-minor-newer` | `api` names a version this app does not have | write the `api-minor` of `themes/lco/api.slint` |
| `api-member-newer` | something is used that came after the version in `api` | raise `api` |
| `export-missing` | `export * from "@lco/api.slint";` is missing in the entry file | add it |
| `component-missing`, `function-missing`, `wrong-type` | the root lacks `Theme`, `lco-focus`, `lco-clear-focus` or `theme-name`, or it has another type | see the smallest root in `start-foyer-theme` |
| `compile-error` | Slint does not accept the file | read the line. A mistake often shows up once more for each file that imports it |
| `screen-failed` | the file of a screen has such a mistake | the same |
| `screen-missing` | no file `screens/<name>.slint`. Only a note | nothing, if another file draws it |
| `import-escape`, `asset-escape` | a file outside the theme's folder | copy it into the theme |
| `asset-missing` | a picture named in a file is not there | correct the path. It is seen from the `.slint` file |
| `asset-too-large`, `image-format` | see the limits in `add-foyer-theme-assets` | make it smaller, or save it as PNG or JPEG |
| `font-license` | a font without a `[[font]]` entry | add it |
| `audio-missing`, `audio-format`, `audio-route`, `sound-long` | a sound or a piece of music | see `add-foyer-theme-assets` |
| `param-invalid`, `param-of-undeclared` | a `[[param]]` is wrong, or a name is used that has none | correct the key |
| `slot-undeclared`, `slot-file`, `token-unknown` | the same for `[[slot]]` and `[tokens]` | the same |
| `nav-zone` | no file writes `Nav.zone`, or a zone has no prompts | give each `Page` a `zone`, and a table in `[hints]` |
| `overlay-file`, `overlay-guide` | the panel over a game is not complete | see `draw-foyer-theme-game-guide` |
| `confirm-style` | `[confirm]` cannot be read well | more contrast |
| `slow-compile` | it took longer than 150 ms | a note for large themes. The two that ship have it too |
| `instantiate-failed`, `focus-failed` | it compiles, but does not start or take the keys | undo the last change |
| `extends-missing`, `extends-cycle`, `extends-depth` | about `extends` | delete `extends` |
| `validator-timeout`, `validator-crashed` | the check itself ended: often a loop between properties | undo the last change |
