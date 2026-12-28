#!/usr/bin/env python3
"""Hello Metadata: the smallest useful Foyer extension (protocol 1.0).

The host starts this program with the extension folder as the working directory and talks
JSON-RPC 2.0 over stdin/stdout, one JSON object per line. Print logs to stderr, never to
stdout. Docs: docs/extensions/protocol.md
"""
import json
import sys

settings = {}


def send(msg):
    msg["jsonrpc"] = "2.0"
    sys.stdout.write(json.dumps(msg, separators=(",", ":")) + "\n")
    sys.stdout.flush()


class UnknownMethod(Exception):
    """Only for a method this extension does not implement (answered -32601)."""


class InvalidParams(Exception):
    """Bad params or an unknown id inside a method we do implement (answered -32602)."""


def plain_settings(d):
    """Setting values we can use: a secret arrives as a {"secret": true} marker, not a value."""
    return {k: v for k, v in (d or {}).items() if not isinstance(v, dict)}


def need(params, *path):
    """params[path...] or InvalidParams (-32602) when a part is missing."""
    cur = params
    for key in path:
        if not isinstance(cur, dict) or key not in cur:
            raise InvalidParams("missing " + ".".join(path))
        cur = cur[key]
    return cur


def handle(method, params):
    if method == "initialize":
        settings.update(plain_settings(params.get("settings")))
        return {
            "protocol": "1.0",
            "capabilities": ["metadata.get", "actions.invoke", "event.game.stopped"],
        }
    if method == "metadata.get":
        name = need(params, "game", "name")
        # Return only what you really know. Anything you leave out stays "unknown" in the UI.
        return {
            "fields": {
                "x.dev.example.hello-metadata.note": {
                    "value": "%s, %s!" % (settings.get("greeting", "Hello"), name)
                }
            },
            "ttl_s": 3600,
        }
    if method == "actions.invoke":
        action = need(params, "action_id")
        if action == "say-hello":
            return {"toast": {"text": "Hello from the example extension", "kind": "ok"}}
        # an unknown action id is bad params (-32602), not a missing method: -32601 would turn
        # the whole actions.invoke capability off
        raise InvalidParams("unknown action: " + str(action))
    if method == "event.game.stopped":
        print("game stopped:", need(params, "game", "key"), file=sys.stderr)
        return {}  # the reply is the acknowledgement
    if method == "shutdown":
        return {}
    raise UnknownMethod(method)


for line in sys.stdin:
    try:
        msg = json.loads(line)
        if not isinstance(msg, dict):
            raise ValueError("not an object")
    except ValueError:
        # a line that is not JSON-RPC: answer -32700 (id null) and carry on, never exit
        send({"id": None, "error": {"code": -32700, "message": "parse error"}})
        continue
    method, mid = msg.get("method"), msg.get("id")
    if method == "exit":
        break
    if method in ("initialized", "settings.changed", "$/cancel") or method is None:
        if method == "settings.changed":
            settings.update(plain_settings((msg.get("params") or {}).get("changed")))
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
    except Exception as e:  # a bug of ours (a missing key, say) is -32603 with its message, not -32601
        print("error in", method, repr(e), file=sys.stderr)
        if mid is not None:
            send({"id": mid, "error": {"code": -32603, "message": "%s: %r" % (method, e)}})
