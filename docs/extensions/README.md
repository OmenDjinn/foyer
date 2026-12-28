# Extensions: where to start

An extension adds games to the library, adds metadata and art for games, adds menu actions,
reports achievements, shows info panels, manages a game's mods (1.2) or reacts to events. It is a folder with an
`extension.toml` and, for anything that needs code, a program in any language. The app starts
the program, talks to it over stdin and stdout, and draws everything itself: an extension never
ships UI code, so every theme and the controller work with it.

**What the console uses in 0.2.0:** the kind `mods` (the Mods part of a game's page and the manager's own page), the settings page with its
buttons, and the events `downloads.done`, `settings.changed` and `app.stopping`. The rest of the protocol is in the host and in `lco-ext`
(`check`, `run`), but the console does not ask for it yet: fields, badges, achievements and menu entries of a game, library sources, other
panels, the events about games, `app.started`, `host.toast` and `host.ui.prompt`.

| Read | When |
|---|---|
| [tutorial.md](tutorial.md) | You want to write your first extension. 20 minutes, uses the example in `extensions/examples/hello-metadata`. |
| [sdk-guide.md](sdk-guide.md) | You are writing a real one: the model, the manifest, what the host does for you, what it refuses, patterns, testing. |
| [reference.md](reference.md) | You need a number, a code or a rule: every limit, error code, timing and permission, as implemented. |
| [protocol.md](protocol.md) | The API text, 1.0 and the phase 4 additions of 1.1 (a draft, additive-only inside major 1) (manifest, wire format, methods, services). The host implements 1.1 in phase 4, M1; [reference.md](reference.md) section 12 says what exists today. [extension.schema.json](extension.schema.json) is its machine-readable manifest schema. |

The pieces, in the code: `crates/lco-ext` (the host and the `lco-ext` tool), `crates/lco-state`
(`state.db`: consent, the reliable event queue, library records, game identity),
`extensions/examples/hello-metadata` (the example), `extensions/tests/fake` (the misbehaving
extension the host's tests use; not an example to copy).
`extensions/examples/hello-rules`: protocol 1.1 (rule fields, a groupable field, declarative badges, `protocol_min` with `min_host`); it answers offline from the game name.
`extensions/examples/hello-mods`: protocol 1.2 (the kind `mods`: the Mods slot of a game's page and the manager's own page, Nexus Mods through the console's key, the console's download queue and the event `downloads.done`); it installs nothing for real.

Install, update and remove never need a restart or a rebuild: copy a folder into
`~/.local/share/lutris-console/extensions/<id>/`, or run `lco-ext install`, and the app notices.

The example's folder is named `hello-metadata` but its id is `dev.example.hello-metadata`, and
discovery requires the folder name to equal the id. `lco-ext install extensions/examples/hello-metadata`
(or `lco-ext check` / `run`) handles that and installs it as `<id>`; if you copy it by hand, name the
copy `dev.example.hello-metadata`. Turn extensions on on the Extensions page (in NXE the tile in the System row of Home, in Lumen the card under Welcome).
