# Extension SDK guide

For authors of real extensions. The normative text is [protocol.md](protocol.md); numbers and
codes are collected in [reference.md](reference.md); a walk-through is [tutorial.md](tutorial.md).
This guide is the model in your head and the patterns that work. Most of what is stated here is
checked by tests in `crates/lco-ext/tests/` (reference.md section 8 lists the areas); what is not
tested says "not verified". Where this guide and the code disagree, the code wins.

## 1. The model

* **Out of process.** Your extension is a program. A crash, a hang or a leak cannot hurt the
  console. The host starts it lazily at the first call (or at app start with `start = "app-start"`),
  stops it after `idle_exit_s` idle seconds, and kills its whole process group when it must.
* **Declarative first.** Settings, fields, actions, badges and panels are data in `extension.toml`
  or in your answers. You never draw anything; every theme and the controller draw it.
* **The host owns what must not be yours.** Consent, secrets, the network allowlist, the cache,
  rate limits and what to show when you are down. You ask for these through `host.*` requests.
* **Launching and listing never wait for you.** Play works with every extension off, crashed or
  offline. Your answers are an enrichment.
* **Never made up.** If you do not know a value, leave it out. The UI hides it. A default is a lie.

## 2. Files

```
my-extension/                  # installed as ~/.local/share/lutris-console/extensions/<id>/
  extension.toml               # required
  main.py                      # whatever [run] command starts
  anything else it needs
```

Kinds: `library` (games), `metadata` (fields and media), `actions`, `achievements`, `panels`, `mods` (1.2: a mod manager for a game, see protocol.md 5; 1.3: with `game_files` it may change that game's files, protocol.md 5.8),
`events`. A kind that needs code needs a `[run]` section; `kinds = ["actions"]` with only
`open_url` or `command` actions needs none. `lco-ext check <dir>` tells you which rule you broke.

## 3. The wire in ten lines

One JSON object per line on stdin and stdout, UTF-8, JSON-RPC 2.0, no headers, no batches. The host
sends requests with integer ids; you may send requests with integer or string ids (`host.http` ...).
stderr is your log. Skeleton in any language:

```
loop:
  line = read_line(stdin)            # exit when stdin closes
  msg = parse_json(line)
  if msg.method == "initialize": answer {"protocol": "1.0", "capabilities": [...methods you implement...]}
  elif msg has id:                   answer {"result": ...} or {"error": {"code", "message"}}
  else:                              notification: handle or ignore (initialized, settings.changed, $/cancel)
  unknown method with an id          -> error -32601 (methods only: an unknown action id or bad params
                                        is -32602; any other bug is -32603 with the message; never
                                        answer -32601 for a method you listed, it turns that method off)
  unknown fields, notifications, events -> ignore
  "exit" notification                -> quit within 2 s
```

`capabilities` is the list of methods you really implement (`metadata.get`, `library.list`,
`actions.invoke`, `actions.list`, `achievements.get`, `panels.get`, `settings.invoke`,
`event.game.stopped` ...). The host calls only those. A listed method that answers `-32601` is turned
off for the session and shows a warning on your page.

Doing a host request from your program: write `{"jsonrpc":"2.0","id":"h1","method":"host.http",...}`,
then keep reading lines until the one with `"id":"h1"`; other requests that arrive meanwhile must
still be answered (a threaded program answers them on another thread; a simple one queues them, as
`extensions/tests/fake/main.py` does). Put `"ctx": <id of the request you are serving>` in the
params of `host.http` and `host.exec`: when the host cancels that request it then drops or kills the
call instead of leaving it in the rate limiter (protocol.md section 6).

Vendored libraries: put them in a folder inside your extension (conventionally `lib/`) and add it to
`sys.path` (or your language's equivalent) at the top of `main.py`. Library code runs in your process,
so a library that opens its own sockets does **not** go through `host.http`. In the sandbox (the
default where `bwrap` works) it simply fails: the box has an empty network, so only `host.http` reaches
out. Without the sandbox the library reaches the network and the allowlist, rate limit and offline mode
do not apply to it, so an extension that does this must say so in its summary. No host adapter for
libraries is built. A virtualenv does not start in the sandbox when its `python` links outside `/usr`
(the usual case: the box shows `/usr` and the extension folder only); bundle the libraries in a
folder as above, or use a program under `/usr`. Without the sandbox `command = ["venv/bin/python",
"main.py"]` is accepted (installing a `.lcox` refuses links, so build the venv after installing).

## 4. What the host guarantees you

| You | The host |
|---|---|
| are started in your own session and process group, working directory = your folder | kills the group (SIGTERM, 1 s, SIGKILL) on stop, crash, update, remove and exit; a `PR_SET_PDEATHSIG` kills you if the app is killed; a stale group from a killed app is swept at the next start |
| get `PATH HOME LANG LC_* TZ XDG_*` and `LCO_EXT_ID LCO_EXT_API LCO_EXT_DIR LCO_EXT_DATA_DIR LCO_EXT_CACHE_DIR LCO_LOCALE` | removes `XDG_RUNTIME_DIR`, `XDG_SESSION_*`, `DISPLAY`, `WAYLAND_DISPLAY`, `DBUS_*`, `SLINT_*`, other `LCO_*`, and every other variable (no ssh agent, no cloud keys). This is not isolation by itself: without the sandbox (section 9) you run as the user, and the session bus, the Wayland socket and the Secret Service stay reachable by their default paths; the sandbox removes them |
| write freely to `LCO_EXT_DATA_DIR` and `LCO_EXT_CACHE_DIR` | create them before your first call |
| answer `initialize` within `init_timeout_s` (5 s) | counts a timeout or an exit during `initialize` as a failure |
| answer requests within `request_timeout_s` (10 s; `library.list` 60 s; events 2 s) | sends `$/cancel` on a timeout (counts one failure per stall); kills you if a request sent after that one also gets no answer. Time you spend inside a `host.*` call is not held against you; a long-running action that is silent for 60 s is cancelled. A request you did not answer after a timeout or a cancel keeps its slot for up to 5 s or until you answer it |
| crash | restarts you after 1, 5, 30, 300 s, and after 5 failures in 10 minutes turns you off ("crashed"); the user turns you on again in Settings; a good answer resets the count |
| are slow or down | keep showing your last good value, marked stale, up to 30 days, and never replace it with an error or an empty answer |
| ask for the same game twice | answer from the cache while it is fresh (`ttl_s`) |

## 5. Metadata sources

`metadata.get` params: `game` (key, name, slug, runner, platform, store, installed, ids, year), `want`
(field and media ids it would like), `known` (ids found so far: `steam_appid`, `igdb_id` ...), `locale`.
Answer `{"fields": {...}, "media": {...}, "ids": {...}, "ttl_s": N}` or `{"not_found": true}`.

* **Field ids.** A core id (`genre`, `protondb_tier`, `hltb_main` ... see reference.md) or your own
  `x.<your-id>.<name>`, declared with `[[field]]` so the host knows its label and kind. You may return
  only ids listed in `[metadata] fields`; the host drops the rest with a log line.
* **Kinds.** Each value must fit its kind (`duration` is seconds, `date` is ISO, `rating` is 0 to 100,
  `url` must be https, `list` at most 50 strings, `text` at most 2000 characters). A value that does
  not fit drops that one field, not the answer.
* **Merging.** Per field the host takes the non-empty value of the source with the highest `priority`;
  ties go to the newest `as_of`; the user's own value beats everything; the losers stay visible as
  provenance. Your `x.*` fields have one owner: you. They are never merged with anyone's.
* **`match`.** Lists the ids you need (`steam_appid`, `gog_id`, `name`...). The host asks only when
  the game has one of them.
* **`ids`.** Ids you discover (a HowLongToBeat id) go in `ids` and are offered to the sources that run
  after you.
* **Errors that matter.** `-32001` not found (cached for `negative_ttl_s`), `-32002` unauthorized with
  `data.hint` ("Enter your API key", shown on your page, nothing cached; a value saved earlier still shows, stale), `-32003` rate limited
  (`data.retry_after_s`), `-32004` unavailable (the host shows its saved value). An error is never
  cached as "not found"; it is only remembered for 30 seconds to 5 minutes so the host does not ask
  again on every look.
* **Media.** Roles are `cover logo hero banner icon screenshot trailer snap manual`; return `https` URLs
  (or a local `path` inside your `fs_read` folders). The host downloads them through your network list;
  you do not.

## 6. Library sources

`library.list` returns pages of at most 500 records `{"id", "title", ...}`; `id` is stable per
source and never reused for another game. Send `next_cursor` until `complete: true`. The host
stores a **complete** scan only; a failed or partial scan changes nothing. A record that is not in
two complete scans in a row is flagged missing (still kept; never deleted automatically); if it comes
back it keeps its key. `host.library.invalidate` (notification) asks for a new scan soon. The host keeps the saved records in state.db (`library_record`, no ttl). Showing library-source games in the library and acting on `host.library.invalidate` are later phases (5 and 8): nothing lists them yet or starts the new scan. Launching them comes with
the Steam importer (phase 8): until then Play is disabled with the reason.

## 7. Actions, panels, achievements, events

* **Actions.** Static ones in `[[action]]` with `when` conditions (`runner`, `platform`, `store`,
  `installed`, `running`, `has_field`, `has_id`). `open_url` must be https; `{game.name}`,
  `{game.slug}`, `{game.ids.steam_appid}` are percent-encoded, and a placeholder the game has no
  value for makes the action unavailable rather than producing a broken URL. `command` actions run
  through the host (`spawn` permission, argv, no shell); a placeholder that would start with `-` in a
  positional argument is refused (put `--` before it in the template). `rpc` actions call
  `actions.invoke`; mark slow ones `long_running` and report with `host.progress`.
* **Panels.** `panels.get` returns up to 40 rows of kind `text kv bar image chip heading divider link
  button`. Unknown row kinds are dropped.
* **Achievements.** `achievements.get` returns `state` `value`, `none` or `signin`; unlock times are
  unix seconds in UTC; leave `rarity` out when unknown.
* **Events.** Subscribe in `[permissions] events`. `event.game.stopped` is a request and is
  *reliable*: it is stored first, redelivered after a crash or while you were off, and acknowledged
  by your `{}` answer. Be idempotent; you may see the same stop twice. `event.game.starting` can only
  cancel when you have the `launch` permission, within 2 s, never longer than 5 s for all extensions
  together; a timeout means go ahead.

## 8. Settings and secrets

Declare `[[setting]]` (types `toggle text number select multiselect secret path button section info`).
The user edits them in Settings with the theme's forms, with the on-screen keyboard and the
controller. `visible_if` is `key`, `!key`, `key == value` or `key != value`. `required = true`
keeps you unasked ("needs setup") until it has a value.

* Non-secret values arrive in `initialize` (`settings`, defaults applied) and as `settings.changed`.
  Changing a setting also drops your saved answers, so the new value shows.
* A `secret` is write-only for the user, stored by the host, **never** in `initialize`, a file in your
  folder, a log or a cache. You get the value with `host.secret.get` (only for secrets you declared) and
  `secrets_set` in `initialize` says which have a value. Once you hold it, you can send it anywhere your
  process can reach; the consent screen says so. Use `host.http` and the key stays inside the allowlist.
* If you print a secret to stderr or put it in `host.cache`/`host.state` or an answer, the host replaces it
  with `***` in logs and saved data (best effort; do not rely on it). The extension still holds the
  plaintext itself: the redactor protects what the host writes, not what your process does with the key.
  The log folder is `0700` and the log files `0600`.
* Secure storage is the system keyring (Secret Service: KWallet, GNOME Keyring). If none is running the
  user can turn on "Store keys in a private file" (a switch on your settings page; mode 0600 in a 0700
  folder, default off); otherwise the setting refuses the key ("Keys cannot be saved: no system keyring ...").

## 9. Permissions and the honest limit

Everything defaults to off. The consent screen lists them in plain words, high risk first, plus one
sentence that you run as a normal program with the user's rights.

| Key | Enforced by the host for | Not enforced |
|---|---|---|
| `network` | `host.http` and media downloads (exact name or `*.suffix`, https only, every redirect hop) | sockets you open yourself |
| `spawn` | `host.exec` (by program name, argv, no shell, `env` allowlist, output 4 MiB, killed on timeout and when you are stopped) | processes you start yourself, and what a spawned program does: `host.exec` children are not sandboxed, and `sh`/`python3`-like entries mean "can run any code" |
| `fs_read` `fs_write` | `host.exec` working directory, local media paths | files you read or write yourself |
| `launch` | whether `game.starting` can cancel | |
| `game_paths` | whether `dir`, `prefix`, `exe` are in game objects | |
| `events` | which events you get | |
| `lutris_write` | reserved for phase 4 | |

**The sandbox.** When `bwrap` works, your program runs in a bubblewrap box (protocol.md section
3a): read-only `/usr`, a private `/tmp`, your own folder (read-only) and data and cache folders,
the folders of `fs_read`/`fs_write`, and no network unless you declare `network`. Write only to
`LCO_EXT_DATA_DIR`, `LCO_EXT_CACHE_DIR` and `/tmp`. Do not look for the session bus, `$HOME`
or other extensions' files: they are not there. Start with a program under `/usr` or one you
ship in your folder; a virtualenv that links to an interpreter in `~` will not start. Test with
`lco-ext run` (it uses the sandbox too; `LCO_EXT_SANDBOX=off` runs it plain, to see whether a
problem is the box). Without `bwrap` none of this applies and the consent screen says so.

## 10. Testing

* Your stderr goes to `$XDG_STATE_HOME/lutris-console/ext-logs/<id>.log` (1 MiB per file, 3 files);
  `lco-ext run` prints the same lines. `lco-ext run` starts your program as you, in the bubblewrap sandbox when it works (see section 9), and
  asks before it starts it (`--yes` skips); only HTTP is faked.
* `lco-ext check <dir>` on every change.
* `lco-ext run <dir> --call metadata.get --params '...' [--fixture f.json] [--setting k=v] [--secret-env k=VAR | --secret k=-]` (`--secret k=value` puts the value on the command line, where `ps` shows it: throwaway test values only)
  makes the real handshake and one call, with HTTP answered from the fixture file. It prints what you
  logged to stderr.
* Misbehave on purpose: answer `-32004`, exit in the middle of a call, print garbage, hold the call for
  longer than `request_timeout_s`, and see that your page shows a sensible state. `extensions/tests/fake/main.py`
  does all of these and is how the host is tested.
* The host's suite (`cargo test -p lco-ext`) runs the example extension end to end; copy that test
  (`tests/install.rs`, `the_example_extension_end_to_end`) for yours.
* `extensions/examples/hello-rules`: protocol 1.1 (rule fields, a groupable field, declarative badges, `protocol_min` with `min_host`); it answers offline from the game name.

## 11. Checklist

- [ ] `id` and folder name equal; `version` semver; `api = "1"`.
- [ ] Only the permissions you need; every network name listed; no `*`.
- [ ] Every field you return is declared in `[metadata] fields` (and `[[field]]` when it is `x.*`).
- [ ] Unknown values are left out, never 0 or an empty string.
- [ ] Protocol 1.1 keys (`groupable`, declarative badge `rule`, `protocol_min`; protocol.md sections 2.1 to 2.4; the host reads them from phase 4, M1): if you use one, set `protocol_min = "1.1"` **and** `min_host`, because only `min_host` stops an older app.
- [ ] `ttl_s` on answers that are valid for a long time; `not_found` for "this game is not here".
- [ ] A key is a `secret` setting, read with `host.secret.get`, used through `host.http`.
- [ ] All network goes through `host.http`; logs go to stderr; stdout carries only JSON-RPC.
- [ ] Answers come within the timeouts; slow work is done in the background and answered later via the cache/`ttl_s`.
- [ ] `lco-ext check` clean; a `run` with a fixture passes; a crash test shows your page recovering.
