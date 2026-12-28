#!/usr/bin/env python3
"""Hello Mods: the example extension of protocol 1.2 (docs/extensions/protocol.md 5, 6 and 7).

A mod manager's round trip with nothing installed for real: the Mods slot of a game's page (mods.summary), its own page
(mods.open, panels.get), the game's most endorsed mods from Nexus Mods through the console's key (host.nexus.*), a file
into the console's download queue (host.downloads.add), the news that it ended (event.downloads.done) and the slot
refreshed (host.mods.update). The "installed" list is a JSON file in the data folder. Logs go to stderr, never stdout.
"""
import json
import os
import sys

DATA = os.environ.get("LCO_EXT_DATA_DIR", ".")
STORE = os.path.join(DATA, "installed.json")
pending = []
hid = 0


def send(msg):
    msg["jsonrpc"] = "2.0"
    sys.stdout.write(json.dumps(msg, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def next_message():
    if pending:
        return pending.pop(0)
    line = sys.stdin.readline()
    if not line:
        sys.exit(0)
    return json.loads(line)


def host_call(method, params):
    """A request to the host; the messages that arrive meanwhile wait their turn."""
    global hid
    hid += 1
    mine = "h%d" % hid
    send({"id": mine, "method": method, "params": params})
    while True:
        msg = next_message()
        if msg.get("id") == mine and ("result" in msg or "error" in msg):
            if "error" in msg:
                raise HostError(msg["error"].get("code", 0), msg["error"].get("message", ""))
            return msg["result"]
        pending.append(msg)


class HostError(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


class Err(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


def load():
    try:
        with open(STORE) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def save(table):
    tmp = STORE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(table, f)
    os.replace(tmp, STORE)


def mods_of(game_key):
    return load().get(game_key, [])


def summary(game_key):
    """What the slot says: a count when something is "installed", else ready."""
    mods = mods_of(game_key)
    done = [m for m in mods if m.get("state") == "done"]
    if done:
        return {"state": "count", "text": "%d mod%s installed" % (len(done), "" if len(done) == 1 else "s"),
                "detail": "%d on the way" % (len(mods) - len(done)) if len(mods) > len(done) else "Hello Mods keeps them",
                "count": len(done)}
    if mods:
        return {"state": "ready", "text": "%d on the way" % len(mods), "detail": "Hello Mods", "count": 0}
    return {"state": "ready", "text": "No mods yet", "detail": "Hello Mods can look on Nexus", "count": 0}


def tell_slot(game_key):
    s = summary(game_key)
    try:
        host_call("host.mods.update", {"game_key": game_key, "state": s["state"], "text": s["text"],
                                       "detail": s["detail"], "count": s["count"]})
    except HostError as e:
        print("hello-mods: host.mods.update: %s" % e.message, file=sys.stderr)


def nexus_game(game):
    """The game's page on Nexus Mods: the console's own match first, then by name."""
    try:
        g = host_call("host.nexus.game_of", {"game_key": game["key"]})
        if g.get("domain"):
            return g
        return host_call("host.nexus.game_of", {"name": game["name"]})
    except HostError as e:
        print("hello-mods: game_of: %s" % e.message, file=sys.stderr)
        return {}


def panel_rows(game):
    rows = []
    mods = mods_of(game["key"])
    rows.append({"kind": "heading", "text": "Installed (%d)" % len(mods)})
    for m in mods:
        rows.append({"kind": "kv", "label": m["name"], "text": {"done": "installed", "failed": "failed"}.get(m.get("state"), "downloading")})
    if not mods:
        rows.append({"kind": "text", "text": "Nothing yet. Pick one below: it goes through the console's download queue."})
    rows.append({"kind": "divider"})
    g = nexus_game(game)
    if not g.get("domain"):
        rows.append({"kind": "text", "text": "The game has no page on Nexus Mods that the console knows. Open it from the game's Options (Find mods on Nexus) first."})
    else:
        rows.append({"kind": "heading", "text": "Most endorsed on Nexus Mods (%s)" % g.get("name", g["domain"])})
        try:
            found = host_call("host.nexus.search", {"domain": g["domain"], "sort": "endorsed"})
            for m in found.get("mods", [])[:8]:
                rows.append({"id": "get:%s:%s" % (g["domain"], m["id"]), "kind": "link", "label": m["name"],
                             "text": "%s · %s" % (m.get("version", ""), m.get("author", ""))})
            if not found.get("mods"):
                rows.append({"kind": "text", "text": "Nexus Mods lists nothing for it."})
        except HostError as e:
            rows.append({"kind": "text", "text": "Nexus Mods did not answer: %s" % e.message})
    rows.append({"kind": "divider"})
    if mods:
        rows.append({"id": "clear", "kind": "button", "label": "Forget them all"})
    rows.append({"id": "queue", "kind": "button", "label": "Show my downloads (log)"})
    return rows


def get_mod(game, domain, mod_uid):
    """The mod's main file into the console's queue (a Premium member's link; a free member is told what to do)."""
    files = host_call("host.nexus.files", {"id": mod_uid}).get("files", [])
    main = [f for f in files if f.get("primary")] or [f for f in files if f.get("category") == "main"] or files
    if not main:
        return {"toast": {"text": "The mod has no file to take.", "kind": "warn"}}
    f = main[0]
    try:
        links = host_call("host.nexus.link", {"domain": domain, "file_id": f["id"]}).get("links", [])
    except HostError as e:
        return {"toast": {"text": e.message, "kind": "warn"}}
    if not links:
        return {"toast": {"text": "Nexus Mods gave no link.", "kind": "warn"}}
    name = f.get("name") or f.get("file_name") or "Nexus Mods file"
    r = host_call("host.downloads.add", {"url": links[0]["url"], "name": name, "detail": "Hello Mods · " + game["name"],
                                          "sub_dir": game["name"][:60]})
    table = load()
    table.setdefault(game["key"], []).append({"name": name, "url": r["url"], "state": "downloading"})
    save(table)
    tell_slot(game["key"])
    return {"toast": {"text": "Downloading %s" % name, "kind": "ok"}, "refresh": ["panels"]}


def handle(method, params):
    if method == "initialize":
        return {"protocol": "1.2",
                "capabilities": ["mods.summary", "mods.open", "panels.get", "actions.invoke", "event.downloads.done"]}
    if method == "mods.summary":
        s = summary(params["game"]["key"])
        s["ttl_s"] = 60
        return s
    if method == "mods.open":
        return {"panel": "mods"}
    if method == "panels.get":
        if params.get("panel_id") != "mods":
            raise Err(-32602, "no such panel")
        return {"title": "Hello Mods · " + params["game"]["name"], "rows": panel_rows(params["game"]), "ttl_s": 30}
    if method == "actions.invoke":
        aid = params.get("action_id", "")
        game = params["game"]
        if aid == "panel:mods:clear":
            table = load()
            table[game["key"]] = []
            save(table)
            tell_slot(game["key"])
            return {"toast": {"text": "Forgotten.", "kind": "ok"}, "refresh": ["panels"]}
        if aid == "panel:mods:queue":
            mine = host_call("host.downloads.list", {}).get("downloads", [])
            print("hello-mods: my downloads: %s" % json.dumps(mine), file=sys.stderr)
            return {"toast": {"text": "%d download%s of mine in the queue (see the log)." % (len(mine), "" if len(mine) == 1 else "s"), "kind": "info"}}
        if aid.startswith("panel:mods:get:"):
            _, _, _, domain, uid = aid.split(":", 4)
            return get_mod(game, domain, uid)
        raise Err(-32602, "unknown action")
    if method == "event.downloads.done":
        d = params.get("download", {})
        table = load()
        for key, mods in table.items():
            for m in mods:
                if m.get("url") == d.get("url"):
                    m["state"] = "done" if d.get("state") == "done" else "failed"
                    save(table)
                    tell_slot(key)
                    return {}
        return {}
    if method == "shutdown":
        return {}
    raise Err(-32601, "method not found: " + method)


while True:
    msg = next_message()
    if "method" not in msg:
        continue  # a late answer to a request of ours
    try:
        result = handle(msg["method"], msg.get("params") or {})
        if "id" in msg:
            send({"id": msg["id"], "result": result})
    except Err as e:
        if "id" in msg:
            send({"id": msg["id"], "error": {"code": e.code, "message": e.message}})
    except HostError as e:
        if "id" in msg:
            send({"id": msg["id"], "error": {"code": -32004, "message": "the console said: " + e.message}})
    except Exception as e:  # noqa: BLE001
        print("hello-mods: %r" % e, file=sys.stderr)
        if "id" in msg:
            send({"id": msg["id"], "error": {"code": -32603, "message": "internal: %s" % e}})
