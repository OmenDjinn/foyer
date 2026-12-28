#!/usr/bin/env python3
"""Hello Rules: the example extension of protocol 1.1 (docs/extensions/protocol.md 2.1 to 2.4).

It answers metadata.get from the game's name alone (no network): how many letters, a size
class, whether the name is short, and its words. The host stores these values, so filters,
groups, smart playlists and the badges of extension.toml work offline over them. The badges
need no code here: their rules are in the manifest. Print logs to stderr, never to stdout.
"""
import json
import sys

ID = "x.dev.example.hello-rules."


def send(msg):
    msg["jsonrpc"] = "2.0"
    sys.stdout.write(json.dumps(msg, separators=(",", ":")) + "\n")
    sys.stdout.flush()


class UnknownMethod(Exception):
    """Only for a method this extension does not implement (answered -32601)."""


class InvalidParams(Exception):
    """Bad params (answered -32602)."""


def facts(name):
    """What we know about a name. A name with no letters gives no fields: unknown, never 0."""
    letters = sum(1 for c in name if c.isalpha())
    if letters == 0:
        return {}
    size = "short" if letters <= 8 else ("medium" if letters <= 20 else "long")
    return {
        ID + "letters": {"value": letters},
        ID + "size_class": {"value": size},
        ID + "short_name": {"value": letters <= 8},
        ID + "words": {"value": [w for w in name.split() if w][:50]},
    }


def handle(method, params):
    if method == "initialize":
        return {"protocol": "1.1", "capabilities": ["metadata.get"]}
    if method == "metadata.get":
        game = params.get("game")
        if not isinstance(game, dict) or not isinstance(game.get("name"), str):
            raise InvalidParams("missing game.name")
        fields = facts(game["name"])
        if not fields:
            return {"not_found": True}
        return {"fields": fields, "ttl_s": 3600}
    if method == "shutdown":
        return {}
    raise UnknownMethod(method)


for line in sys.stdin:
    try:
        msg = json.loads(line)
        if not isinstance(msg, dict):
            raise ValueError("not an object")
    except ValueError:
        send({"id": None, "error": {"code": -32700, "message": "parse error"}})
        continue
    method, mid = msg.get("method"), msg.get("id")
    if method == "exit":
        break
    if method in ("initialized", "settings.changed", "$/cancel") or method is None:
        continue
    try:
        result = handle(method, msg.get("params") or {})
        if mid is not None:
            send({"id": mid, "result": result})
    except UnknownMethod:
        if mid is not None:
            send({"id": mid, "error": {"code": -32601, "message": "method not found: " + method}})
    except InvalidParams as e:
        if mid is not None:
            send({"id": mid, "error": {"code": -32602, "message": str(e)}})
    except Exception as e:  # a bug of ours is -32603 with its message
        print("error in", method, repr(e), file=sys.stderr)
        if mid is not None:
            send({"id": mid, "error": {"code": -32603, "message": "%s: %r" % (method, e)}})
