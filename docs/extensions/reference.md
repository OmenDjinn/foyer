# Extension host reference

Facts as implemented in `crates/lco-ext` (host version 0.4.0, protocol 1.3). When this page and
[protocol.md](protocol.md) disagree about a number, the code and its test win and the difference
is listed in section 9.

## 1. Limits

| What | Value | Where |
|---|---|---|
| One protocol line | 4 MiB; longer ends the connection | `rpc::MAX_LINE` |
| Lines that are not valid JSON-RPC | more than 20 a minute ends the connection; empty lines are free | `rpc::BAD_LINES_PER_MIN` |
| Output flood | more than 64 MiB a minute ends the connection | `rpc::FLOOD_BYTES_PER_MIN` |
| Requests from the extension in flight | 16; the 17th gets `-32603 too many requests in flight` | `rpc::MAX_INCOMING` |
| Concurrent calls to one extension | `[run] max_concurrency`, default 4, at most 16 | |
| stderr log | `$XDG_STATE_HOME/lutris-console/ext-logs/<id>.log`, rotated at 1 MiB, 3 files; lines cut at 64 KiB; the last 200 lines are shown on the extension page | `supervisor` |
| `host.http` | https only; a `Cookie` header is dropped; response default 2 MiB, at most 16 MiB; timeout default 10 s, at most 60 s; 5 redirects, each hop checked; rate default 1/s burst 3 (`[metadata] rate_per_s`), excess waits up to 5 s then `-32003`; 2 requests in flight per remote host; stale copy up to 30 days | `broker` |
| `host.exec` | output 4 MiB per stream (`truncated: true`), timeout default 30 s, `timeout_s` is clamped to 1 to 300 s (a longer one is cut to 300 s), whole group killed | `broker` |
| `host.cache.*` | 8 MiB per extension, optional `ttl_s` | `cache` |
| `host.state.*` | 64 KiB per extension (keys and values, counted in bytes), keys of 1 to 256 bytes without NUL, at most 256 keys; a set over a limit fails with `INVALID_PARAMS`; kept in `state.db` | `lco_state::ext` |
| Saved answers | the answer's `ttl_s`, else `[metadata] ttl_s`, else 7 days; shown stale until 30 days after fetch | `cache`, `metadata` |
| "Not found" | cached `negative_ttl_s` (default 1 day) | |
| Library | pages of at most 500 records, at most 400 pages, record at most 64 KiB, id at most 200 characters | `host` |
| Panels | 40 rows; kinds `text kv bar image chip heading divider link button` | |
| Field values | `text` 2000 characters, `list` 50 items of at most 200 characters, `tier` and `chip` 60 characters | `merge` |
| Media | image 10 MiB and 8192 px a side, trailer and snap 200 MiB, manual 100 MiB; screenshots 20, other roles 8 | `media`, `metadata` |
| Reliable events | 50 pending per extension (oldest dropped), 7 days | `lco_state::ext` |
| Manifest | 256 KiB | |
| Package (`.lcox`) | 5000 files, 256 MiB unpacked | `discover` |
| `host.ui.prompt` | one at a time, 120 s then `{cancelled: true}`; with no UI attached (the console today) it fails with `-32004` "the console has no prompt dialog yet" (`{cancelled: true}` means the user said no) | `host::Policy` |

## 2. Timeouts and the crash policy

| | Default | Override |
|---|---|---|
| `initialize` | 5 s | `[limits] init_timeout_s` (1 to 30) |
| requests | 10 s | `request_timeout_s` (1 to 120) |
| `library.list` | 60 s | `library_timeout_s` (1 to 600) |
| events | 2 s (`game.starting` at most 5 s, 5 s for all extensions together) | `event_timeout_s` (1 to 30) |
| `long_running` actions | 3600 s | `job_timeout_s` |
| `shutdown`, then `exit` | 2 s each, then the group is killed | |
| kill | SIGTERM, 1 s, SIGKILL | |
| idle stop | 120 s | `[run] idle_exit_s` (0 = never) |

A timed-out request is cancelled with `$/cancel` and counts as a failure; if the next request is
not answered either, the process group is killed. Restart delays after 1, 2, 3, 4 or more
consecutive failures: 1 s, 5 s, 30 s, 300 s (calls during the delay get `Backoff`, no process starts).
Five consecutive failures within ten minutes turn the extension off with state "crashed"
(`ext_state.disabled_reason = crash-loop`). A good answer to a call resets the count. Start failures
(program missing, exit or timeout during `initialize`) count like crashes. An exit that follows `shutdown`
(idle stop, update, disable, remove, app exit) is not a failure.

## 3. Error codes

Standard `-32700 -32600 -32601 -32602 -32603`, plus:

| Code | Name | The host |
|---|---|---|
| -32001 | not_found | caches "not found" for `negative_ttl_s` |
| -32002 | unauthorized | page shows "needs setup" with `data.hint`; nothing cached; a saved value still shows, stale |
| -32003 | rate_limited | `data.retry_after_s`; shows the saved value |
| -32004 | unavailable | shows the saved value, asks again later (not cached as "not found") |
| -32005 | permission_denied | returned by the host to your `host.*` request |
| -32800 | cancelled | |

What the host itself answers to you: `-32601` for an unknown `host.*` method (`host.lutris.*` is
reserved for phase 4), `-32602` for bad params (and for a `host.http` response over `max_bytes`, or
for a `host.exec` argument that is option-shaped data), `-32603 too many requests in flight`,
`-32005` for anything outside your permissions, `-32003` for the rate limit, `-32004` for network
errors and 5xx without a usable saved copy.

What a caller of the host library sees (`CallError`): `UnknownExtension`, `NotEnabled(reason)` with
reason `consent`, `user`, `crash-loop`, `incompatible`, `invalid`, `needs-setup`; `Backoff{retry_in}`;
`NoCapability(method)`; `Remote{code,...}`; `Timeout` (as JSON-RPC `-32004` "timed out"); `Busy` (every request slot of its kind was taken for the whole wait, so the request never reached the extension and no failure or event attempt is counted; as JSON-RPC `-32004` with the message "the extension is busy with other requests"); `Cancelled`; `Crashed(reason)` (as JSON-RPC:
`-32603` with `data.reason = "extension crashed"`); `Start(reason)`.

## 4. Fields

Core ids with their kind, group and order (the table of docs/phase3-spec.md 5.2, which the host's
registry follows and a test compares): `playtime` duration, `last_played` date, `disk_size` number
(bytes), `hltb_main` `hltb_plus` `hltb_complete` duration (group `stats`); `protondb_tier` tier,
`controller_support` chip, `maturity_rating` chip (a short label such as `PEGI 16`), `edition` text, `genre` list (group `badges`);
`achievements` progress (group `achievements`); `developer` `publisher` list, `franchise` text,
`release_date` date (group `details`); `short_description` text, `game_modes` `features` list (group
`about`). Groups `badges`, `stats` and `achievements` are shown directly, the others behind Details.
Yours: `x.<extension-id>.<name>`, declared with `[[field]]`; the name has no dots.
In an answer you may write the short name of your own `[[field]]` id and the host expands it.

Kinds and what a value must be: `text` string; `number` finite number; `duration` seconds, 0 or
more; `date` `YYYY`, `YYYY-MM` or `YYYY-MM-DD`; `tier` and `chip` short string; `list` array of strings;
`rating` 0 to 100; `url` an https string; `progress` 0 to 1; `bool`. Display text (English): duration
"38 h", "1.5 h", "45 min", "30 s"; number with thousands separators; tier capitalised; list joined
with ", "; progress "45%"; bool "Yes" or "No". `text` in a field value overrides the display.

Merge order: user override, then highest `priority`, then newest `as_of`, then source id (so the result
is deterministic). Empty values (`null`, `""`, `[]`, `{}`, a list of only blank strings) never win; `0` and `false` are values.

Built-in sources: `lutris` (priority 100; `playtime`, `last_played`; zero playtime with no last-played
time is unknown) and `disk-size` (priority 90; `disk_size` of the install folder, no value when the
folder is missing or its top folder cannot be read; links are not followed and hard links count once, as
`du` does; a subfolder that cannot be read, or a scan stopped after 5 s or 300000 entries, gives "at least
N" with the reason, and a stopped scan is kept for 6 hours).

## 5. Environment and files

Passed: `PATH HOME LANG TZ LC_*`, `XDG_*` except `XDG_RUNTIME_DIR`, `XDG_SESSION_*` and `XDG_VTNR`, then the host's:
`LCO_EXT_ID LCO_EXT_API=1 LCO_EXT_DIR LCO_EXT_DATA_DIR LCO_EXT_CACHE_DIR LCO_LOCALE`, then `[run.env]`.
Everything else is removed.

| Path | Meaning |
|---|---|
| `~/.local/share/lutris-console/extensions/<id>/` | installed extension (wins over the shipped folder with the same id) |
| `$LCO_EXTENSIONS_DIR` (colon separated) | development folders, win over both |
| `~/.local/share/lutris-console/state.db` | consent, enable state, reliable events, `host.state`, library records |
| `~/.cache/lutris-console/cache.db` | saved answers, brokered HTTP, `host.cache`, media index (disposable) |
| `~/.cache/lutris-console/media/<sha256>.<ext>` | media files |
| `~/.config/lutris-console/extensions/<id>.toml` | non-secret settings |
| `~/.config/lutris-console/secrets/<id>.toml` | secrets, only when "Store keys in a private file" is on (mode 0600, folder 0700) |
| `~/.local/share/lutris-console/ext-data/<id>/`, `~/.cache/lutris-console/ext-cache/<id>/` | your private folders |
| `$XDG_STATE_HOME/lutris-console/ext-logs/<id>.log` | your stderr |
| `$XDG_RUNTIME_DIR/lutris-console/ext-pids/<id>.pid` | process group and start time, for the sweep after a killed host |
| `$XDG_RUNTIME_DIR/lutris-console/host.lock` | an exclusive lock held by the one host that owns these folders. Only that host sweeps old process groups and migrates or recovers `state.db`; a second process (the `lco-ext` tool) opens `state.db` as it is, fails if it would need an upgrade, and `lco-ext list` opens it read-only |

Remove deletes the folder (not for a folder from `$LCO_EXTENSIONS_DIR`: that is your source, only the
host's data about it is forgotten), the settings file, secrets, saved answers (the cache's and the values stored for rules and badges, `field_value` rows of its id; the user's own values stay), and in one transaction
the `ext_state`, `ext_kv`, `ext_event_queue`, consent and (for a library source) library records; your
data folder stays unless you use `--purge` (the console's Remove always deletes it). Everything else starts from zero for a new package with the same id; a kept data folder is handed to it as it is, so use `--purge` when the id will be reused.

## 6. `lco-ext`

```
lco-ext [--root DIR] check <dir> [--json]
lco-ext [--root DIR] run <dir> --call METHOD [--params JSON] [--fixture FILE] [--setting K=V]... [--secret K=V]... [--secret-env K=VAR]... [--yes]
lco-ext [--root DIR] pack <dir> [-o FILE]
lco-ext [--root DIR] install <dir|file.lcox> [--yes]
lco-ext [--root DIR] remove <id> [--purge]
lco-ext [--root DIR] list [--json]      # read-only: opens state.db read-only, makes no cache.db, folder or lock
lco-ext [--root DIR] enable <id> [--yes]
lco-ext [--root DIR] disable <id>
```

Exit codes: 0 success, 1 failure (problems found, call failed, cancelled), 2 usage. `check` and
`run` print problems as `error|warning|info: <path>: <message>`. `run` never uses the network (a URL
not in the fixture is an error) and uses a private scratch folder that it deletes. `install` shows the
consent screen, installs only after yes (or `--yes`), grants consent and enables. `pack` leaves out hidden
files, `__pycache__`, `.pyc` files and every symbolic link, and prints each of them as `left out: <path>`.

## 7. The host library

`lco_ext::ExtHost` is what the console links. Cheap to clone, `Send + Sync`.

| Area | Calls |
|---|---|
| Start | `ExtHost::new(HostConfig)`, `shutdown()`, `start_app_start_extensions()` |
| Discovery | `rescan()`, `poll()` (or `Policy.watch`), `list()`, `info(id)`, `shadowed()` |
| Consent and state | `consent_screen(id)`, `grant_consent(id)`, `enable(id)`, `disable(id)` |
| Install | `stage_install(path)` returns a `Staged` (drop it to cancel), `finish_install(staged)`, `remove(id, purge)` |
| Settings | `settings_form(id)` (`FormRow`s for the theme's Forms), `set_setting`, `clear_secret`, `press_button`, `set_store_keys_in_file`, `secure_storage_available` |
| Metadata | `game_metadata(&GameRef, network, cancel)` returns merged fields with provenance, media, discovered ids and a status per source; `register_builtin_source`, `metadata_sources`, `field_registry` |
| Scheduling | `select_game(game, network, done)` (600 ms dwell, cancels the previous), `prefetch(priority, game, done)` |
| Media | `fetch_media(ext, game_key, role, ordinal, media_ref)` (call on a worker), `saved_media(game_key)` |
| Actions | `actions_for(group, game, fields)`, `dynamic_actions(game)`, `invoke_action(id, game, input, cancel)` |
| Library | `library_refresh(ext, refresh)`, `library_games(source)` |
| Achievements, panels | `achievements(ext, game, network)` (one summary per game: another extension's replaces it only when it ranks higher in `source_order`), `panel(ext, panel_id, game, network)` |
| Events | `emit_game_stopped(game, session)` (reliable), `emit(event, params)`, `emit_game_starting(game, action_id)`, `deliver_queued(ext)` |
| To the app | `on_event(cb)` / `drain_events()`: toasts, progress, library invalidations, crashes, disabled, changed |
| Low level | `call(ext, method, params, timeout, cancel)` |

Trait (`registry`): `MetadataSource` (the `ActionProvider` and `LibrarySource` traits planned in
phase 3 were not built); the process adapter and the
two built-in sources implement the same `MetadataSource`, so the merge, the cache and the UI never
branch on which one answered.

`lco-state` supplies `game_identity` keys (`g1-` plus 16 hex characters, new on id reuse, kept when ids
are renumbered), the ext tables and the helpers the console's own tables need.

## 8. What is verified

`cargo test -p lco-ext -p lco-state` (the counts change with every round; run it to see them). Areas:
protocol fuzz (bad JSON, binary garbage, arrays and batches, oversize and flood, unknown methods and
notifications, cancel, in-flight cap), timeouts and kill, crash loops (the tests use shortened backoff delays; the real schedule is in protocol.md section 12),
grandchildren killed on disable, crash and remove, kill-on-host-exit and the startup sweep (a real
`kill -9` of the CLI), permission denial for each broker, secrets never in logs, caches, `state.db`,
`initialize` or settings files, cache and offline, install, update, remove and reinstall with the host
running, hostile packages, the example extension end to end.

Not verified: the Secret Service backend against a real KWallet or GNOME Keyring (it is tested against a stand-in service on a private bus); behaviour under a real desktop session (the
extension manager screen is built by the migration agent); long-running behaviour over days; Windows or
macOS (Linux only).

## 9. Differences from protocol.md (additive or clarifying)

* The folder watch polls a fingerprint of the extension folders (file names, sizes, mtimes) every 10 seconds
  in the app (`Policy.watch`; its default is `None`: the folders are then read on `rescan` only), instead of
  inotify with a 500 ms debounce. Only a change to `extension.toml` or a source file restarts a running
  extension. Same effect, no extra crate.
* An installed folder must be named like the id (protocol 1), and a source folder with another name
  (the example is `hello-metadata`) is accepted by `check`, `run`, `pack` and `install` and installed as
  `<id>`. Copying the example by hand needs the folder renamed to its id.
* Secure storage is the Secret Service (`secret_service.rs`), or the opt-in 0600 file (a switch on the
  extension's settings page) when no keyring answers. Keys of a user folder that replaces a shipped extension are stored as `<id>@user`.
* `cache.db` gets one extra table, `ext_private_cache`, for `host.cache.*`; the shipped
  `cache-0001.sql` is untouched.
* `host.exec` refuses an argument that starts with `-` unless it has the shape of a plain option
  (`-a`, `--long`, `--long=value`); everything after a bare `--` is data. The declarative `command` action
  refuses a placeholder that expands to something starting with `-` before it reaches the extension's argv.
* Short field names in `metadata.get` answers are accepted for the extension's own `[[field]]` ids.
* Changing a non-secret or secret setting drops the extension's saved answers (not brokered HTTP).

## 10. Which host methods block

Call these from a worker thread, never from the UI thread: `call`, `invoke_action`,
`dynamic_actions`, `emit_game_starting` (up to 5 s), `deliver_queued`, `start_ext`, `enable`,
`disable`, `remove`, `rescan`, `install`, `set_setting`, `settings_form` (a secret store may wait for
the keyring), `shutdown` and `ExtHost::new`. `info`, `list`, `is_running`, `consent_screen`,
`drain_events` and `state_notice` do not wait for an extension.

## 11. Keys that work today

| Key | Works today |
|---|---|
| `[metadata] fields, match, rate_per_s` | yes |
| `[library] source_id` | yes (listing; launching is phase 8) |
| `[library] watch`, `refresh_s` | reserved, not used |
| `[[panel]]` | declared only |
| `[[badge]]` `key, label, icon, kind` | a badge with a `rule` (protocol 1.1) is handed to the app's rule engine (section 12); without a rule, declared only |
| `protocol_min`, `[[field]] groupable`, `[[badge]] tone, importance, scope, description, rule` | yes, protocol 1.1 (section 12) |
| `[[field]]` and `[[badge]]` caps (40 fields, 20 badges, badge key pattern, label lengths) | yes, one error line per manifest (section 12) |
| `[permissions] network, fs_read, fs_write, spawn, launch, events, game_paths, lutris_write` | yes (some consent-level only, see protocol.md section 9) |
| `[limits]` | yes |
| `[run] sandbox` | yes, with bubblewrap |

## 12. Protocol 1.1 (phase 4): status of each part

Facts about the **code after phase 4, M1** (branch `phase4-ext`). The text is [protocol.md](protocol.md) sections
2.1 to 2.4, 9.1 and 13. The table tells what the host reads, checks and hands on. The console of 0.4.0 does not show fields, groups and badges
of extensions yet ([README.md](README.md) lists what it uses).

| Part | Host (phase 4, M1) |
|---|---|
| `groupable` on `[[field]]` | read; the host declares the field through `lco_base::ExtFieldSource` (`ExtFieldDecl.groupable`) and the app lists it in the Group menu |
| `filterable` or `groupable` `list` field | refused with one error line "list fields cannot be filtered yet", the same line in `lco-ext check` |
| Declarative badge `rule`, `tone`, `importance`, `scope`, `description` | read; a badge with a rule is handed to the app (`ExtHost::ext_badges`), whose rule engine shows it on the games the rule matches; a badge without a rule is never shown; a rule that names a field outside the extension's own filterable fields and `core.*`, `play.*`, `state.*`, `lutris.*` is refused at load; two badges with one key are refused |
| `protocol_min` | a minor above 1.1 is refused as "needs a newer app"; `lco-ext check` warns when `protocol_min` needs 1.1 and `min_host` is missing or lower than `PROTOCOL_1_1_MIN_HOST` |
| `min_host` | enforced: refuses a manifest above the host version (unchanged) |
| Caps | one error line per manifest, "(and N more over a limit)" when there are several |
| The app's own question window | the host builds each question (`consent::ExtQuestion`): the app's title, "From <name>", the permission lines, and extension text through `consent::ext_text` (cleaned, then at most 6 lines and 300 characters); for consent that text is "by <author>" and then the summary; a `host.ui.prompt` of kind `confirm` reaches the window with its title and body cut by the same rule (`consent::prompt_text`: the title one line, title and body together 6 lines and 300 characters) and without the extension's `choices` and `default`, while `choose` and `input` keep title 100 and body 2000; a setting asks when its declared type is `path` or unknown (`FormRow.asks_confirm`) |
| `initialize` sends `protocol` | `1.1` |
| Values in `field_value` | checked against the field's registry kind before they are stored (5.4); a wrong shape is not stored, and a tier and the core `controller_support` chip are stored as their lower-case key. Every answer the Details page shows from an extension that is on is kept there, also while it needs setup (a required setting or key missing): a fresh one at once, a saved one when the console's background lookup shows it and `field_value` has nothing as new. An extension that is off stores nothing new; its kept values rank at 0, on the Details page as in rules, so a source that is on wins. Removing the extension deletes them (the user's own values stay) |
| Example extension for 1.1 | `extensions/examples/hello-rules`, next to the 1.0 examples, with `protocol_min` and `min_host` |

## 13. Protocol 1.2 (the Nexus Mods work, slice 4): status of each part

The text is [protocol.md](protocol.md) sections 5 (`mods.summary`, `mods.open`), 6 (`host.downloads.*`,
`host.nexus.*`, `host.mods.update`), 7 (`downloads.done`), 8.6 and 13.

| Part | Host |
|---|---|
| kind `mods` | accepted by the schema; `initialize` must list `mods.summary` (a warning otherwise, as for the other kinds); `ExtHost::mods_extensions`, `mods_summary` (cached 120 s per game, cleaned by `mods_summary_clean`) and `mods_open` (cleaned like an action's result, `panel` kept) |
| `host.downloads.*`, `host.nexus.*`, `host.mods.update` | served through `HostConfig::work` (`host::WorkBridge`), which the console sets; without one every call is -32004; `downloads` and `nexus` are checked on the manifest's permissions (-32005), `host.mods.update` needs the kind; `host.nexus.*` is rate-limited per extension (4, then 1 a second: -32003) |
| permissions `downloads`, `nexus` | in the schema and `Permissions`; a consent line each (Medium); the canonical permission text carries them only when set, so older extensions keep their consent records |
| `downloads.done` | `ExtHost::emit_download_done`, to the extension that added the download alone (when it listed the event); not queued |
| `initialize` sends `protocol` | `1.2` (since 1.3: `1.3`) |
| Example extension for 1.2 | `extensions/examples/hello-mods` (kind mods, `downloads`, `nexus`, `game_paths`, `downloads.done`) |

## 14. Protocol 1.3 (the mod manager): status of each part

The text is [protocol.md](protocol.md) sections 3a, 5.8, 9 and 13.

| Part | Host |
|---|---|
| permission `game_files` | in the schema and `Permissions`; checked by the manifest reader (`steam:<appid>`, at most 8, kind `mods`); a High consent line that names the games; in the canonical permission text only when set |
| the game folders in the sandbox | `game_files::find` reads Steam's library list and the game's manifest; `common` and the prefix are bound read-write, the other games are covered by empty read-only folders. `steamapps/common` is bound as a whole because a hard link cannot cross two bind mounts |
| `mods.list`, `mods.act`, `mods.install` | `ExtHost::mods_manager`, `mods_dir`, `mods_list` (cleaned by `mods_list_clean`), `mods_act`, `mods_install`; the two changes are never retried after a crash |
| `host.progress` during a change | also handed to `WorkBridge::progress`, which the console draws as the bar on the list |
| Extension that uses 1.3 | `extensions/cyberpunk-mods` (it does not come with Foyer: `scripts/cyberpunk-mods.sh` puts it into the user's extensions folder; off until the user agrees) |
