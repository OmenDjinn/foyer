# Shared contracts (phase 1)

> **Not used now.** These are the contracts of the former Python overlay and the first, Electron console, kept as a record. Nothing in the Rust app reads or writes `tokens.json`, reads these presets or speaks `org.lutrisconsole.Overlay1`. The in-game overlay is now `lutris-console --overlay` (`crates/lco-overlay`), which draws the NXE theme's guide: see `docs/overlay-api.md`.

Three small contracts tie the console UI (Electron fork), the overlay service and the presets together. Fixed here before phase 2; changing them follows the rules below.

| File | What it is |
|---|---|
| `tokens.schema.json` | JSON Schema for `tokens.json`: `{schema: 1, preset: id, tokens: {38 kebab-case CSS value strings}}`. A closed set. |
| `tokens.classic.json`, `tokens.dracula.json` | Built-in preset values. Classic reproduces lutris-gamepad-ui's current look; Dracula follows OpenGamepadUI's Dracula theme. |
| `preset-manifest.schema.json` | Manifest every preset (later every plugin) ships: id, version, api_version, type, permissions, entry files, credits, licence, options. |
| `org.lutrisconsole.Overlay1.xml`, `dbus-api.md` | Session-bus API of the overlay service. |
| `examples/` | A valid Dracula `manifest.json` and a valid `tokens.json`. |

## tokens.json: who writes, who reads

- **Writer: the console UI (the fork).** When a preset is applied (or an Appearance option changes), the UI computes the final token set (preset tokens plus the user's option overrides) and writes `~/.local/share/lutris-console/tokens.json` atomically (temp file + rename). Python code that needs to write uses `lco_core.tokens.write_tokens`; the Electron side does the same dance in JS. Nobody else writes it.
- **Reader: the overlay service** (and any other native client) through `lco_core.tokens.load_tokens()`. It maps the tokens to Qt/QML values. The console UI itself reads its preset files directly and sets the same names as CSS variables (`--<token-name>`).
- **Fallbacks:** the loader returns built-in defaults (Classic values compiled into `lco_core.tokens.DEFAULTS`) and logs the reason when the file is missing, unreadable, not JSON, invalid against the schema, or has a `schema` number newer than the code supports. An overlay never fails to start because of tokens.json. A reader that finds an older schema number than it knows should also fall back until the writer catches up.
- **Tests:** `make check` fails when a token is renamed, added or removed while `schema` is still 1 (`tests/contracts/token_names.v1.txt`). **Planned, not written at 3e41f80:** the file and the test do not exist yet, so nothing fails today when a token is renamed. To change the vocabulary: bump `schema`, add `token_names.v2.txt`, keep v1 readable or fall back.

## Folders

`lco_core.paths`: data `~/.local/share/lutris-console` (tokens.json, presets), state `~/.local/state/lutris-console`, config `~/.config/lutris-console`; XDG variables are honoured. Nothing of ours may live in `~/.config/lutris` (the folder's existence silently switches Lutris to an empty config); `lco_core.paths.guard()` refuses such paths.

## Versioning in one line

Tokens: closed set per `schema`. D-Bus: add-only within `Overlay1`. Manifest: `api_version`; the console refuses higher numbers than it supports and shows a notice.
