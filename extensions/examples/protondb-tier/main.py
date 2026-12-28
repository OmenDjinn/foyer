#!/usr/bin/env python3
"""ProtonDB Tier: a small network source (protocol 1.0). Docs: docs/extensions/tutorial.md

Every network request goes through host.http, so the allowlist, the rate limit and the cache of
the host apply. Test it without the network:
  lco-ext run extensions/examples/protondb-tier --call metadata.get \
    --params '{"game":{"name":"Elden Ring"},"known":{"steam_appid":"1245620"}}' \
    --fixture extensions/examples/protondb-tier/fixture.json
"""
import json
import sys


def send(msg):
    msg["jsonrpc"] = "2.0"
    sys.stdout.write(json.dumps(msg, separators=(",", ":")) + "\n")
    sys.stdout.flush()


queued = []  # requests that arrive while we wait for a host answer
host_id = 0


def next_message():
    if queued:
        return queued.pop(0)
    line = sys.stdin.readline()
    if not line:
        sys.exit(0)
    return json.loads(line)


def host_call(method, params, request_id):
    """Ask the host for something and wait for that answer (other requests are queued).

    `request_id` is the id of the request we are working on: it goes in `ctx`, so the host stops
    this call when that request is cancelled. A `$/cancel` for it ends the wait here.
    """
    global host_id
    host_id += 1
    mine = "h%d" % host_id
    send({"id": mine, "method": method, "params": dict(params, ctx=request_id)})
    while True:
        line = sys.stdin.readline()
        if not line:
            sys.exit(0)
        msg = json.loads(line)
        if msg.get("id") == mine and ("result" in msg or "error" in msg):
            return msg
        if msg.get("method") == "$/cancel" and (msg.get("params") or {}).get("id") == request_id:
            raise RpcError(-32800, "cancelled")
        queued.append(msg)


class UnknownMethod(Exception):
    pass


class RpcError(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code, self.message = code, message


def handle(method, params, request_id):
    if method == "initialize":
        return {"protocol": "1.0", "capabilities": ["metadata.get"]}
    if method == "metadata.get":
        appid = (params.get("known") or {}).get("steam_appid")
        # a Steam app id is digits only: never put anything else into the URL
        if not isinstance(appid, str) or not appid.isdigit():
            return {"not_found": True}
        r = host_call("host.http", {
            "url": "https://www.protondb.com/api/v1/reports/summaries/%s.json" % appid,
            "cache": {"ttl_s": 604800},
        }, request_id)
        if "error" in r:
            # -32004 and friends: the host shows its saved value
            raise RpcError(r["error"]["code"], r["error"]["message"])
        status = r["result"]["status"]
        if status == 404:
            return {"not_found": True}
        if status == 429:
            raise RpcError(-32003, "ProtonDB is rate limiting us")
        if status >= 400:
            raise RpcError(-32004, "ProtonDB answered %d" % status)
        tier = json.loads(r["result"]["body"])["tier"]
        return {
            "fields": {"protondb_tier": {"value": tier, "kind": "tier",
                                         "url": "https://www.protondb.com/app/%s" % appid}},
            "ttl_s": 604800,
        }
    if method == "shutdown":
        return {}
    raise UnknownMethod(method)


while True:
    msg = next_message()
    method, mid = msg.get("method"), msg.get("id")
    if method == "exit":
        break
    if method is None or mid is None:
        continue  # notifications and stray responses
    try:
        send({"id": mid, "result": handle(method, msg.get("params") or {}, mid)})
    except UnknownMethod:
        send({"id": mid, "error": {"code": -32601, "message": "method not found: " + method}})
    except RpcError as e:
        send({"id": mid, "error": {"code": e.code, "message": e.message}})
    except Exception as e:
        print("error in", method, repr(e), file=sys.stderr)
        send({"id": mid, "error": {"code": -32603, "message": "%s: %r" % (method, e)}})
