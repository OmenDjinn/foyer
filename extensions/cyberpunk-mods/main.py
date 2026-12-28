#!/usr/bin/env python3
"""Cyberpunk Mods: the console's mod manager for Cyberpunk 2077 (docs/extensions/protocol.md 5.8).

This thread reads the requests. The list, the slot and the page's door are answered from the disk at once; changes go one
after another to the worker, which runs the engine. Logs go to stderr, never stdout."""
import json
import os
import queue
import sys
import threading
import time
import traceback

sys.dont_write_bytecode = True

from engine import Cancelled, EngineError
from shelf import Shelf, rows
from work import NotNow, Refused, Work, guard, plain

APPID = "1091500"
UNAVAILABLE, CANCELLED, NO_METHOD, BAD_PARAMS, INTERNAL = -32004, -32800, -32601, -32602, -32603
# "not now" (UNAVAILABLE) lets the console try a downloaded file again later; this one is a no for good
REFUSED = BAD_PARAMS
KEEP_ENGINE_S = 15  # the next change right after this one starts at once
BEAT_S = 8  # a silent extension is stopped after 60 s

out = threading.Lock()
jobs = queue.Queue()
gone = set()
waiting = 0
now = {"fraction": 0.0, "text": "", "job": ""}


def send(msg):
    msg["jsonrpc"] = "2.0"
    line = json.dumps(msg, separators=(",", ":")) + "\n"
    with out:
        sys.stdout.write(line)
        sys.stdout.flush()


def fail(id, code, message):
    send({"id": id, "error": {"code": code, "message": message}})


last_sent = 0.0


def tell(fraction, text, done=False):
    """The bar on the page, at most five times a second."""
    global last_sent
    now["fraction"] = fraction
    fresh = text is not None and text != now["text"]
    if fresh:
        now["text"] = text
    t = time.monotonic()
    if not (fresh or done or t - last_sent > 0.2):
        return
    last_sent = t
    send({"method": "host.progress", "params": {"job": now["job"], "fraction": round(fraction, 3), "text": now["text"],
                                                "done": done}})


def beat():
    while True:
        time.sleep(BEAT_S)
        if now["job"] and time.monotonic() - last_sent > BEAT_S - 1:
            send({"method": "host.progress", "params": {"job": now["job"], "fraction": round(now["fraction"], 3),
                                                        "text": now["text"]}})


def folders(p):
    f = p.get("files") if isinstance(p.get("files"), dict) else {}
    if not isinstance(f.get("dir"), str) or not isinstance(f.get("mods_dir"), str):
        raise Refused("The game's folder was not found.")
    return {"dir": f["dir"], "mods_dir": f["mods_dir"], "prefix": f.get("prefix") or "", "build": str(f.get("build") or ""),
            "updating": bool(f.get("updating")), "running": bool(f.get("running")),
            "prefix_busy": bool(f.get("prefix_busy"))}


def the_list(p):
    f = folders(p)
    shelf = Shelf(f["mods_dir"])
    all_rows = rows(shelf, f["dir"])
    notes = shelf.notes()
    notice, can = "", True
    try:
        guard(f)
    except Refused as e:
        notice, can = str(e), False
    ons = sum(r["on"] for r in all_rows)
    if can and not waiting:
        if notes.get("in") and notes.get("build") and f["build"] and notes["build"] != f["build"]:
            notice = "The game was updated. Put the mods in again, and look for newer mods if the game does not start."
        elif ons and notes.get("in") and notes.get("busy"):
            notice = "The last change was cut off. Put the mods in again."
        elif ons and not notes.get("in"):
            notice = "The mods that are on are not in the game yet. Put them in again."
    summary = "%d %s, %d on" % (len(all_rows), "mod" if len(all_rows) == 1 else "mods", ons) if all_rows else "No mods yet"
    return {"title": "Cyberpunk 2077 mods", "summary": summary, "notice": notice, "can_change": can, "rows": all_rows}


def slot(p):
    g = p.get("game") if isinstance(p.get("game"), dict) else {}
    if str((g.get("ids") or {}).get("steam_appid") or "") != APPID or not g.get("dir"):
        return {"state": "none"}
    order = Shelf(g["dir"].rstrip("/") + " Mods").order()
    if not order:
        return {"state": "ready", "text": "Add mods", "detail": "Nothing is added yet"}
    ons = sum(on for _, on in order)
    return {"state": "count", "count": len(order), "text": "%d %s" % (len(order), "mod" if len(order) == 1 else "mods"),
            "detail": "%d on" % ons}


def worker():
    global waiting
    work = Work(tell)
    while True:
        try:
            m = jobs.get(timeout=KEEP_ENGINE_S if work.engine else None)
        except queue.Empty:
            work.close()
            continue
        id, p = m["id"], m["params"]
        now.update(job="mods-%s" % id, text="", fraction=0.0)
        try:
            if id in gone:
                raise Cancelled()
            tell(0.0, "Getting ready")
            f = folders(p)
            os.makedirs(f["mods_dir"], exist_ok=True)

            def cancelled():
                return id in gone
            if m["method"] == "mods.act":
                toast = work.act(f, p.get("act"), p.get("id"), p.get("to"), cancelled)
            else:
                toast = work.install(f, str(p.get("path") or ""), str(p.get("name") or ""), str(p.get("version") or ""),
                                     p.get("nexus") if isinstance(p.get("nexus"), dict) else {}, cancelled)
            answer = {"id": id, "result": {"ok": True, "toast": toast} if toast else {"ok": True}}
        except Refused as e:
            answer = {"id": id, "error": {"code": UNAVAILABLE if isinstance(e, NotNow) else REFUSED, "message": str(e)}}
        except Cancelled:
            answer = {"id": id, "error": {"code": CANCELLED, "message": "Stopped"}}
        except EngineError as e:
            print("engine:", e.code, e.message, file=sys.stderr, flush=True)
            answer = {"id": id, "error": {"code": UNAVAILABLE, "message": "The change did not work: %s." % plain(e.message)}}
        except OSError as e:
            traceback.print_exc()
            answer = {"id": id, "error": {"code": UNAVAILABLE, "message": "The change did not work: %s." % e.strerror}}
        except Exception:
            traceback.print_exc()
            answer = {"id": id, "error": {"code": INTERNAL, "message": "The change did not work."}}
        waiting -= 1
        gone.discard(id)
        tell(1.0, None, done=True)
        now["job"] = ""
        send(answer)


def handle(m):
    global waiting
    method, p = m.get("method"), m.get("params") or {}
    if method == "$/cancel":
        gone.add(p.get("id"))
        return
    if "id" not in m or method is None:
        return
    id = m["id"]
    try:
        if method == "initialize":
            r = {"protocol": "1.3", "capabilities": ["mods.summary", "mods.open", "mods.list", "mods.act", "mods.install"]}
        elif method == "shutdown":
            r = {}
        elif method == "mods.summary":
            r = slot(p)
        elif method == "mods.open":
            r = {"list": True}
        elif method == "mods.list":
            r = the_list(p)
        elif method in ("mods.act", "mods.install"):
            waiting += 1
            jobs.put({"id": id, "method": method, "params": p})
            return
        else:
            return fail(id, NO_METHOD, "unknown method")
        send({"id": id, "result": r})
    except Refused as e:
        fail(id, UNAVAILABLE, str(e))
    except Exception:
        traceback.print_exc()
        fail(id, INTERNAL, "The mods could not be read.")


def main():
    threading.Thread(target=worker, daemon=True).start()
    threading.Thread(target=beat, daemon=True).start()
    for line in sys.stdin:
        try:
            handle(json.loads(line))
        except ValueError:
            pass


if __name__ == "__main__":
    main()
