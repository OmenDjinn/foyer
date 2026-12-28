# Extension API 1.0 to 1.3: manifest and protocol

Status: a draft for the phase 3 build (2026-11-21), additive-only inside major
version 1 (not frozen for good). Later changes are additive only inside major
version 1: new methods, new optional fields, new events, new permission keys that default to
off. Nothing is renamed or removed. **Protocol 1.1 is the phase 4 addition** (fields that can be filtered
and grouped, declarative badges, `protocol_min`, the schema caps, the app's own questions for an
extension): sections 2.1 to 2.4, 9.1 and 13. It is written down and in the schema, and the host in this
repository implements it (phase 4, M1). The schema is [extension.schema.json](extension.schema.json),
the design reasons are in [../phase3-spec.md](../phase3-spec.md) section 6, and the research
behind it is research/features/feat-extension-api.md.

An extension is a folder with an `extension.toml` and, for the code kinds, a program the host
runs as a child process and talks to over stdin and stdout. It can add games to the library,
add metadata and media for games, add actions to menus, report achievements, show info panels
and react to events. It never draws UI code: settings, panels and dialogs are declared as data
and every theme draws them.

Contents: 1 Install and discovery, 2 Manifest, 3 Process and wire format, 4 Lifecycle,
5 Methods the extension implements, 6 Services the host offers, 7 Events, 8 Data shapes,
9 Permissions and consent, 10 Settings and secrets, 11 Cache and offline, 12 Errors, timeouts,
crashes, 13 Versioning, 14 The minimal example, 15 Writing and testing an extension.

## 1 Install and discovery

| Folder | Meaning |
|---|---|
| `/usr/share/lutris-console/extensions/<id>/` (dev builds: `extensions/` in the repo) | shipped with the app, read-only |
| `~/.local/share/lutris-console/shipped-extensions/<id>/` | shipped with an install made by `scripts/install.sh`; each install replaces it |
| `~/.local/share/lutris-console/extensions/<id>/` | installed by the user; wins over a shipped folder with the same id, but is a different extension for consent and keys (below) |
| each folder in `$LCO_EXTENSIONS_DIR` (colon separated) | extra folders for development and tests |

- The folder name must equal the manifest `id`. Hidden folders and folders without an
  `extension.toml` are ignored.
- Scan at startup, on Settings > Extensions > Reload, and when the folders change (the app
  polls the folders every 10 seconds; there is no inotify). Adding, updating, removing, enabling and disabling never need an app
  restart or a rebuild. An updated extension that is running is stopped and started again. Only a change to `extension.toml`, to a source file (`.py .js .mjs .cjs .ts .mts .tsx .jsx .lua .sh .bash .rb .pl .php .jar .wasm .exe`), to any file with an executable bit or to a file the manifest's `command` names counts for a running extension; a cache, log or database it writes in its own folder (new, rewritten or deleted) is read at its next start.
- A bad extension is listed with its errors and left disabled. It never stops the app.
- **Ids that name the app are reserved.** `user`, `lutris`, `core`, `disk-size`, `app`, `host` and `lco`
  are refused as extension ids and as `source_id`. Ids starting with `lco.` belong to the extensions
  shipped with the app: a folder in the user's folder with such an id is refused (a `$LCO_EXTENSIONS_DIR`
  development folder may use one, to work on a shipped extension). A library `source_id` must be unique:
  when two extensions declare the same one, the first by extension id keeps it and the other is invalid.
- **A user folder that replaces a shipped extension** (same id) gets no consent and no saved keys from
  the shipped one: consent is bound to the origin (section 9) and keys are stored under `<id>@user`.
  The consent screen says "Replaces the extension that ships with the app".
- A new extension starts **disabled** until the user has seen its permissions and agreed
  (section 9). Shipped extensions are listed as "bundled" and also need consent when they
  declare anything other than events and no network.
- **`.lcox` package**: a zip with `extension.toml` at the top level (or inside one top folder).
  Install unpacks into a fresh folder next to the target, validates the manifest, asks for
  consent, then renames it into place. Nothing in the package runs at install time. A package
  that contains absolute paths, `..` or links leaving the folder is refused.
  `lco-ext pack <dir>` and `lco-ext install <file>` do the same from a terminal.

## 2 Manifest (`extension.toml`)

Every field and its limits are in the schema. The parts that need explaining:

```toml
id = "lco.protondb"          # 3..64 chars, lowercase, dots and dashes between parts
name = "ProtonDB"
version = "1.0.0"            # semver
api = "1"                    # extension API major this was written for
kinds = ["metadata"]         # library | metadata | actions | achievements | panels | events
protocol_min = "1.1"         # optional, new in 1.1: the oldest protocol minor this needs (section 2.4)
min_host = "0.2.0"           # optional: the oldest app version; set it together with protocol_min

[run]
command = ["python3", "main.py"]   # argv, never a shell string; element 0 is a file in the
                                   # folder ("./main.py") or a program found on PATH
idle_exit_s = 120                  # stop when idle; 0 = never (watchers); default 120
max_concurrency = 4                # parallel requests, default 4
start = "lazy"                     # "app-start" for watchers that must run from the start

[limits]                           # all optional, seconds
init_timeout_s = 5                 # max 30
request_timeout_s = 10             # max 120
library_timeout_s = 60             # max 600
event_timeout_s = 2                # max 30
job_timeout_s = 3600               # for actions marked long_running

[permissions]                      # everything defaults to off; section 9
network = ["www.protondb.com"]     # host names or *.suffix with two or more labels; no IP numbers,
                                   # localhost, local names, *.com or *.co.uk
fs_read = ["$STEAM_ROOT/steamapps"]   # absolute, or starting with $HOME $XDG_DATA_HOME $XDG_CACHE_HOME
                                   # $STEAM_ROOT $LUTRIS_DATA; never / or a bare $HOME
fs_write = []
spawn = []                         # programs the extension may run
launch = false
lutris_write = false
game_paths = false                 # include install dir and prefix in game objects
events = ["game.stopped"]

[[setting]]  ...                   # section 10
[[field]]    ...                   # fields this extension adds to the registry
[[action]]   ...                   # menu entries, declarative or rpc
[[badge]]    ...
[[panel]]    ...
[library]    source_id = "steam-local" ...      # required when kinds contains "library"
[metadata]   fields = [...] media = [...] match = [...] priority = 50 ...   # required for "metadata"
[achievements] source_id = "steam"
```

- `[[panel]]` is **declared only** for now: the manifest accepts and checks it, but nothing fills a page
  panel from a manifest entry (`panels.get` rows are the part that works today). `[[badge]]` is declared
  only in 1.0; in 1.1 a badge with a `rule` is shown on the games the rule matches (section 2.2, phase 4, M1).
- `kinds` must be backed by what the extension says it implements in `initialize`
  (section 4). A kind without the matching methods gives a warning in the extension list.
- Unknown top-level keys and unknown keys inside tables are ignored with an info message.
  An unknown key inside `[permissions]` is an **error** (a permission the host does not know
  cannot be granted).
- **Field ids.** The shipped ids are `playtime last_played disk_size protondb_tier hltb_main
  hltb_plus hltb_complete achievements controller_support edition genre maturity_rating
  developer publisher franchise release_date short_description game_modes features` plus the
  ones later phases add. An extension adds fields as `x.<extension-id>.<name>`; the manifest
  `[[field]] id = "note"` means `x.<extension-id>.note`. The name has no dots, so the id splits
  at its last dot. An extension may return a core id if it lists it in `[metadata] fields`;
  which source wins is decided by priority (section 11.4).
- **Paths in the manifest** (`icon` and every other file name) are relative to the extension folder: no
  leading `/`, `~` or `$`, no `..`. `$STEAM_LIBRARIES` (all Steam library folders) does not exist in
  1.0; the Steam local extension (phase 5 for playtime and achievements, phase 8 for the library) reads the library folders itself.
- **`[metadata] ids`** lists the id names the source publishes (`hltb_id`, `steam_appid`...): lower case,
  digits and `_`, at most 32 characters, never `name`, `slug`, `exe` or `lutris_id`. Ids it returns
  that are not listed are dropped; values are at most 128 characters. The game's own ids are never replaced.
- **Placeholders** in `open_url` and `command` are `{game.name}`, `{game.slug}`, `{game.key}`,
  `{game.runner}`, `{game.platform}`, `{game.store}` and `{game.ids.<name>}` (for example
  `{game.ids.steam_appid}`). Nothing else is expanded; there is no escape for a literal `{`
  and no nesting. A placeholder whose value the game does not have (or is empty) makes the
  action unavailable: the host never builds a URL or an argument with a hole. In `open_url` the
  value is percent-encoded. In `command` each template element becomes exactly one argv element
  (never a shell, no splitting), and a value that comes out starting with `-` in a template
  element that begins with a placeholder is refused unless a bare `--` element comes before it.
  The host does not insert `--` for you; write it in the template.
- **Declarative actions** (`open_url`, `command`) need no process. `[run]` may be left out when
  `kinds` is only `["actions"]` and no action uses `rpc`; every other kind needs `[run]`
  (the schema checks the kinds, the host validator also checks the `rpc` case, and
  `lco-ext check` says which rule failed).

### 2.1 Fields and rule fields (1.1; phase 4, M1)

`[[field]]` has `id, label, kind, group, icon, filterable, sortable`. Protocol 1.1 adds one key:

| Key | Default | Meaning |
|---|---|---|
| `groupable` | `false` | The field appears in the library's Group menu. Valid for `text`, `url`, `tier`, `chip`, `bool`, `date`, and for `number`, `progress`, `duration` and `rating` as automatic ranges. |

A **rule field** is a field with `filterable = true`: it can be used in filters, smart playlists and badge
rules. Its rule type comes from `kind`: `text` and `url` give text; `number` and `progress` give number;
`duration` gives duration; `date` gives date; `rating` gives rating; `bool` gives bool; `tier` and `chip` give
enum (the options are the distinct stored values).

- **A `list` field is shown on the game page but cannot be `filterable` or `groupable` in 1.1.** The manifest is
  refused with one error line ("list fields cannot be filtered yet"), and `lco-ext check` prints the same line.
  Its stored form is one JSON array text (distinct strings, at most 50 of at most 200 characters); invalid text
  counts as no value.
- The values are the ones `metadata.get` already returned and the host stored, so rules run over cached data and
  work offline. The source that wins is decided as in section 11.4 (override, then `[metadata] priority`, then
  `as_of`, then `fetched_at`). The host checks each value against the declared `kind` before storing it; a text
  over 200 characters is shown but counts as no value for rules.
- A field with no stored value for a game is **unknown** for that game: no filter matches it, not even "is not".
  Only games the extension has been asked about have data (background fetching comes later), so every facet has an
  "Unknown" row, labelled "No data yet" for an extension field, and counts never look complete when they are not.
- The ids rule is unchanged: `x.<extension-id>.<name>`, or a core id the extension lists in `[metadata] fields`.

### 2.2 Declarative badges (1.1; phase 4, M1)

`[[badge]]` has `key, label, icon, kind` in 1.0 and no way to reach a game. 1.1 adds:

| Key | Default | Meaning |
|---|---|---|
| `tone` | `neutral` | `neutral good warn bad accent`: the meaning of the colour; the theme picks the look. |
| `importance` | `50` | 0 to 100; orders the badges of this extension only (the app's own badges always come first). |
| `scope` | `both` | `tile` (the game tile), `page` (the game page) or `both`. |
| `description` | empty | One line for the game page, at most 200 characters. |
| `rule` | none | A filter rule (a TOML inline table or a JSON string). With a rule the badge is shown on every game where the rule is a known true. |

- A `[[badge]]` **without a `rule` is a definition only and is never shown.** (Badges decided by code, through a
  `badges.get` method, are not in 1.1.)
- A rule may name only the extension's own fields `x.<extension-id>.*`, core fields (`core.*`, `play.*`,
  `state.*`) and `lutris.*` fields. A rule that names another extension's field, or anything else, is refused when
  the manifest loads (one error line in the extension list) and the badge is not shown.
- A declarative badge needs no process and no permission. The badge key shown to themes is `<extension-id>/<key>`
  and its source is the extension id. Two `[[badge]]` entries with the same `key` are refused (one error line). There is no badge manager: the user turns an extension's badges off by
  disabling the extension.

```toml
[[badge]]
key = "deck-verified"
label = "Deck verified"
tone = "good"
rule = '{"all":[{"field":"x.lco.protondb.tier","op":"in","value":["platinum","gold"]}]}'
```

### 2.3 Schema caps (1.1)

The schema bounds what a manifest may declare, so a hostile or broken manifest cannot flood the app: at most 40
`[[field]]` and 20 `[[badge]]` entries; a badge `key` matches `^[a-z][a-z0-9-]{0,40}$`; a badge `label` is at most 40
characters, `icon` at most 40, `kind` at most 20, `description` at most 200; a field `label` is at most 60. A
manifest over a cap is **refused** with one error line, never cut to fit.

### 2.4 Requiring 1.1: `protocol_min` and `min_host`

`protocol_min = "1.1"` (new) says the extension needs protocol 1.1. A host that implements less shows "Needs a newer
app" in the extension list and does not run the extension. **It protects only hosts that already read the key**
(the phase 4 host and later ones). A phase 3 host does not know it and ignores it with an info message (section 13),
so on that host a 1.1 manifest would load and silently lose its `groupable` fields and its `rule` badges. What an
older host does enforce is `min_host`. **Authors therefore set both:** `protocol_min = "1.1"` and `min_host` = the
first app version that ships protocol 1.1. `lco-ext check` warns when `protocol_min` is set and `min_host` is
missing or lower than that version (`PROTOCOL_1_1_MIN_HOST`, a constant the project sets at release; phase 4, M1).
The example extension for 1.1, `extensions/examples/hello-rules`, carries both keys.

## 3 Process and wire format

- The host starts the program with the extension folder as the working directory, in its own
  session and process group, with a parent-death signal, so closing or killing the console
  never leaves it behind. Timeouts and shutdown kill the whole group (SIGTERM, one second,
  SIGKILL), including children the extension started.
- Environment: `PATH HOME LANG LC_* TZ XDG_*` are passed; `XDG_RUNTIME_DIR`, `XDG_SESSION_*`,
  `XDG_VTNR`, `DISPLAY`, `WAYLAND_DISPLAY`, `DBUS_*`, `SLINT_*` and `LCO_*` of the console are
  removed. This is housekeeping; the isolation is section 3a. Without the sandbox the process runs as you, and the session bus,
  the Wayland socket and the Secret Service stay reachable by their default paths
  (`/run/user/<uid>/...`). Do not rely on the missing variables as a barrier. The host adds
  `LCO_EXT_ID LCO_EXT_API=1 LCO_EXT_DIR LCO_EXT_DATA_DIR LCO_EXT_CACHE_DIR LCO_LOCALE`
  and the manifest's `[run] env`.
- `LCO_EXT_DATA_DIR` (`$XDG_DATA_HOME/lutris-console/ext-data/<id>/`) and `LCO_EXT_CACHE_DIR`
  (`$XDG_CACHE_HOME/lutris-console/ext-cache/<id>/`) are private writable folders that exist
  before the first call. Writing there needs no permission.
- **stdin/stdout carry JSON-RPC 2.0, one JSON object per line** (newline `\n`, UTF-8, no
  embedded raw newlines; JSON escapes them). Every message has `"jsonrpc":"2.0"`. No
  Content-Length headers, no batches. **Per direction:** a line the extension sends that is
  longer than 4 MiB is a protocol error (the process is ended). Lines the host sends are not
  capped by the host: a `host.http` reply can carry a body of up to 16 MiB (`max_bytes`) plus
  JSON escaping, so the extension's reader must accept long lines (Python's `readline()` does;
  fixed-size buffers do not). Ask for a smaller `max_bytes` when you do not need the full body.
- **stderr is the log.** The host stores it in `$XDG_STATE_HOME/lutris-console/ext-logs/<id>.log`
  (rotated at 1 MiB, three files) and shows the last lines in the extension's page. Never print
  anything but JSON-RPC to stdout.
- A line that is not valid JSON-RPC is logged and ignored; more than 20 per minute count as a
  crash (section 12).
- Requests have an `id` (integer from the host, integer or string from the extension) and get
  exactly one response with `result` or `error`. Notifications have no `id` and no response.
  Responses may come in any order. A response to an unknown or cancelled id is dropped.

Request, response, error and notification examples:

```json
{"jsonrpc":"2.0","id":2,"method":"metadata.get","params":{"game":{"key":"g1-3fa9","name":"Tetris"}}}
{"jsonrpc":"2.0","id":2,"result":{"fields":{"x.dev.example.hello-metadata.note":{"value":"Hello, Tetris!"}}}}
{"jsonrpc":"2.0","id":3,"error":{"code":-32001,"message":"no match for this game"}}
{"jsonrpc":"2.0","method":"settings.changed","params":{"changed":{"greeting":"Hi"}}}
```

## 3a The sandbox

When `bwrap` (bubblewrap) works on the machine, the host starts every extension inside it. It is
on by default; `LCO_EXT_SANDBOX=off` in the app's environment (or `HostConfig::sandbox = false`)
turns it off (the host logs a warning at start, and the consent screen says "not sandboxed"). Where bubblewrap is missing or cannot make a user namespace (some containers),
the extension runs as a plain process and the consent screen says it is not sandboxed. The
host probes this once at start. The consent screen and `lco-ext run` follow the host's own
switch: with `LCO_EXT_SANDBOX=off` they show the "not sandboxed" text and the Medium line for
an extension that asks for nothing. There is no switch in the settings screen yet (phase 15).

What the extension sees:

- `/usr` read-only, `/bin /sbin /lib /lib64` as on the host, `/proc`, a minimal `/dev`, a private
  empty `/tmp`, `ld.so.cache`, the time zone and the CA certificates.
- Its own folder (read-only), `LCO_EXT_DATA_DIR` and `LCO_EXT_CACHE_DIR` (read-write).
- The folders of `fs_read` (read-only) and `fs_write` (read-write), path variables expanded,
  when they exist. A folder that is, holds or lies inside the host's own data, cache, config,
  state or runtime folder is never shown, so `fs_read = ["$XDG_DATA_HOME"]` does not open
  `state.db`. With `game_paths` the Steam `steamapps` folder (`game_dirs`) is shown read-only, not the
  Steam root and not the Lutris data folder (use the host methods).
- An empty folder in place of `$HOME`.
- The game folders of `game_files` (1.3, section 5.8), read-write: Steam's `steamapps/common` and the game's Proton
  prefix, with every other game in `common` covered by an empty read-only folder. The other games are looked up when the
  extension starts: a game that Steam installs while it runs, and single files that lie in `common` itself, are not covered.
- Never shown, even when the manifest asks for them: sockets, devices and pipes, `/run` (but a
  removable drive under `/run/media/<user>/<drive>` can be shown), `/var/run`, `/dev`, `/proc`,
  `/sys`, and `~/.ssh`, `~/.gnupg`, `~/.config`, `~/.local/bin`, keyrings, `~/.aws`, `~/.kube`,
  `~/.mozilla`. A folder that holds one of these (`$HOME`, `/`) is refused too.
- No network of its own, with or without a `network` permission: the box has an empty network
  namespace (no loopback services, no abstract unix sockets of the host, no `resolv.conf`).
  The only way out is `host.http`; the `network` permission is the list of names it may contact.
- No session bus, no Wayland socket, no `XDG_RUNTIME_DIR`, no other extension's folder or
  keys, no `state.db`. Its processes are in a new process, IPC and UTS namespace and die with
  the host (`--die-with-parent`).

What stays as it was: the process runs as your user (no user remap beyond the namespace),
`host.exec` children run on the host outside the box (they are what `spawn` asks for), and
the pid the extension sees for itself is not the host's pid (it is in its own pid namespace).
A program the manifest starts must be reachable inside: a file in the extension folder, or one
under `/usr`. A virtualenv whose `python` links outside `/usr` and the folder does not start.
Interpreters from `~` (pyenv, nvm) are not visible; bundle them in the extension folder.

## 4 Lifecycle

```
host                                        extension
 spawn ---------------------------------->  (starts, reads stdin)
 initialize {protocol, host, ...} -------->
        <------ result {protocol, capabilities}
 initialized (notification) -------------->
 ... requests, events, notifications in both directions ...
 shutdown (request) ---------------------->
        <------ result {}
 exit (notification) ---------------------> (exit within 2 s, else killed)
```

`initialize` params:

```json
{
  "protocol": "1.0",
  "host": {"name": "lutris-console", "version": "0.3.0"},
  "extension": {"id": "dev.example.hello-metadata", "version": "0.1.0",
                "dir": "/home/u/.local/share/lutris-console/extensions/dev.example.hello-metadata",
                "data_dir": "...", "cache_dir": "..."},
  "locale": "en",
  "settings": {"greeting": "Hello"},
  "secrets_set": ["api_key"],
  "host_methods": ["host.http", "host.exec", "host.secret.get", "host.cache.get", "host.cache.set",
                   "host.cache.delete", "host.state.get", "host.state.set", "host.paths",
                   "host.ui.prompt", "host.toast", "host.log", "host.progress",
                   "host.library.invalidate"]
}
```

`settings` holds every non-secret setting with its default applied. Secret values are never in
`initialize`; `secrets_set` lists the secret settings that have a value (use `host.secret.get`).
`host_methods` lists what this host version offers; calling anything else gets -32601.

`initialize` result:

```json
{"protocol": "1.0", "capabilities": ["metadata.get", "actions.invoke", "event.game.stopped"]}
```

- `protocol` major must equal the host's (section 13).
- `capabilities` is the list of method names the extension implements. The host calls only
  those. An implemented method not listed is never called; a listed method that answers -32601
  disables that capability and shows a warning.
- The host starts the process lazily at the first call, unless `[run] start = "app-start"`,
  and stops it after `idle_exit_s` idle seconds. Idle stop sends `shutdown` and `exit`.
- On an update or disable, the same shutdown sequence runs. On app exit the host runs it for
  every running extension and kills what is left after 2 s.

**Order rules** (this is what the host does):

- Nothing is sent to the process before `initialize` is answered. `initialized` follows the
  answer, and every other request, event and notification comes after it. The host answers
  `host.*` requests the extension makes during `initialize`, with the usual permission checks, but
  an extension should wait for `initialized`.
- `initialize` may answer with an error. The host does not start the extension, counts a failed
  start, and shows the message and `data.hint` (control characters dropped, 300 characters each).
  Use it for "needs a newer Python" or "missing library".
- When the host begins to stop the process (idle stop, update, disable, app exit), every request
  still waiting for an answer is failed **on the host side** with -32800 at that moment: the
  extension does not have to answer them. Then `shutdown`, `exit`, and the kill if it is still
  alive after the wait. A caller whose request was cut by a stop on purpose asks once more on a
  fresh process, except for `actions.invoke` and `settings.invoke` (they may have had an
  effect). A stop on purpose is not a crash and counts no failure.
- On app exit all extensions share one deadline of 2 s for `shutdown` and the exit, not 2 s each.
- **EOF on stdin means the host is gone or has closed the connection: exit at once.** The host
  closes the pipe when it has ended the connection, and the operating system closes it when the
  host dies. An extension that ignores EOF stays alive until the host kills its process group
  (after a stop) or, if the host died, until something else ends it.

## 5 Methods the extension implements (host calls these)

All params objects may gain fields in later minor versions; ignore fields you do not know.
Game objects are described in section 8.1.

### `metadata.get` (kind metadata)

```json
// params
{"game": {...GameRef}, "want": {"fields": ["x.lco.protondb.tier"], "media": ["cover","logo"]},
 "known": {"steam_appid": "1245620"}, "locale": "en"}
// result
{"fields": {"protondb_tier": {"value": "gold", "kind": "tier", "secondary": "12,400 reports",
                              "url": "https://www.protondb.com/app/1245620", "as_of": 1795312345}},
 "media": {"cover": [{"url": "https://.../cover.jpg", "width": 600, "height": 900}]},
 "ids": {"hltb_id": "10270"},
 "ttl_s": 604800}
```

- `want` is a hint; returning extra fields the manifest declares is fine, undeclared ones are
  dropped with a log line.
- `known` carries ids the host or other sources already found; ids you discover go back in `ids`
  (only the names listed in `[metadata] ids`) and are offered to the next sources. A source that
  needs an id (`match`) is asked again after a source that finds it, whatever their priorities.
- The kind of a core field is the registry's: a `kind` that differs is ignored (a source cannot hand
  in `playtime` as text). Only your own `x.<id>.*` fields have the kind of your `[[field]]`.
- An answer with nothing usable (no fields left after the checks, no ids, no media) is not a good
  answer: if a saved value exists it is kept and shown as stale, otherwise it counts as "not found".
- `as_of` is the date your data is from, as you claim it. The host separately remembers when it
  fetched the answer and shows that as the age. If you build an answer from a `host.http` response
  with `stale: true`, the host notices: the answer is shown but marked stale and asked again. To
  show the page's own age, copy `fetched_at` from the `host.http` result into `as_of`.
- Return only what you know. A field you leave out stays "unknown" and is hidden. Never return
  0, "None" or a placeholder to mean "don't know".
- Nothing found: `{"not_found": true}` (cached for `negative_ttl_s`), or error -32001.
- Source down or rate limited: error -32004 or -32003; the host keeps showing the cached value.

### `metadata.search` (optional)

Used by the Properties "match" picker (phase 5). params `{"query": "...", "platform": "..."}`,
result `{"candidates": [{"id": "...", "title": "...", "year": 2020, "platform": "...", "cover": {...MediaRef}}]}`.

### `library.list` (kind library)

```json
// params
{"cursor": null, "refresh": "startup"}
// result
{"games": [{...GameRecord}], "next_cursor": null, "complete": true}
```

- Return pages of at most 500 records; send `next_cursor` for another page. The host calls again
  with that cursor until `complete` is true. If `complete` is left out it is true exactly when there is
  no `next_cursor`; `complete: true` together with a `next_cursor` is an error.
- **Could not read your source?** Return a JSON-RPC error, or `{"games": [], "error": "text"}`. Do not
  return an empty complete list for that: an empty complete list while games are saved is treated as a
  failed scan (nothing changes, the saved games are not marked missing). A first scan with nothing
  saved may be empty. If the source really has no games any more (you looked and it is empty), answer
  `{"games": [], "complete": true, "verified_empty": true}`: the scan counts, and the saved games are
  marked missing after two such scans.
- Limits per source: 20,000 games and 64 MiB in one scan (more is refused and nothing is saved), a
  record is at most 64 KiB. The host writes a scan in short steps (500 identity changes or records per
  transaction, with the state lock free in between), so the app stays responsive.
- A record not returned in two consecutive complete scans is marked missing (kept, flagged
  unavailable, never deleted automatically).
- `{"host.library.invalidate"}` (section 6) asks the host to call `library.list` again soon.

### `actions.list` / `actions.invoke` (kind actions)

`actions.list` is optional; use it for actions that depend on the game. params
`{"scope": "game", "game": {...}}`, result `{"actions": [{"id": "restore", "label": "Restore save", "icon": "history", "group": "game", "enabled": true, "confirm": "Restore the newest backup?"}]}`.
Static actions come from `[[action]]` in the manifest and need no method.

`actions.invoke` params `{"action_id": "restore", "game": {...}, "input": null}`. Result, all
parts optional. Only a declarative `command` action is always asked about by the host; an
`rpc` action runs without a question unless the manifest or `actions.list` gives it a `confirm`
text, so set `confirm` on every destructive rpc action:

```json
{"toast": {"text": "Backed up 3 files", "kind": "ok"},
 "dialog": {"title": "...", "body": "...", "buttons": ["OK"]},
 "open_url": "https://...",
 "refresh": ["metadata", "library"],
 "job": {"id": "backup-1"}}
```

An action marked `long_running = true` gets `job_timeout_s` instead of the request timeout
and should report progress with `host.progress`.

### `achievements.get` (kind achievements)

```json
// params
{"game": {...}}
// result
{"state": "value", "summary": {"unlocked": 12, "total": 50, "last_unlock_at": 1795000000},
 "items": [{"id": "ACH_1", "name": "First blood", "description": "...", "icon": {"url": "..."},
            "unlocked": true, "unlocked_at": 1794000000, "rarity": 12.5, "hidden": false,
            "progress": {"current": 3, "max": 10}}],
 "as_of": 1795312345, "ttl_s": 3600}
```

`state` is `value`, `none` (the game has no achievements), or `signin` (credentials missing or
rejected; the page shows a sign-in hint). Unlock times are unix seconds in UTC. `rarity` is a
percent of players, omit when unknown. The host keeps one `summary` per game: when two achievements
extensions answer for the same game, the second one replaces the first one's summary only if the user's
source order (`ext.source_order`) ranks it higher; otherwise the first stays (and the host logs it).

### `panels.get` (kind panels)

params `{"panel_id": "saves", "game": {...}}`, result `{"title": "Saves", "rows": [{...PanelRow}]}`
with rows of kind `text kv bar image chip heading divider link button` (section 8.4). Rows with
`id` and kind `link` or `button` call `actions.invoke` with `action_id = "panel:<panel_id>:<row_id>"`.
`panels.get` and `achievements.get` can be called by the host; no screen shows their answers yet
(phase 4 and 5), and the console does not send the row activation yet.

### `mods.summary` / `mods.open` (kind mods; 1.2)

A mod manager: an extension that keeps a game's mods. The host asks it when a game's page opens and shows what it
says as the page's Mods slot (Theme API 1.33 `GamePage.mods-*`); the user opens the manager from that slot or from the
game's Options ("Mods").

`mods.summary` params `{"game": {...}}`, result `{"state": "none" | "ready" | "count", "text": "3 mods installed",
"detail": "2 updates on Nexus", "count": 3, "ttl_s": 120}`. `none`: this extension has nothing for the game (the slot
stays hidden); `ready`: it can manage the game (no count to show); `count`: `count` mods are installed. `text` is cut
to 40 characters and `detail` to 120, control characters dropped. The host caches the answer per game for `ttl_s`
(120 s by default) and asks the first enabled mods extension in its list that answers with a state other than `none`.
An extension that learns something new in between (a download ended) sends `host.mods.update` (section 6).

`mods.open` params `{"game": {...}}`, result like `actions.invoke` (toast, dialog, open_url, refresh, job) plus
`"panel": "<panel_id>"`: the id of one of the manifest's `[[panel]]` entries (an id it did not declare is dropped). The
host then asks `panels.get` for that panel and shows it as the extension's own page (route "panel", `Panels.page`); its
`link` and `button` rows come back as `actions.invoke` with `action_id = "panel:<panel_id>:<row_id>"`, after which the
host asks `panels.get` again (its saved answers about that game are forgotten when the manager opens, when a row is
pressed and on `host.mods.update`). `refresh` may name `"mods"` to have the slot asked again. A `dialog` here is shown
as a short notice (its first 160 characters); its buttons are not offered, so ask questions on your own page instead.
When the user has left the game's page before the answer comes, only the notice is shown: no page or web page opens
over where they went. An extension that needs the game's folder declares `game_paths = true`. `mods.summary` with
`state: "ready"` and no `text` shows "Ready".

### 5.8 `mods.list` / `mods.act` / `mods.install` (kind mods; 1.3)

A mod manager that changes the game's own files. The manifest names the games:
`game_files = ["steam:1091500"]` under `[permissions]` (at most 8, Steam games only, needs the kind `mods`). The first
enabled mods extension that names a game manages it. The console then draws the list itself (Theme API 1.38 `ModList`)
when `mods.open` answers `{"list": true}`; from an extension that does not manage the game that answer is dropped.
The game's page and its Options show Mods as soon as such an extension is installed. While it is switched off, the menu
says so and leads to its switch; a game that no installed extension names shows neither.

Each of the three calls carries `game` (a GameRef) and `files`:

| Field | What it is |
|---|---|
| `dir` | the game's folder |
| `mods_dir` | the folder for the mods, `<game folder> Mods` beside it, so on the same disk (hard links work); may not exist yet |
| `prefix` | the game's Proton prefix (`.../pfx`), or null when the game never ran |
| `build` | Steam's build number of the game: another number than last time means the game was updated |
| `updating` | Steam has an update of the game under way or waiting |
| `running` | the game runs |
| `prefix_busy` | a Windows program still runs in the prefix |

**An extension must not change the game's files while `running`, `updating` or `prefix_busy` is true.** The host does not
stop it; it only says so.

`mods.list` params `{game, files}`, result `{"title", "summary", "notice", "can_change", "rows": [...]}`. A row is
`{"id", "name", "version", "detail", "on", "order", "movable", "note"}`, the first in the load order first. `order` is its place,
1 = first, 0 or absent when it has none. A mod without an `id` or a second one with the same `id` is dropped, as is
everything past 1000. All texts are put on one line and cut.

`mods.act` params `{game, files, act, id, to?}`. `act` is `enable`, `disable`, `up`, `down`, `move` (to place `to`, 1 = first),
`remove`, or `apply` (put the list into the game again; no `id`). The host asks the user before `remove`.
`mods.install` params `{game, files, path, name, version, nexus: {mod_id, file_id}}`: a downloaded file, already in
`<mods_dir>/Downloads`; the numbers are 0 when it is not from Nexus Mods. A `mod_id` names a page of the site, and one page
can have several files that belong together: only the same `file_id` is the same file. Both answer `{"ok": true, "toast"?}` or an error whose
message is shown to the user. They are changes: the host never sends one twice by itself, and they may take as long as a job
(`limits.job_s`). Report with `host.progress`, which also moves the bar on the list.

The code of a failed `mods.install` says what happens to the file. -32004 and -32603, a crash and a timeout mean "not this
time": the console keeps the file in mind and asks again when a game ends, a download is done or the extensions start, three
times in all. Any other code is a no for good. While `mods.list` answers `can_change: false` the console does not ask at all.

### `settings.invoke`

A `button` setting calls this: `{"key": "sign_in"}` result like `actions.invoke`.

### Events the extension receives

`event.<name>`, section 7.

### `shutdown`, `$/cancel`

`shutdown` (request) result `{}`. `$/cancel` (notification, params `{"id": 7}`): stop work for
request 7 if you can; reply with error -32800 or not at all.

## 6 Services the host offers (the extension calls these)

All are requests unless marked notification. Calling one the extension has no permission for
returns error -32005.

| Method | Params | Result | Needs |
|---|---|---|---|
| `host.http` | `{url, method?, headers?, body?, body_b64?, timeout_ms?, max_bytes?, cache?: {ttl_s, stale_if_error?}, ctx?}` | `{status, headers, body, body_b64?, from_cache, stale, fetched_at, age_s}` | `network` |
| `host.exec` | `{argv, cwd?, env?, stdin?, timeout_s?, ctx?}` | `{code, stdout, stderr, truncated}`; `timeout_s` is clamped to 1 to 300 s and a program that runs longer is killed and answered with a timeout error; an argument that looks like an option for the program where the broker cannot tell it from a game name is refused with -32602 | `spawn` |
| `host.secret.get` | `{name}` | `{value}` or `{value: null}` | a `secret` setting with that key |
| `host.cache.get` / `.set` / `.delete` | `{key}` / `{key, value, ttl_s?}` | `{value}` / `{}` | none (private, 8 MiB total) |
| `host.state.get` / `.set` | `{key}` / `{key, value}` | like cache but persistent (state.db, 64 KiB total counted in bytes, keys 1 to 256 bytes without NUL, at most 256 keys; over a limit `set` fails with `INVALID_PARAMS`) | none |
| `host.paths` | `{names: ["steam_root","lutris_data","game_dirs"]}` | `{steam_root: "..", lutris_data: "..", game_dirs: ".."}`; a name the console does not know is left out | at least one `fs_read` entry |
| `host.ui.prompt` | `{kind: "confirm"|"choose"|"input", title, body?, choices?, default?, secret?}` | `{value}` or `{cancelled: true}` | none; **the console has no prompt dialog yet, so every prompt fails with `UNAVAILABLE` (-32004) and the message "the console has no prompt dialog yet"**. `{cancelled: true}` is kept for a user who said no, a timeout and a stopped extension |
| `host.toast` (notification) | `{text, kind: "info"|"ok"|"warn"|"error"}` | | none; a burst of 5, then one every 2 s, the rest is dropped |
| `host.log` (notification) | `{level, text}` | | none |
| `host.progress` (notification) | `{job, fraction?, text?, done?}` | | none |
| `host.library.invalidate` (notification) | `{reason?}` | | `library` kind |
| `host.lutris.*` | reserved for phase 4 (categories, per-game config through the helper) | | `lutris_write` |
| `host.downloads.add` (1.2) | `{url, name?, detail?, sub_dir?, file_name?}` | `{url}`: the file is in the console's download queue, owned by this extension; the user sees it on the Downloads page under the extension's name (`detail` is shown after that name) and can pause, cancel or retry it there. `https` only, on a host of this extension's `network` list (-32005 otherwise, as for `host.http`), with no user name in the address and never the machine itself or a private network; `name` at most 200 characters; `sub_dir` one plain folder name under the download folder (a game's); `file_name` a plain file name. A burst of 3, then one every 5 s (-32003 beyond) | `downloads`, `network` |
| `host.downloads.list` (1.2) | `{}` | `{downloads: [{url, name, detail, state: "waiting" \| "active" \| "paused" \| "done" \| "failed", path, total, done, speed, error, added_at, finished_at}]}`: this extension's own, also from earlier runs (the console keeps the owner with its record) | `downloads` |
| `host.downloads.cancel` (1.2) | `{url}` | `{}`, also when there was nothing to cancel (a `done` file stays) | `downloads` |
| `host.nexus.search` (1.2) | `{domain, text?, sort?: "trending" \| "latest" \| "updated" \| "endorsed" \| "downloads", adult?, cursor?}` | `{mods: [NexusMod], next, total}` (section 8.6) | `nexus` |
| `host.nexus.mod` (1.2) | `{domain, mod_id}` | `{mod: NexusMod, description, picture, tags, uploader, views, unique_downloads, status}` | `nexus` |
| `host.nexus.files` (1.2) | `{id}` (`NexusMod.id`, the global one) | `{files: [NexusFile], partial}` (section 8.6; `partial`: the site's rate limit cut the list) | `nexus` |
| `host.nexus.link` (1.2) | `{domain, file_id}` | `{links: [{name, url}], expires}`: a download link of the site's own servers, for a Premium member (a free member's link needs the site's button: -32004 with the site's rule in words) | `nexus` |
| `host.nexus.game_of` (1.2) | `{game_key}` or `{name}` | `{domain, name, id, mods}` for the Nexus game found by name (the console's own match), or `{domain, name, id: ""}` for the one the console matched to that library game earlier (the user confirmed it on the game's page); `{}` when it knows none | `nexus` |
| `host.mods.update` (1.2) | `{game_key, state: "none" \| "ready" \| "count", text?, detail?, count?}` | `{}`: the Mods slot of that game's page shows it from now until the page is opened again (then `mods.summary` is asked afresh); cleaned like a `mods.summary` answer | kind `mods` |

**`host.nexus.*` rules (1.2).** The console's own Nexus Mods key is used and never handed out, and the site sees the
console's application name. The console must have a key (Settings, Nexus Mods), else every call answers -32004. One
call a second per extension, with a burst of 4 (-32003 beyond), on top of the site's own limits, which the console
reads from its answers (-32003 with the seconds to wait when it says so). `domain` is a game's domain name on the site
(`cyberpunk2077`), `mod_id` the mod's page number (`NexusMod.mod_id`), `id` of `host.nexus.files` the mod's global id
(`NexusMod.id`) and `file_id` the file's number as `NexusFile.id` gives it (not `NexusFile.file_id`, which is the file
the version belongs to; `host.nexus.link` also takes that number as `id`); a value that is not a number or a plain name
is -32602. The console's adult setting is a ceiling: `adult: false` narrows it, `adult: true` cannot widen it.
`game_of` with `game_key` answers for a library game only (-32602 for any other key). When the site asks the console to
wait, the extension gets -32003 with `data.retry_after_s`; when the console is still reading its key from the keyring,
the call waits for that (at most 40 s, at most 16 such calls at once; beyond that -32004 "ask again in a moment").

**`host.downloads.*` rules (1.2).** A file goes to the console's download folder (a `sub_dir` under it), fetched by
the console's engine with its limits (downloads at once, speed). The extension is told nothing about other
extensions' or the user's downloads. A download is identified by its address: `list`, `cancel` and the event
`downloads.done` name it so. The queue's record carries the extension's name, so the user knows whose it is. A call
that the console did not answer in time (-32004 "did not answer in time") was not carried out, so it is safe to ask
again. A download that is cut off (the network, the server, the console closed or crashed) goes on by itself, from
what it already has: it is `waiting` meanwhile, keeps its address, and `downloads.done` comes once, at the real end.
It is `failed` when the server refuses the file, after 5 minutes without a first byte, or after 3 hours without a new
one (time without a network does not count). It never writes into a file that is there: a taken name gets a number, so
use `path`, not the name asked for. A download that ended while the console was closed may not be announced:
`host.downloads.list` shows it.

**`ctx` (optional, on `host.http` and `host.exec`).** The id of the host request you are working
on (the `id` of the `metadata.get` or `actions.invoke` you received). When the host cancels that
request (`$/cancel`) or it times out, the host stops your calls that carry its `ctx`: one that
waits for the rate limiter or the per-host slot is dropped at once and answers -32800 (it is never
sent), and a running `host.exec` child has its process group killed and answers -32800. A
`host.http` already on the wire cannot be aborted; it ends at its own `timeout_ms`. Calls without
`ctx` are not linked to any request. A scrolling user cancels `metadata.get` often, so send `ctx`
from every call you make for a request.

**`host.http` rules.**
- Only `https:`. The request host must match a `network` entry (exact name or `*.suffix`) and must be a
  name, never an IP number, and the port is 443 or 8443 (the default is 443). A name that resolves only to
  this machine or the home network (loopback, private, link-local, CGNAT, benchmark and reserved ranges,
  and IPv4 addresses inside NAT64 and 6to4 addresses) is refused, so an allowed name cannot point at local services.
  Redirects are followed by the host, at most 5, and every hop is checked; a hop to a host that
  is not allowed ends with -32005. When a redirect changes the scheme, host or port, only `Accept`,
  `Accept-Language`, `User-Agent` and `Content-Type` go on to the next hop; every other header is
  dropped (a credential can hide under any header name).
- Only `GET` answers are cached. A `Cookie` header from the extension is dropped (the request goes out without it, no error). At most 16 requests
  from one extension are in flight at the host at the same time; more are refused.
- No cookies are kept. `User-Agent` defaults to `Foyer/<version> (<extension-id>/<version>)`;
  the extension may set its own. Headers named `Host` and `Content-Length` are ignored.
- Response limit `max_bytes` (default 2 MiB, at most 16 MiB), timeout `timeout_ms` (default 10000,
  at most 60000). `body` is text when the response is UTF-8, else `body_b64` is set.
- Rate limit per extension: token bucket from `[metadata] rate_per_s` (default 1 request per
  second, burst 3); at most 2 requests in flight per remote host. Excess calls wait up to 5 s (less than the 10 s default request timeout),
  then fail with -32003. That wait is the host's, not the extension's: it does not count
  against the extension's request timeout or failure count (section 12). Set a `timeout`
  for your request that is longer than the wait you expect.
- `cache` stores the response in `cache.db`, for GET only; the key covers the method, URL, the
  headers that change the answer and the body, and a saved body longer than the call's `max_bytes` is a miss. With `stale_if_error` (default true) a network error
  or a 5xx returns the cached copy with `stale: true`, up to 30 days old. A cached good response
  is **never replaced** by an error, an empty body, or a 4xx. `ttl_s` is kept between 1 second and
  30 days whatever the extension asks. Every result says when it was fetched (`fetched_at`, unix
  seconds) and how old it is (`age_s`). Per extension at most 500 cached responses and 32 MiB are
  kept (the oldest go first); one response over 8 MiB is not cached.
- In tests the host maps names to a local mock server (`LCO_EXT_NET_OVERRIDE`, honoured only when `LCO_EXT_TEST_MODE=1` is set **and** the process is a test world: `LCO_TEST_MODE=1` or the hidden sandbox's `LGUI_FIXTURE`, so a stale shell variable changes nothing); the allowlist check still runs on the real name.

**`host.exec` rules.** `argv[0]` must equal a `spawn` entry (by basename) and is resolved on the
host's PATH; argv is never passed to a shell. stdin is `/dev/null` unless `stdin` is given. The
process runs in its own group; the group is killed on timeout and when the extension is stopped
or disabled (the child also gets a parent-death signal). When the program exits, what it
started on its own (a launcher's game) keeps running; the group is killed only if something
still holds the output pipes half a second later, so the call cannot hang on a daemon.
Output is capped at 4 MiB per stream. The working directory must be inside an `fs_read` or
`fs_write` root or the data folder.
`env` is an allowlist: `LANG`, `LANGUAGE`, `LC_*`, `TZ`, `NO_COLOR` and `WINE*` names (not
`WINELOADER`, `WINEDLLPATH`, `WINESERVER`, `WINEPATH`). Any other name is an error (-32602) that
names it; nothing is dropped silently. The child starts with only `PATH HOME LANG` plus these.
**The child is not sandboxed.** It runs as you with everything you can reach. A `spawn` entry
for an interpreter or shell (`sh`, `bash`, `python3`, `perl`, `node`...) lets the extension run
any code.

**`host.secret.get`** returns the value the user typed in Settings > Extensions. The host never
logs it. Once the extension holds it, the extension can send it anywhere its process can reach;
the consent screen says so.

**`host.ui.prompt`** shows a themed dialog, list or on-screen keyboard (queued, one at a time). **Not built in the console yet:** the app has no UI bridge, so every call fails with `-32004` "the console has no prompt dialog yet"; what follows is the contract for when it exists.
The host cleans what it shows: `kind` must be `confirm`, `choose` or `input` (else the answer is
`{cancelled: true}`), control and bidi characters are dropped; a `confirm` is a question of the app's own window (9.1): its title
(one line) and body are cut together to 6 lines and 300 characters, the cut marked "...", and its `choices` and
`default` are dropped (the app writes the buttons; Cancel is the default); `choose` and `input` have a title of
100 characters on one line, a body of 2000, at most 50 choices of 100, and the dialog always names your extension (`from`), so
your text cannot pass for a message of the app. It waits up to 120 s and returns `{cancelled: true}` on B or timeout. Use it only in answer to a
user action, never at startup.

## 7 Events

Subscribe by listing names in `[permissions] events`. Events arrive as notifications
`event.<name>`, in order per extension. Two are requests so that they can be answered:

| Event | Kind | Params | Reply |
|---|---|---|---|
| `event.app.started` | notification | `{}` | |
| `event.app.stopping` | notification | `{}` | |
| `event.game.starting` | **request** | `{game, action_id}` | `{cancel?: true, reason?: "..."}` within 2 s (max `event_timeout_s`, at most 5 s); a timeout means "go ahead" |
| `event.game.started` | notification | `{game, pid?}` | **not sent yet (phase 8)** |
| `event.game.stopped` | **request, reliable** | `{event_id, game, session: {started_at, ended_at, active_s, paused_s, exit: "closed"|"stopped"|"crashed"|"unknown"}}` | `{}` = acknowledged |
| `event.game.start_failed` | notification | `{game, reason}` | |
| `event.game.selected` | notification | `{game}` (throttled: after a 600 ms dwell) | |
| `event.library.changed` | notification | `{added: [keys], removed: [keys], changed: [keys]}` | **not sent yet (phase 8)** |
| `event.settings.changed` | notification | same as `settings.changed` | |
| `event.downloads.done` (1.2) | notification | `{download: {url, name, detail, state: "done" \| "failed", path, total, done, speed, error, added_at, finished_at}}`: a download this extension added ended (the whole record, as `host.downloads.list` gives it); to the extension that added it only | |

- `game.starting` can only cancel when the extension has `launch` permission. Extensions are asked
  all at once; the first cancel to arrive wins (with two vetoes, which one is named depends on
  who answers first), the others are called off, and the reason (cut to
  200 characters) is shown in a toast. A cancel is a veto, never an override: nothing can force a
  launch the user or another extension stopped. One 5 s budget covers all extensions together,
  including starting a stopped extension and waiting for its answer; an extension that is not
  done in time is skipped and the launch goes ahead.
- **Reliable delivery:** `game.stopped` is stored in state.db first. If the extension is not
  running it is started and the queued events are delivered in order; unacknowledged events are
  retried on the next start (up to 50 per extension, 7 days, and at most 5 tries each: after the
  fifth try without an answer the event is skipped and the next one goes ahead; the oldest are
  dropped when more than 50 are queued). An answer counts as handled, also an error answer:
  the extension received it. The guarantee is **at least once while the console runs**: an
  event can arrive twice (the extension died after doing the work, before answering), so use
  `params.event_id` to ignore a repeat. Nothing is delivered while the console is closed.
- **The 2 s trap.** Acknowledging means answering within the event timeout (2 s by default, up to
  `event_timeout_s`). A slow job (a backup) must not run inside the handler: answer `{}` at
  once, then do the work. The extension is not stopped for being idle while a `host.exec`,
  `host.http` or progress notification of its own is in progress. An answer later than the
  timeout is a timeout. A separate "accepted, then done" acknowledgement is not built.
- Events carry the game object of section 8.1. Delivery is skipped for disabled extensions,
  and queued events stay until it is enabled again or they expire.
- **`downloads.done` (1.2)** is sent for the extension's own downloads only (`host.downloads.add`), when the
  console runs; an extension that is not running is started for it. It is not queued: an extension that is off or
  crashed at the time asks `host.downloads.list` at its next start instead.
- **What is sent today.** `game.stopped` is queued once for the subscribers, with the game object
  of section 8.1 without `dir`, `prefix` and `exe` (a per-subscriber payload comes with the backup
  extension, phase 12). In `session`, `exit` is `stopped` or `unknown` and `paused_s` is always 0
  until they are measured. `game.started` and `library.changed` are not sent yet (phase 8).
  `game.selected`, `library.changed`, `settings.changed` and `app.stopping` reach only an extension
  whose process is already running; they never start one. `game.starting` is asked only for
  launches made from the console (a game started from Lutris or Steam directly is not gated), and
  the veto text in the toast is cleaned, cut and names the extension (there is no "launch anyway"
  button: disable the extension to stop the veto). Only `game.stopped` is queued and retried.

## 8 Data shapes

### 8.1 GameRef (sent to the extension)

```json
{"key": "g1-3fa9c1d200b7e4a1", "name": "Tetris Effect", "slug": "tetris-effect",
 "runner": "wine", "platform": "Windows", "store": "steam", "installed": true,
 "ids": {"lutris_id": "17", "steam_appid": "1003590"}, "year": 2018,
 "dir": "/mnt/games/tetris", "prefix": "/mnt/games/prefix", "exe": "TetrisEffect.exe"}
```

`dir`, `prefix` and `exe` appear only with `game_paths = true`. For a Steam game the library keeps no folder, so `dir`
comes from Steam's own files there. `ids` holds every external id
the host knows. The host does not narrow a request to the games in `[metadata] match`: an extension
that is asked about a game gets its name and ids (the consent screen says so for a network extension
of kind metadata, library or achievements). Keys are opaque: never parse them, never store them anywhere but with the same
game's data.

### 8.2 FieldValue (returned in `metadata.get`)

`{"value": <json>, "kind"?: "...", "text"?: "...", "color"?: "#rrggbb", "icon"?: "...", "url"?: "https://...", "secondary"?: "...", "as_of"?: unix, "confidence"?: 0..1}`

| kind | `value` | default display by the host |
|---|---|---|
| text | string up to 2000 chars | as is |
| number | number | locale formatted |
| duration | seconds (number) | "38 h", "45 min" |
| date | `"2021-03-12"`, `"2021-03"` or `"2021"` (ISO) | locale date, or the year |
| tier | string (`platinum`, `gold`... any) | capitalised word; `color` or the theme decides colour |
| list | array of up to 50 strings | joined, themes may use chips |
| rating | number 0..100 | theme decides (stars, bar, number) |
| url | https string | shown as a link action |
| progress | number 0..1 | bar |
| chip | string | pill |
| bool | boolean | yes / no |

The host formats `value` for the locale. `text` overrides the display when the source has its own
wording ("Platinum (verified)"). A `value` that does not match its `kind` drops the field. The
optional parts are bounded too: `text` and `secondary` at most 200 characters with no control
characters, `icon` a short name of letters, digits and `- _ .` (at most 40), `url` https and at most 2000
characters; a field that breaks one is dropped. Blank strings inside a `list` are removed, and a list
of only blank strings is empty, so it never beats a real value.

### 8.3 MediaRef

```json
{"url": "https://cdn.example/cover.jpg", "width": 600, "height": 900, "mime": "image/jpeg",
 "license": "CC-BY-4.0", "source_url": "https://...", "credit": "Art by ..."}
```

- Roles are closed: `cover logo hero banner icon screenshot trailer snap manual` (a list of
  refs per role; `screenshot` up to 20). This list stays closed until the metadata and media phase
  (5), which also adds `duration`, `variant` and an "absent media" answer to a MediaRef.
  `kind` ("mp4", "webm") applies to `trailer` and `snap`. **HLS (`.m3u8` playlists) is refused in
  1.0**: a playlist is not a video file. Trailers that arrive as segments (HLS or DASH) come with the
  phase 5 media job (segment fetch, or remux with ffmpeg); until then a source should give an mp4 or webm.
- The host downloads through the same network allowlist, stores the file by SHA-256 in the media
  cache and decodes it off the UI thread. Limits: image 10 MiB and 8192 px, trailer 200 MiB,
  manual 100 MiB. SVG is never accepted (it can carry scripts). An mp4 must have a complete box
  structure with `ftyp` first and a `moov` box, a webm an EBML header, a segment that fits the file and
  tracks; a download cut short fails that check and is not kept. One extension may keep 512 MiB of
  media and all together 2 GiB: the least recently used files go first, and files nothing refers to
  are deleted (at start and once a day). Per-game media override is phase 5: no media override exists in the host today (a user's text override of a field does win, section 11.4). Each role keeps at most 8 references, `screenshot` at most 20; the rest are cut.
- A local file is allowed with `{"path": "/abs/file.png"}` when it lies inside an `fs_read` root.
- The host never shows an image it could not decode and never substitutes another game's art.

### 8.4 GameRecord (library sources)

```json
{"id": "steam:1003590", "title": "Tetris Effect", "platform": "Windows", "store": "steam",
 "installed": true, "ids": {"steam_appid": "1003590"}, "year": 2018,
 "launch": {"kind": "steam", "appid": "1003590"},
 "install_dir": "/mnt/games/steam/steamapps/common/Tetris Effect", "size_bytes": 6700000000,
 "playtime_s": 36000, "last_played": 1795000000,
 "categories": ["Puzzle"], "media": {"cover": [{"url": "..."}]}}
```

`id` is stable per source. `launch.kind`: `lutris` `{game_id}` (a game Lutris already has),
`steam` `{appid}`, `command` `{argv, cwd?, env?}`, `url` `{url}`. `command` and `url` need the
`launch` permission. The host stores a library source's records (state.db `library_record`) and
reads them back (`library_games`), but no screen lists them and nothing acts on `LibraryInvalidated` yet (phases 5 and 8);
launching them is added together with the Steam importer (phase 8). Until then the Play action
of such a game is disabled with the reason.

### 8.6 NexusMod and NexusFile (1.2)

`NexusMod`: `{id, mod_id, domain, name, summary, version, author, category, thumbnail, adult, endorsements, downloads,
size_kb, created, updated}` (`id` the site's global id, what `host.nexus.files` takes; `mod_id` the mod's page number
for that game, what `host.nexus.mod` takes; `thumbnail` an https picture address; times as the site gives them).
`NexusFile`: `{id, uid, file_id, file_name, name, version, category, uploaded, primary, manager_ok, cleared, scan, size,
downloads, description}` (`id` the site's file number, what `host.nexus.link` takes as `file_id` or `id`; `uid` the
version's global id; `file_id` the file this is a version of, NOT what `host.nexus.link` takes; `category` "main" | "update" | "optional" | "old_version" | "miscellaneous";
`manager_ok` the uploader allows mod managers to fetch it; `cleared` the site's scan allows the download, `scan` its
state; `size` in bytes).

### 8.5 PanelRow

`{"id"?: "...", "kind": "text|kv|bar|image|chip|heading|divider|link|button", "label"?: "...", "text"?: "...", "num"?: n, "max"?: n, "icon"?: "...", "color"?: "#rrggbb", "enabled"?: true, "image"?: MediaRef}`
A panel has at most 40 rows. Themes draw them; no layout instructions exist.

## 9 Permissions and consent

| Key | Grants | Enforced by | Risk shown to the user |
|---|---|---|---|
| `network` | `host.http` and media downloads to the listed names | the host broker only (the sandbox has no network of its own) | medium: "Can contact www.protondb.com" (a very wide entry is high) |
| `fs_read` / `fs_write` | folders (path variables allowed: `$HOME $XDG_DATA_HOME $XDG_CACHE_HOME $STEAM_ROOT $LUTRIS_DATA`; `$LUTRIS_DATA` is the Lutris data folder the console uses, readable but **never writable** by an extension (a `fs_write` entry on it, on a folder inside it or on a parent of it is dropped: the console backs `pga.db` up before it writes, an extension has no such rule; use the host methods); `$STEAM_ROOT` is set only when `~/.local/share/Steam` or `~/.steam/steam` has a `steamapps` folder (a library on another drive is not found yet); an unset variable stays as written and matches nothing; `$GAMEDIR` is not supported) | the sandbox (folders shown or not, section 3a); **consent only** without it; the broker checks it for `host.exec` cwd and local media paths | read: medium ("Can read ..."); write: **high** ("Can write to ...") |
| `spawn` | programs the extension runs | the `host.exec` broker; a process can still spawn directly | high: "Can run: ludusavi (outside the sandbox, with your rights)"; interpreters and programs that run code they are given (sh, python, git, ssh, make, ...) add "Can run any code" |
| `launch` | start games or commands, cancel launches | the host (launch recipes and `game.starting` cancel) | high |
| `lutris_write` | write Lutris categories and per-game config via the helper (phase 4) | the host | high |
| `game_paths` | install dir and prefix in game objects | the host | medium |
| `game_files` (1.3) | write access to the named games: the folder Steam keeps games in (the other games that are there when the extension starts are hidden), `<game> Mods` beside the game, and its Proton prefix | the sandbox; without one it is consent-level | high: "Can add, change and delete files in the game folder, the Mods folder beside it and the Windows drive (saves included) of these Steam games: 1091500" |
| `open_url` actions | links the extension's own actions open in the browser | the host (https only) | low: "Opens links in your browser: store.example.org" |
| `events` | which events are delivered | the host | medium: "Is told when ..."; with `network` it adds "can learn which games you play and when" |

`launch`, `lutris_write`, `game_paths` and `events` are enforced by the host only for what goes through
the host's own calls. The consent hash covers the manifest's `[run]` and permission tables and, for a user folder, the folder content; the strings are shown as written (cleaned). They are **consent-level**: a program that runs as the user can also read the
install folders, start programs or watch the process list without asking. Treat them as what the user
agreed to, not as a wall.

**The honest limit.** With bubblewrap an extension is boxed (section 3a): it reaches only its
own folders and the folders it asked for, with no network of its own (only `host.http` reaches out). It still runs as you
inside that box, and what it starts through `host.exec` is outside the box. Without bubblewrap
it is a normal program running as the user, and what the host does not broker (its own
sockets, files, processes) is limited only by trust. The consent screen says which of the two
applies, in one plain sentence, and lists the permissions in plain words, one per line,
high-risk ones first. Enforcement by the host (HTTP, exec, secrets, cache) is the same in both
cases, so extensions written against the brokers work unchanged.

**Consent flow.** First enable, and every change to what the user agreed to, opens the consent
screen: name, author, summary, permission lines, the honesty sentence, and two buttons, Allow and
Cancel (Cancel is the default and B). What consent is bound to (`v3:<manifest hash>:<content hash>:<b or p>`):
the permission table, the whole `[run]` table (command, env, start mode, limits), the action table
(`open_url`, `command` arguments, `rpc`), whether a secret setting exists, the setting keys and types, the
extension id and the **origin** (shipped, user, dev folder), and, for a folder in the user's extensions
folder, the names and bytes of every file in it. Every byte is read (streaming); only `__pycache__`
folders and git's own `.git/index` (and `.git/index.lock`, which `git status` rewrites) are left out.
Other files in `.git`, `.hg`, `.svn` and `.jj` count, because Python can import from any folder, and so
does a log or data file that the extension writes into its own folder (only possible without the
sandbox): it asks again, and the check before the next start (or the reaper while it runs) withdraws consent and stops it. So an extension that is not sandboxed must keep everything it writes in `LCO_EXT_DATA_DIR` or `LCO_EXT_CACHE_DIR`; the default sandbox mounts its own folder read-only, which makes the case impossible. Code in a `__pycache__` folder is not covered (known gap; it is only written
without the sandbox, which mounts the folder read-only). A folder with more than 20,000 files or 512 MiB cannot be hashed and cannot be consented to (the
install limits, 5,000 files and 256 MiB, are inside that). The last part says whether the extension ran in
the sandbox (`b`) or as a plain program (`p`) when it was allowed: consent given for a sandboxed run does
not cover a start without the sandbox (the screen the user agreed to said "sandbox"), the other way round
is fine. Older `v2` values carry no such state and ask once more. The consent screen built for the dialog
carries the value of what it shows; Allow refuses when the manifest or a file changed after the screen
was shown.
So a changed command, script, `[run]` environment or settings table asks again, an update that changes
any file asks again, and a user folder that replaces a shipped extension does not inherit its consent.
The manifest part is checked on every call; the file contents, and a fresh read of the manifest from
disk, are checked right before the program starts (a file changed behind the host's back is caught
there and withdraws consent). Shipped and dev folders are not content-hashed (they change with the
app or all the time). The screen has at most 12 lines of at most 200 characters, always has the
"not sandboxed" line (when the sandbox is not in use; with it, a sandbox line when nothing else is listed) and the secret-key and "Replaces" lines for an extension with a program, however many permissions it asks for (the permission lines make room and end with "and N more"), lists the sites its actions open, and shows a
"Replaces the extension that ships with the app" line for a shadow. The answer
is stored in state.db `ext_consent`. Without it the extension stays "needs consent" and no
process is started. Disabling an extension stops its process. A withdrawal found when the extensions are rescanned marks the extension "needs consent" and stops a running process at once when the permission table changed; when only a file changed, `enabled` is turned off in state.db and the host's reaper stops the process within 500 ms (it checks `enabled` and the manifest part of the consent twice a second and reads no folder; the file contents are checked right before a start). An unreadable or half-written manifest is not a withdrawal: a running process stays and the next start refuses.
Consent also belongs to where the extension came from: the origin is part of the consent hash above,
and the secret keys of a user or dev folder are stored under `<id>@user` or `<id>@dev`, so a folder of
another origin that takes the same id starts without the old one's consent and secrets. When another
origin takes an id over, the host also forgets the old one's private kv store, queued events, settings
file, cache, media references and data folder (keys stay in their own namespace). This also holds when
the change happened while the app was closed: the first scan of the next start does it. In that case
the host has no old manifest, so the old library rows are not deleted there; the new extension's first
scan replaces them. A running host also deletes the old library rows.
Removing an extension deletes the keys of its own origin namespace from both key stores (the keyring
and the private file), whatever the "private file" switch says now; a shipped extension with the same id
that comes back keeps its keys. When nothing with that id is left, the other namespaces are cleared
too. It also deletes the library rows unless another extension owns the same `source_id`. If the keyring
cannot be reached (the host asks it once more first) and the extension has a secret setting, the removal
still goes through and the app shows a warning that keys may be left in the keyring (a failure toast, level `warn`; the app does not replace it with "Extension removed").
A consent screen that is cancelled is forgotten: a later grant that did not come from a new screen is
not compared with it.

### 9.1 Questions the app asks for an extension, and extension text (1.1; phase 4, M1)

The consent question, removing an extension, an action that asks (`confirm` in `[[action]]`, kind `command`) and an
extension's own `host.ui.prompt` of kind `confirm` are answered in **the app's own window**, never in the theme and
never in the extension's words alone. Extension text is shown only below a line the app writes ("From <extension
name>"; for consent, the permission lines the app builds with their risk word), as plain text (cleaned), cut to 300
characters and 6 lines; the consent lines are never cut. **Extension text never sets a button label and never sets
the default button** (Cancel is the default). Nothing changes until the user has pressed accept in that window.
A setting of an extension changes through the same window when its declared type is `path` or a type this app does not
know (decided by the declared type, never by the setting's name); `toggle`, `text`, `number`, `select`, `multiselect`,
`secret`, `button`, `section` and `info` do not ask.

## 10 Settings and secrets

`[[setting]]` entries declare typed fields; the host draws them with the active theme's form
components (Forms global, owner `ext:<id>`), so every theme and the controller work with no extension
UI code.

| type | value | notes |
|---|---|---|
| `toggle` | bool | |
| `text` | string | edited with the on-screen keyboard; `placeholder` |
| `number` | number | `min max step unit` |
| `select` | string | `options = [{value, label}]` |
| `multiselect` | array of strings | same options |
| `secret` | write-only | stored in the system keyring (Secret Service), or in a 0600 file when the user turns that on (section 10 below) |
| `path` | string | text row with a path layout keyboard |
| `button` | none | calls `settings.invoke` |
| `section`, `info` | none | headings and read-only text |

- `visible_if` is `key`, `!key`, `key == value` or `key != value` over other setting keys.
- `required = true` marks the extension "needs setup" (with the setting's label) until the value is set;
  the extension is not asked for data while it needs setup.
- Values live in `~/.config/lutris-console/extensions/<id>.toml`. Changes arrive as
  `settings.changed` `{"changed": {"greeting": "Hi", "api_key": {"secret": true}}}`; for a secret
  only the fact that it changed is sent.
- **Secrets** live in the system keyring through the Secret Service (`org.freedesktop.secrets`: KWallet's
  ksecretd, GNOME Keyring, KeePassXC): one item per extension and key, attributes `application=lutris-console
  extension=<id> key=<key>`, label without the value, a `plain` session on the user's own session bus. A
  locked wallet is unlocked through its own prompt (the call waits up to 2 minutes). If no Secret Service
  answers on the bus the setting refuses the value ("Keys cannot be saved: no system keyring ... was found")
  unless the user turns on "Store keys in a private file" (default off; a switch on the extension's
  settings page), which writes `secrets/<id>.toml` with mode 0600 in a 0700 folder. The settings page says
  where keys go (and that the file is mode 0600). The app learns the key names (never values) in a
  background thread at start; the settings page and `info` read that cache and never wait on the bus. A
  keyring that starts after the app is found by a background retry (after 1, 3, 10, 30 and 60 seconds,
  then it stops, so a machine with no keyring has no wake-up for the rest of the run), by the next `get`
  or `delete` (at most every 2 seconds; the bus call runs on a thread of its own and the caller waits
  at most 2.5 seconds), by a removal or by a save.
  `delete` with no reachable keyring is an error, not a silent "done". Saving a
  secret runs on a worker thread, so a wallet unlock prompt never freezes the UI; the form updates when
  the save is done. Test
  mode and the hidden runs never open the user's keyring. A user
  folder that replaces a shipped extension stores its keys under `<id>@user`, apart from the shipped one's.
  Scrubbing of logs is best effort: the host replaces each known secret value (4 characters or more) and its percent-encoded form in the lines an extension writes to stderr, joining the parts of a long line first; a secret under 4 characters, a base64 form or a value split over two lines is not recognised.
  Keys are never hardcoded, never written to logs or cached answers, and never sent to themes
  (`FormRow.secret-set` only says whether one exists).

## 11 Cache, offline and merging

1. **The host owns the cache** (`cache.db`, see [state-db/cache-0001.sql](../state-db/cache-0001.sql)).
   Every `metadata.get`, `achievements.get` and `panels.get` answer is stored with
   its ttl (library records are not: they live in state.db `library_record`, with no ttl, and never go through `cache.db`): the extension's `ttl_s`, else the manifest's, else 7 days; the ttl is kept between 1 second and
   one year. After the ttl the value is refreshed in the background and **still shown** as stale,
   for as long as the source cannot refresh it, up to one year after it was fetched (it is then
   deleted by the daily clean-up). Each value remembers when it was fetched; the details view shows
   that as its age ("Steam, 3 days ago"); the app's own Lutris fields (read live from Lutris's database)
   show "Lutris, live" (they have no saved copy, so no age). A row also records the last error and when a refresh was last tried.
   Per extension at most 50,000 answers are kept (oldest first). A cache file from an older layout is
   converted, not thrown away.
2. **When a source is down** (network error, -32003, -32004, a timeout, a crashed extension) the cached
   value is shown, marked `stale`. Nothing is ever replaced by an error or an empty answer. A
   "not found" answer is cached for `negative_ttl_s` (1 day; the built-in local sources, Lutris and
   disk size, 30 seconds, and a game that just stopped drops its "not found" rows); an error is not
   cached as "not found". An extension that is off, crashed or not set up is not asked, but what it
   saved is still shown, marked stale ("the extension is off"). Changing a setting marks the saved
   answers as past their ttl (they are asked again) instead of deleting them. The ids a source
   matches on are part of the cache key. After a refresh that failed or returned nothing usable, a stale value
   is not asked for again for 30 seconds to 5 minutes (the source's `negative_ttl_s`, clamped); a setting
   change clears that wait. The same hold applies when there is no saved value (a short "error" row is
   kept) and when a stale value's source now answers "not found". A lookup that the user cancelled by
   scrolling on is no failure: nothing is noted and no further source is called for it. An
   `unauthorized` answer keeps the saved value, shown stale with the "needs setup" status. A value built from an old copy of a web page (`host.http` `stale`) is
   asked again at the next look.
   Saved answers, brokered HTTP, `host.cache` and media references belong to the origin of the
   extension (shipped, user folder or dev folder) that made them: when the same id comes from another origin
   they are dropped. A value shown while the extension is off or its consent is withdrawn comes from an earlier,
   consented run of the same origin. Calls of `metadata.get` to one extension are made one at a time (the
   "built from a saved web copy" mark is read from the `host.http` calls made during that call).
   Known limit: `host.http` carries no call id, so a stale copy handed out to another kind of call of
   the same extension that overlaps a `metadata.get` (an action, a library refresh) can also mark that
   answer; the cost is one extra fetch at the next look.
3. **Launching and listing never depend on an extension.** They work with every extension disabled,
   crashed, or offline.
4. **Merge.** For each field the host takes the non-empty value from the source with the highest
   `priority`; ties go to the newest `as_of`. A user override beats everything; the user's text is
   read as the field's kind (a list is split at commas, a number parsed). The merge is plain priority:
   there is no authority rule yet, so "Steam playtime must come from Steam" cannot be expressed. Today
   the Lutris database is the only playtime source; the rule (a field that applies to a store or id
   namespace) comes with the Steam local extension in phase 5. Each value keeps its
   source for the provenance line. `x.*` fields have one owner and are not merged.
5. **Scheduling.** The host asks for the selected game after a 600 ms dwell and cancels the request when the
   selection moves on; visible rows come next; a background prefetch of the whole library starts
   5 seconds after startup at low priority (enabled from phase 5). Per extension at most
   `max_concurrency` requests run at once. Two more slots are kept for what the user is waiting
   for: `event.*` (the `game.starting` gate), `actions.*` and `settings.*`, so a prefetch that
   fills every request slot cannot hold up a launch or a menu. A request that timed out or was
   cancelled keeps its slot until the extension answers it (the extension may still be working
   on it, and a sequential one would pile up), but at most 5 s; a closed connection frees it at
   once.
6. **Never made up.** A field with no value from any source is "unknown": the theme hides it or shows an em
   dash, and filters treat it as no match. The host never fills a default.

## 12 Errors, timeouts, crashes

Error codes (`error.code`): standard JSON-RPC `-32700 -32600 -32601 -32602 -32603`, and

| Code | Name | Meaning and host reaction |
|---|---|---|
| -32001 | `not_found` | no data for this game; negative-cached |
| -32002 | `unauthorized` | key missing or rejected; the extension shows "needs setup" with `data.hint` |
| -32003 | `rate_limited` | `data.retry_after_s`; the host waits, shows cache |
| -32004 | `unavailable` | the source is down; the host shows cache, retries later |
| -32005 | `permission_denied` | a host service was called without permission |
| -32800 | `cancelled` | request cancelled |

`error.data` is free-form; `data.hint` (a sentence for the user) is shown in the extension page.

**Timeouts** (defaults, overridable in `[limits]`): `initialize` 5 s, requests 10 s, `library.list` 60 s,
events 2 s, `shutdown` 2 s. The clock of a request starts when it is **sent** to the process; time
spent waiting for a free slot (`max_concurrency`) is not counted, and a request that is cancelled
while it waits is never sent. A long-running action (`long_running = true`) gets an overall
`job_timeout_s`, and is cancelled and counted as a timeout when it is silent for 60 s: no
`host.progress`, no other notification and no `host.*` call in progress.

How outcomes are counted (this is what the host does):

| Outcome | Failure count | Process |
|---|---|---|
| answer, also an error answer | resets the stall mark; a good answer also resets the count | kept |
| first timeout of a stall | +1; backoff starts | kept, request cancelled with `$/cancel` |
| more requests of the same stall (sent before the first timeout, timing out together) | not counted again | kept |
| a request sent **after** the first timeout that also times out | +1 | killed (group) |
| wait for a slot; a timeout while the extension is inside a `host.*` call (exec, http, the rate-limiter wait): the request is cancelled | none | kept |
| exit, protocol error, flood | +1 | killed, restart after the backoff |
| the failure that reaches the limit (5 in 10 minutes) | extension turned off | killed at once, no event reaches it |

The 10-minute window starts at the first counted failure. During a backoff a call fails at once with
`backoff`: it does not start the process and does not count. When the files of an extension that
is not running change (the developer fixes `main.py`, or a new version is installed), the failure
count and the backoff are cleared at the next scan (the folder watch looks every 10 s). An
extension that was turned off after five failures stays off until the user turns it on. The scan
ignores `__pycache__`, `*.pyc` and version-control folders (`.git`, `.hg`, `.svn`, `.jj`; the consent check
at the next start does read them, see section 9); a change to
any other file, `data/` files and dotfiles included, is an update. A **running** extension is
stopped only when a file that was already there is changed or removed (the manifest included):
files that are only **added** (a cache an unsandboxed extension writes into its own folder) are
no update and are read at its next start. The scan lists up to 20000 files, level by level and
`node_modules` last, so vendored files are dropped before the extension's own sources.

**Rate limits on what an extension can flood.** `host.toast`: 5 at once, then one per 2 s;
`host.progress`: 20 at once, then 10 per second (a `done` notice may also use a bucket of its own, 10 at once then 2 per second, so the end of a job is rarely lost but cannot be sent without limit); `host.library.invalidate`: 5 at once, then one per 2 s;
`host.log`: 200 at once, then 100 per second, each line at most 64 KiB, the log file rotates at
1 MiB. Progress job names are cut to 80 characters, progress and invalidate text to 300, and
toast and progress text lose control and bidi characters. Excess
notifications are dropped.

**What `actions.invoke` may answer.** The host keeps only valid parts: `toast` (text cut to 300
characters), one `dialog` (title 100, body 2000, at most 3 buttons of 30), `open_url` only when it
is a plain `https:` address without a user name (`steam:`, `file:`, `lutris:` and `http:` are
blocked and a warning toast says so). The console opens a link at once only when its host is one
the consent screen showed (a `network` entry or the host of an `open_url` action); any other
site is asked about first, in a box the console draws with the site's name, and a link to this
computer or the home network (`localhost`, a name without a dot, a private IP number) is never
opened. In a manifest `open_url` the host name must be written out: a placeholder is allowed
only after the first `/`. `refresh` from `metadata library achievements panels`, and
`job.id`. Everything else is dropped.

**Crash isolation.** Exit, protocol errors, a timeout and stdout flooding (more than 64 MiB a minute) and an extension that does not read its stdin (more than 64 MiB waiting to be written) end
the process (group kill). Restart delays: 1 s, 5 s, 30 s, 300 s. After **5 consecutive failures within
10 minutes** the extension is disabled with state `crashed` and a toast; a good response resets the count;
the user re-enables it in Settings. Requests in flight get -32603 with `data.reason = "extension crashed"`
and the cached values stay on screen.

## 13 Versioning

- The protocol version is `major.minor`. The manifest `api = "1"` names the **major** the extension
  was written for. The host speaks the majors it lists as supported (today: 1) and refuses the rest
  as "incompatible", showing both versions. In `initialize` the host sends its `protocol`
  (`1.3`; a phase 3 host sent `1.0`); the extension answers with its own. Only the major must match; the lower minor of the
  two is what both sides may rely on.
- **1.1 (phase 4)** adds only optional manifest keys (`groupable`, the badge keys `tone importance scope
  description rule`, `protocol_min`), schema caps and the app's own question window (sections 2.1 to 2.4 and 9.1). It
  adds no method and no wire message, so a 1.0 extension needs no change. The host in this repository implements it.
- **1.2 (the Nexus Mods work)** adds the kind `mods` with the methods `mods.summary` and `mods.open` (section 5),
  the services `host.downloads.add`, `host.downloads.list`, `host.downloads.cancel`, `host.nexus.search`,
  `host.nexus.mod`, `host.nexus.files`, `host.nexus.link`, `host.nexus.game_of` and `host.mods.update` (section 6),
  the permission keys `downloads` and `nexus` (default off), the event `downloads.done` (section 7) and the shapes of
  section 8.6. A 1.0 or 1.1 extension needs no change. The host in this repository implements it; the console behind
  it answers the services (a host without a console, such as `lco-ext`, answers them with -32004). A manifest that
  uses the 1.2 keys without `protocol_min = "1.2"` gets a warning from `lco-ext check`: an older app would load it and
  refuse those calls. `host.downloads.add` fetches only from hosts of the extension's `network` list (section 6).
- **1.3 (the mod manager)** adds the methods `mods.list`, `mods.act` and `mods.install` and the answer `{"list": true}` of
  `mods.open` (section 5.8), and the permission key `game_files` (default off). No service and no event is new, and an
  extension for an older minor needs no change. As with 1.2, a manifest that uses `game_files` without
  `protocol_min = "1.3"` gets a warning.
- Minor versions only add: methods, optional fields, events, error codes, permission keys (default
  off), setting types. **Ignore what you do not know** in messages: unknown fields, notifications,
  events and methods must not cause an error.
- The manifest schema is closed. A value outside its lists (a setting type, an event name, a media
  role) makes the manifest invalid on a host that does not know it. A newer extension that needs
  such a value should say so with `min_host` (and an `api` major the host does not speak is
  "incompatible", not "invalid"): only an `api` major or a `min_host` above this host is tolerated.
- `min_host` states the oldest app version the extension needs and **is the only guard an older host
  enforces**. `protocol_min` (new in 1.1) states the oldest protocol minor; a host that reads it refuses an extension that needs more
  than the host speaks, a host that does not read it ignores the key with an info message. Set both (section 2.4).
  `min_protocol` is not built. The lower minor of the two sides wins.

## 14 The minimal example

[`extensions/examples/hello-metadata/`](../../extensions/examples/hello-metadata) is a complete extension
in two files: `extension.toml` (a metadata field, a text and a secret setting, a declarative action, an
rpc action, one event) and `main.py` (about 60 lines). It was driven by hand through initialize, two
`metadata.get` calls around a `settings.changed`, an action, the `game.stopped` event, an unknown method (-32601),
`shutdown` and `exit` (exit code 0). Install it with `lco-ext install extensions/examples/hello-metadata` (it is copied under its id),
or copy the folder into `~/.local/share/lutris-console/extensions/` **and rename the copy to the
extension's id** (`dev.example.hello-metadata`); the folder name must equal the id. It appears in
Settings > Extensions, asks for consent, and its note shows under Details of every game. Remove it
from the Extensions screen or with `lco-ext remove`.

## 15 Writing and testing an extension

- `lco-ext check <dir>`: validates the manifest against the schema and the rules in section 2 and prints every
  problem with the field name. (Built by the host agent.)
- `lco-ext run <dir> --call metadata.get --params '{"game":{"name":"Tetris"}}'`: starts the extension the
  way the app does (same environment, same timeouts), runs the handshake, makes the call and prints the
  result and what it logged. `host.http` answers from `--fixture` files, so no network is needed; the other host services are real, not mocked.
- `lco-ext pack <dir>` makes the `.lcox` (hidden files, `__pycache__` and every link are left out, and it says so).
- Use `host.http` for every network request, so the allowlist, rate limit, cache and offline mode apply.
  Use the data and cache folders for files. Reply quickly; do slow work in the background and answer with
  `ttl_s`. Print logs to stderr.
