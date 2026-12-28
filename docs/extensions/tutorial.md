# Tutorial: your first extension

You will run the example, change it, add a network source with a test that needs no network,
package it and remove it. Every command below was run against this repository; the output shown
is what they print. You need `python3` (the example is Python; any language works) and a build of
the `lco-ext` tool:

```sh
cargo build -p lco-ext        # target/debug/lco-ext
export PATH="$PWD/target/debug:$PATH"
```

`lco-ext` takes a global `--root DIR` that puts every folder (extensions, data, cache, config,
state) under `DIR`, so install, list and remove below do not touch your real settings. **`run` is
different:** it starts the extension's program on your machine as you (in the bubblewrap sandbox when it works, plain otherwise), with its
permissions granted for that one run, and `host.exec` runs real programs (only the network is
answered from a fixture). It prints the permissions and a notice and asks first; `--yes` skips the
question. The extension's log lines are printed by `run`; the log file of an installed extension is
described in [sdk-guide.md](sdk-guide.md) section 10.

## 1. Look at the example

`extensions/examples/hello-metadata/` has two files.

`extension.toml` says who the extension is, what it can do and what it may touch:

```toml
id = "dev.example.hello-metadata"      # the folder is named like this once installed
name = "Hello Metadata"
version = "0.1.0"
api = "1"                              # extension API major
kinds = ["metadata", "actions", "events"]

[run]
command = ["python3", "main.py"]       # argv, never a shell string
idle_exit_s = 60                       # stopped after a minute without requests

[permissions]
network = ["store.steampowered.com"]   # host.http may reach only these names
events = ["game.stopped"]

[metadata]
fields = ["x.dev.example.hello-metadata.note"]   # what it may return
match = ["name"]                                  # asked only when the game has a name
priority = 10
ttl_s = 3600                                      # the host keeps an answer for an hour

[[field]]                              # declares the field: the host knows its label and kind
id = "note"                            # full id: x.dev.example.hello-metadata.note
label = "Hello note"
kind = "text"
```

plus a `greeting` setting, a `secret` setting, a declarative action (`open_url`) and an `rpc`
action (the program answers it). `main.py` is a loop: read a line, parse JSON, answer with one
line. Nothing else is needed. Print logs to stderr, never to stdout.

## 2. Check it

```sh
$ lco-ext check extensions/examples/hello-metadata
info: /id: the folder is called "hello-metadata"; it is installed as "dev.example.hello-metadata" (an installed folder must be named like the id)
ok: dev.example.hello-metadata 0.1.0 (metadata, actions, events)
```

`check` validates against the schema and the host's extra rules and prints every problem with
its field path. Try breaking it: set `api = "one"` and `kinds = ["weather"]` and run it again.
Each problem gets its own line (`error: /api: "one" does not match ...`), and the exit code is 1.

## 3. Run it without the app

```sh
$ lco-ext run extensions/examples/hello-metadata --call metadata.get \
    --params '{"game":{"key":"g1-0000000000000001","name":"Tetris Effect"}}' --setting greeting=Hi --yes
permission (Medium): Stores keys you enter; once it has a key it can send it anywhere its process can reach
permission (Low): Can contact store.steampowered.com
permission (Low): Is told when: game.stopped
note: run starts the extension on this machine as you, in the bubblewrap sandbox (set LCO_EXT_SANDBOX=off to run it plain), with the permissions above granted for this run only. host.exec runs real programs, outside any sandbox; only the network is answered from --fixture.
{
  "ms": 9,
  "result": {
    "fields": {
      "x.dev.example.hello-metadata.note": {
        "value": "Hi, Tetris Effect!"
      }
    },
    "ttl_s": 3600
  }
}
capabilities: actions.invoke, event.game.stopped, metadata.get
```

`run` starts the program the way the app does (own process group, the same environment and
timeouts), does the `initialize` handshake, makes your call, prints the result, then stops it.
It also prints the permission lines the user will see, the capabilities the program reported,
warnings and the last lines the program wrote to stderr. Calls to methods the program did not
list are refused before they reach it (`error ... does not implement library.list`).

## 4. Install it the way a user would

```sh
$ lco-ext pack extensions/examples/hello-metadata -o hello.lcox
hello.lcox: 2 files
$ lco-ext --root /tmp/try install hello.lcox
Hello Metadata 0.1.0 by Foyer
  Minimal example: one metadata field, one action, one event, one secret setting.
  [Medium] Stores keys you enter; once it has a key it can send it anywhere its process can reach
  [Low] Can contact store.steampowered.com
  [Low] Is told when: game.stopped
  This extension runs as a normal program with your user rights. The app limits what it does ...
Allow this extension and install it? [y/N]
```

That screen is what the app shows (Allow / Cancel, Cancel is the default and B). Nothing is
unpacked into its final place and nothing runs before you answer. With `--yes` it installs and
enables. `lco-ext list`, `disable <id>`, `enable <id>` and `remove <id>` do what they say. A console that is running follows `enable` and `disable` within about a second.
In the running app the same happens on the Extensions page, or by copying the folder into
`~/.local/share/lutris-console/extensions/` **under the id as its name**
(`dev.example.hello-metadata/`): no restart. `lco-ext install` does the renaming for you.

## 5. Add a source that uses the network

Say you want ProtonDB's tier. The finished result is the small example
[`extensions/examples/protondb-tier/`](../../extensions/examples/protondb-tier) (it has a fixture and
a test in `crates/lco-ext/tests/cli.rs`). To get there from the hello example, **replace** the
`[permissions]` and `[metadata]` tables of `extension.toml` (a table can appear only once) with:

```toml
[permissions]
network = ["www.protondb.com"]

[metadata]
fields = ["protondb_tier"]          # a core field id
match = ["steam_appid"]             # only asked for games that have a Steam id
priority = 50
rate_per_s = 1
```

and answer in `main.py`:

```python
if method == "metadata.get":
    appid = params.get("known", {}).get("steam_appid")
    r = host_call("host.http", {"url": "https://www.protondb.com/api/v1/reports/summaries/%s.json" % appid,
                                "cache": {"ttl_s": 604800}})        # the host caches and serves it offline
    if "error" in r:
        raise RpcError(r["error"]["code"], r["error"]["message"])    # -32004 etc.: the host shows its saved value
    if r["result"]["status"] == 404:
        return {"not_found": True}                                   # cached for a day
    tier = json.loads(r["result"]["body"])["tier"]
    return {"fields": {"protondb_tier": {"value": tier, "kind": "tier",
            "url": "https://www.protondb.com/app/%s" % appid}}, "ttl_s": 604800}
```

(`host_call` and `RpcError` are not in the hello example: copy `host_call` from
`extensions/examples/protondb-tier/main.py`, which writes a request with a string id and reads lines
until the response with that id arrives, and define `RpcError(code, message)` that your main loop
turns into an error answer.) Rules to remember:

* You never open the socket yourself. `host.http` enforces your `network` list (also on every
  redirect hop), caps size and time, rate-limits you and caches for you. A name that is not in
  your list gets error `-32005`.
* Return only what you really know. A field you leave out is "unknown" and the theme hides it. Never
  return `0`, `""` or `"None"` to mean "don't know".
* An API key goes in a `secret` setting, read with `host.secret.get`. Never hardcode a key.

## 6. Test it without the network

Write the answers the server would give in a fixture file and pass it to `run`:

```json
{"https://www.protondb.com/api/v1/reports/summaries/1245620.json": {"status": 200, "body": "{\"tier\": \"gold\"}"}}
```

```sh
lco-ext run my-ext --call metadata.get \
  --params '{"game":{"name":"Elden Ring"},"known":{"steam_appid":"1245620"}}' --fixture fixture.json --yes
```

`run` asks `Run it?` before it starts the program (`--yes` answers it; without a terminal it
refuses and says so).

A URL that is not in the fixture is an error that says so: `run` never uses the network. For the
host's own tests of the same behaviour see `crates/lco-ext/tests/broker.rs` (a local mock server).

## 7. A menu action and an event

A declarative action needs no code:

```toml
[[action]]
id = "pcgw"
label = "Open PCGamingWiki"
open_url = "https://www.pcgamingwiki.com/w/index.php?search={game.name}"   # values are percent-encoded
```

A program action is `rpc = true`; the host calls `actions.invoke` with `{"action_id", "game"}` and
you answer `{"toast": {"text": "Done", "kind": "ok"}}`. To react to a game stopping, list
`events = ["game.stopped"]` in `[permissions]` and handle `event.game.stopped`; answer `{}`. The
host stores that event before it delivers it and sends it again after a crash until you answer, so
a backup extension gets every stop at least once while the console runs (five tries, then the event is skipped).
An event name in `events` also needs its `event.<name>` capability in your `initialize` answer. Without it the host does not send you that event (a stored one uses up its five tries and is skipped), and nothing on the extension's page says so, so test that you get the event.

## 8. Clean up

```sh
$ lco-ext --root /tmp/try remove dev.example.hello-metadata
removed dev.example.hello-metadata
```

This stops the program (and everything it started), deletes the folder, its settings, its
secrets, its cached answers and everything it saved with the host (state, `host.state` values,
queued events, library records); `--purge` also deletes its data folder (without it, a new package with the same id gets that folder). A folder you point
`LCO_EXTENSIONS_DIR` at is your own source and is never deleted: only the host's data about it is
forgotten.

Next: [sdk-guide.md](sdk-guide.md).
