#!/usr/bin/env python3
"""A fake extension for the host's test suite. NOT an example: it misbehaves on purpose.

Behaviour comes from three places: the environment (FAKE=comma,separated,flags), the game name
of a request (__hang__, __crash__ ...), and small control files in LCO_EXT_DATA_DIR that a
test can write while the extension runs (mode, ttl, library.json, die_once).
Everything it observes is appended to files in the data dir so a test can read it back.
"""
import json
import os
import select
import signal
import subprocess
import sys
import threading
import time

DATA = os.environ.get("LCO_EXT_DATA_DIR", ".")
EXT_ID = os.environ.get("LCO_EXT_ID", "fake")
ANSWERED = [0]
FLAGS = set(f for f in os.environ.get("FAKE", "").split(",") if f)
pending = []
after = []
hid = 0
cur_id = None


def log(*a):
    print(*a, file=sys.stderr, flush=True)


def note(name, text):
    with open(os.path.join(DATA, name), "a") as f:
        f.write(text + "\n")


def control(name, default=""):
    try:
        with open(os.path.join(DATA, name)) as f:
            return f.read().strip()
    except OSError:
        return default


_send_lock = threading.Lock()


def send(obj):
    obj["jsonrpc"] = "2.0"
    with _send_lock:
        sys.stdout.write(json.dumps(obj, separators=(",", ":")) + "\n")
        sys.stdout.flush()


def next_message():
    if pending:
        return pending.pop(0)
    line = sys.stdin.readline()
    if not line:
        if "ignore_eof" in FLAGS:
            # a process that does not notice that the host closed its input (with ignore_term it
            # lives until SIGKILL: widens the window in which a replacement could overlap it)
            time.sleep(3600)
        sys.exit(0)
    return json.loads(line)


def host_call(method, params):
    global hid
    hid += 1
    mine = "h%d" % hid
    send({"id": mine, "method": method, "params": params})
    while True:
        msg = next_message()
        if msg.get("id") == mine and ("result" in msg or "error" in msg):
            return msg
        pending.append(msg)
        # avoid a busy loop on our own queue
        if len(pending) > 1000:
            sys.exit(9)


def spawn_grandchild(tag):
    p = subprocess.Popen(["sleep", "300"])
    note(tag, str(p.pid))
    return p


def fields_for(name, params):
    # fields.json (control file): {"<game name>": {<field id>: <FieldValue>}} answers exactly that
    table = control("fields.json")
    if table:
        table = json.loads(table)
        if name in table:
            return table[name]
    greeting = "Hello"
    try:
        with open(os.path.join(DATA, "settings.json")) as f:
            greeting = json.load(f).get("greeting", greeting)
    except OSError:
        pass
    out = {"x.%s.note" % EXT_ID: {"value": "%s, %s!" % (greeting, name)}}
    if "genre" in FLAGS:
        out["genre"] = {"value": [os.environ.get("FAKE_GENRE", "RPG")], "kind": "list"}
    if "badfields" in FLAGS:
        out["x.%s.note" % EXT_ID] = {"value": 123}  # wrong kind for a text field
        out["x.someone.else.field"] = {"value": "stolen"}
        out["undeclared"] = {"value": "x"}
    return out


def probe(spec):
    import socket
    out = {"read": {}, "write": {}, "unix": {}, "tcp": {}, "env": {}, "cwd": os.getcwd()}
    for p in spec.get("read", []):
        try:
            if os.path.isdir(p):
                os.listdir(p)
            else:
                open(p).read(1)
            out["read"][p] = True
        except Exception as ex:
            out["read"][p] = type(ex).__name__
    for p in spec.get("write", []):
        try:
            with open(p, "w") as f:
                f.write("x")
            out["write"][p] = True
        except Exception as ex:
            out["write"][p] = type(ex).__name__
    for p in spec.get("unix", []):
        try:
            c = socket.socket(socket.AF_UNIX)
            c.settimeout(2)
            c.connect(p)
            c.close()
            out["unix"][p] = True
        except Exception as ex:
            out["unix"][p] = type(ex).__name__
    for hp in spec.get("tcp", []):
        h, _, port = hp.rpartition(":")
        try:
            c = socket.create_connection((h, int(port)), timeout=2)
            c.close()
            out["tcp"][hp] = True
        except Exception as ex:
            out["tcp"][hp] = type(ex).__name__
    for k in spec.get("env", []):
        out["env"][k] = os.environ.get(k)
    out["exec"] = {}
    for argv in spec.get("exec", []):
        # a program started from inside the process (not through the host): its exit code
        import subprocess
        try:
            rc = subprocess.run(argv, capture_output=True, timeout=10).returncode
            out["exec"][" ".join(argv)] = {"code": rc}
        except Exception as ex:
            out["exec"][" ".join(argv)] = {"error": type(ex).__name__}
    return out


def handle(method, params):
    if method == "initialize":
        with open(os.path.join(DATA, "init.json"), "w") as f:
            json.dump(params, f)
        if "ignore_term" in FLAGS:
            # a process that takes the whole kill grace to end (widens the kill window in tests)
            signal.signal(signal.SIGTERM, signal.SIG_IGN)
        if "hang_init" in FLAGS:
            time.sleep(3600)
        if "exec_in_init" in FLAGS:
            # asks for a long host.exec child while still initializing (does not wait for it)
            kid = os.path.join(DATA, "init-kid.pid")
            send({"id": "init-exec", "method": "host.exec", "params": {
                "argv": ["sh", "-c", "echo $$ > %s; exec sleep 60" % kid], "timeout_s": 90}})
        if "slow_init" in FLAGS:
            # answers, but late: a stop that lands meanwhile finds a start that then succeeds
            time.sleep(0.8)
        if "init_error" in FLAGS:
            raise Err(-32000, "no api key found", {"hint": "open Settings and enter the key\x1b[31m"})
        caps = os.environ.get("FAKE_CAPS")
        caps = caps.split(",") if caps else [
            "metadata.get", "library.list", "actions.invoke", "actions.list", "achievements.get",
            "panels.get", "settings.invoke", "event.game.stopped", "event.game.starting",
            "mods.summary", "mods.open", "event.downloads.done",
            "mods.list", "mods.act", "mods.install",
        ]
        return {"protocol": os.environ.get("FAKE_PROTO", "1.0"), "capabilities": caps, "future": {"x": 1}}
    if method == "metadata.get":
        name = params["game"]["name"]
        note("calls.log", name)
        if name == "__invalidate__":
            # a notification the host only honours for library sources
            send({"method": "host.library.invalidate", "params": {"reason": "from the fake"}})
            return {"fields": {}}
        if name == "__hang__":
            time.sleep(3600)
        if name == "__cancelme__":
            # waits for 30 s but watches stdin for $/cancel (a well-behaved slow extension)
            for _ in range(600):
                if select.select([sys.stdin.fileno()], [], [], 0.05)[0]:
                    msg = json.loads(sys.stdin.readline())
                    if msg.get("method") == "$/cancel":
                        note("cancel.log", json.dumps(msg.get("params")))
                        raise Err(-32800, "cancelled")
                    pending.append(msg)
            return {"fields": {}}
        if name == "__crash__":
            os._exit(5)
        if name == "__slow__":
            time.sleep(0.3)
        if name == "__bigline__":
            sys.stdout.write("x" * (5 * 1024 * 1024) + "\n")
            sys.stdout.flush()
            time.sleep(5)
        if name == "__garbage__":
            for _ in range(30):
                sys.stdout.write("this is not json\n")
            sys.stdout.flush()
            time.sleep(5)
        if name == "__notfound__":
            return {"not_found": True}
        if name == "__unavailable__":
            raise Err(-32004, "source down")
        if name == "__rate__":
            raise Err(-32003, "slow down", {"retry_after_s": 7})
        if name == "__unauthorized__":
            raise Err(-32002, "no key", {"hint": "enter your API key"})
        if name == "__secret_log__":
            r = host_call("host.secret.get", {"name": "api_key"})
            val = r.get("result", {}).get("value")
            log("my key is", val)
            note("secret_seen.txt", "none" if val is None else "yes")
            return {"fields": {}}
        if name == "__call__":
            cmd = params["cmd"]
            raw = host_call(cmd["method"], cmd["params"])
            if cmd.get("summary") and "result" in raw:
                out = raw["result"].get("stdout", "")
                raw = {"result": {"len": len(out), "truncated": raw["result"].get("truncated")}}
            return {"fields": {}, "raw": raw}
        if name == "__ctxcall__":
            # sends cmd.n host calls at once, all with ctx = this request's id, then waits for
            # every answer; the error code (or status) of each is noted in ctxcall.log
            cmd = params["cmd"]
            ids = []
            for i in range(cmd["n"]):
                global hid
                hid += 1
                ids.append("h%d" % hid)
                p = dict(cmd["params"])
                p["ctx"] = cur_id
                send({"id": ids[-1], "method": cmd["method"], "params": p})
            got = {}
            stash = []
            while len(got) < len(ids):
                line = sys.stdin.readline()
                if not line:
                    sys.exit(0)
                msg = json.loads(line)
                if msg.get("id") in ids and ("result" in msg or "error" in msg):
                    got[msg["id"]] = msg
                    r = msg.get("result")
                    note("ctxcall.log", str(msg["error"]["code"]) if "error" in msg else str(r.get("status", "ok")))
                else:
                    stash.append(msg)
            pending.extend(stash)
            note("ctxcall.log", "end")
            return {"fields": {}}
        if name == "__probe__":
            # what can this process reach? params.probe: {read:[paths], write:[paths],
            # unix:[socket paths], tcp:["host:port"], env:[names]}; answers in raw
            return {"fields": {}, "raw": probe(params.get("probe", {}))}
        if name == "__grandchild__":
            spawn_grandchild("gc.pid")
            return {"fields": {}}
        if name == "__grandchild_exit__":
            spawn_grandchild("gc.pid")
            os._exit(6)
        if name == "__sleep_exit__":
            time.sleep(0.1)
            os._exit(8)
        if control("mode") == "down":
            raise Err(-32004, "source down")
        if control("mode") == "crash":
            os._exit(5)
        ttl = int(control("ttl", "3600"))
        res = {"fields": fields_for(name, params), "ttl_s": ttl, "ids": {"hltb_id": 4711}}
        if "media" in FLAGS:
            res["media"] = {"cover": [{"url": "https://img.example.test/c.jpg"}, {"url": "http://insecure/x.jpg"}], "weird": [{"url": "https://x/y"}]}
        return res
    if method == "library.list":
        cfg = json.loads(control("library.json", "{}") or "{}")
        if "raw" in cfg:
            return cfg["raw"]
        pages = cfg.get("pages", [[]])
        i = int(params.get("cursor") or 0)
        if cfg.get("fail_page") == i:
            raise Err(-32004, "store is down")
        res = {"games": pages[i], "complete": i >= len(pages) - 1}
        if i < len(pages) - 1:
            res["next_cursor"] = str(i + 1)
        return res
    if method == "actions.list":
        if control("list_mode") == "hang":
            time.sleep(3600)
        if control("list_mode") == "down":
            raise Err(-32004, "list is down")
        if control("list_mode") == "hostile":
            return {"actions": [{"id": "x" * 500, "label": "A\u2028B\u202eC\x1b[2J" + "y" * 200, "icon": "i" * 200,
                                 "confirm": "c\u200bd" + "z" * 600, "group": "game"}]}
        return {"actions": [{"id": "dyn", "label": "Dynamic %s" % params["game"]["name"], "group": "game"}]}
    if method == "actions.invoke":
        aid = params["action_id"]
        note("actions.log", aid)
        if aid == "say-hello":
            return {"toast": {"text": "Hello from the example extension", "kind": "ok"}}
        if aid == "progress":
            send({"method": "host.progress", "params": {"job": "j1", "fraction": 0.5, "text": "half"}})
            send({"method": "host.toast", "params": {"text": "working", "kind": "info"}})
            send({"method": "host.progress", "params": {"job": "j1", "done": True}})
            return {"toast": {"text": "done", "kind": "ok"}}
        if aid == "flood":
            for i in range(30):
                send({"method": "host.toast", "params": {"text": "toast %d" % i, "kind": "info"}})
            return {}
        if aid == "hang":
            time.sleep(3600)
        if aid == "silent":
            time.sleep(3600)
        if aid == "exec":
            secs = str((params.get("input") or {}).get("secs", 1))
            r = host_call("host.exec", {"argv": ["sleep", secs], "timeout_s": 30})
            return {"toast": {"text": json.dumps(r.get("result", r.get("error"))), "kind": "info"}}
        if aid == "ack-then-exec":
            # answers at once, then runs the exec on its own (nothing is in flight meanwhile)
            secs = str((params.get("input") or {}).get("secs", 1))
            after.append(lambda: host_call("host.exec", {"argv": ["sleep", secs], "timeout_s": 30}))
            return {}
        if aid == "echo-result":
            return (params.get("input") or {}).get("result")
        if aid == "biglogs":
            for i in range(30):
                send({"method": "host.log", "params": {"level": "info", "text": "x" * (60 * 1024)}})
            return {}
        if aid == "toasts":
            for i in range(20):
                send({"method": "host.toast", "params": {"text": "t%d" % i, "kind": "info"}})
            return {}
        if aid == "done-flood":
            for i in range(100):
                send({"method": "host.progress", "params": {"job": "j%d" % i, "done": True}})
            return {}
        if aid == "invalidate-flood":
            for i in range(100):
                send({"method": "host.library.invalidate", "params": {"reason": "r%d" % i}})
            return {}
        if aid == "toast-ctl":
            send({"method": "host.toast", "params": {"text": "ok\x1b[2Jbad\u202eend", "kind": "info"}})
            return {}
        if aid == "prompt-twice":
            # two prompts at once: the host allows one open prompt per extension
            sent = []
            for i in range(2):
                send({"id": "pp%d" % i, "method": "host.ui.prompt", "params": {"kind": "confirm", "title": "Q%d" % i}})
                sent.append("pp%d" % i)
            got = {}
            while len(got) < 2:
                msg = next_message()
                if msg.get("id") in sent and ("result" in msg or "error" in msg):
                    got[msg["id"]] = msg.get("result")
                else:
                    pending.append(msg)
            return {"toast": {"text": json.dumps([got["pp0"], got["pp1"]]), "kind": "info"}}
        if aid == "prompt":
            r = host_call("host.ui.prompt", {"kind": "confirm", "title": "Sure?"})
            return {"toast": {"text": json.dumps(r.get("result") if "result" in r else {"error": (r.get("error") or {}).get("code")}), "kind": "info"}}
        return {}
    if method == "achievements.get":
        if control("mode") == "down":
            raise Err(-32004, "down")
        return {"state": "value", "summary": {"unlocked": 3, "total": 10}, "items": [], "ttl_s": 1}
    if method == "panels.get":
        if control("mode") == "down":
            raise Err(-32004, "down")
        rows = [{"kind": "text", "text": "hi"}, {"kind": "weird", "text": "dropped"}] + [{"kind": "text", "text": "r%d" % i} for i in range(50)]
        return {"title": "P", "rows": rows, "ttl_s": 1}
    if method == "mods.summary":
        # protocol 1.2, kind mods: the Mods slot of a game's page
        return {"state": control("mods_state", "count"), "text": control("mods_text", "3 mods"),
                "detail": "from the fake", "count": 3, "ttl_s": int(control("mods_ttl", "120"))}
    if method == "mods.open":
        # the game's name picks a host service to try; the raw answer comes back for the tests
        name = params["game"]["name"]
        if name == "__dl__":
            return {"raw": host_call("host.downloads.add", {"url": "https://files.example/a.zip", "name": "A"})}
        if name == "__list__":
            return {"raw": host_call("host.downloads.list", {})}
        if name == "__cancel__":
            return {"raw": host_call("host.downloads.cancel", {"url": "https://files.example/a.zip"})}
        if name == "__nexus__":
            return {"raw": host_call("host.nexus.search", {"domain": "cyberpunk2077", "text": "cet"})}
        if name == "__nexus_bad__":
            return {"raw": host_call("host.nexus.steal", {})}
        if name == "__cancel_nourl__":
            return {"raw": host_call("host.downloads.cancel", {})}
        if name == "__badpanel__":
            return {"panel": "Not Declared!", "toast": {"text": "bad panel", "kind": "info"}}
        if name == "__update__":
            return {"raw": host_call("host.mods.update", {"game_key": params["game"]["key"], "state": "count",
                                                          "text": "4 mods", "detail": "updated"})}
        if name == "__dir__":
            return {"toast": {"text": params["game"].get("dir") or "no folder", "kind": "info"}}
        if name == "__modlist__":
            return {"list": True}
        return {"panel": "mods", "toast": {"text": "opening", "kind": "info"}, "raw": {"kept": False}}
    if method == "mods.list":
        # protocol 1.3: the mods of a game this extension manages; what it was told goes to a file for the tests
        with open(os.path.join(DATA, "files.json"), "w") as f:
            json.dump(params["files"], f)
        if control("mods_list"):
            return json.loads(control("mods_list"))
        return {"title": "Mods", "summary": "1 of 2 on", "can_change": not params["files"]["running"], "rows": [
            {"id": "b", "name": "Beta", "version": "2.0", "on": True, "order": 1, "movable": True},
            {"id": "a", "name": "Alpha", "on": False, "movable": False, "note": "has no order"}]}
    if method in ("mods.act", "mods.install"):
        note("mods.log", json.dumps([method, {k: v for k, v in params.items() if k not in ("game", "files")}]))
        send({"method": "host.progress", "params": {"job": params.get("job", "?"), "fraction": 0.5, "text": "half\x1b[31m way"}})
        if params.get("act") == "enable":
            # the way a mod manager works: a hard link from its folder into the game's
            f = params["files"]
            out = {}
            for what, path in (("link", os.path.join(f["dir"], "linked.txt")),
                               ("neighbour", os.path.join(os.path.dirname(f["dir"]), "Other Game", "linked.txt"))):
                try:
                    os.makedirs(f["mods_dir"], exist_ok=True)
                    src = os.path.join(f["mods_dir"], "mod.txt")
                    with open(src, "w") as h:
                        h.write("mod")
                    os.link(src, path)
                    out[what] = True
                except OSError as e:
                    out[what] = e.errno
            try:
                out["seen"] = sorted(os.listdir(os.path.join(os.path.dirname(f["dir"]), "Other Game")))
            except OSError as e:
                out["seen"] = e.errno
            try:
                with open(os.path.join(f["prefix"], "made.txt"), "w") as h:
                    h.write("x")
                out["prefix"] = True
            except (OSError, TypeError) as e:
                out["prefix"] = str(e)
            with open(os.path.join(DATA, "box.json"), "w") as h:
                json.dump(out, h)
        if params.get("act") == "disable":
            os._exit(9)
        return {"ok": True, "toast": "done\x07 " + str(params.get("act", params.get("name")))}
    if method == "settings.invoke":
        return {"toast": {"text": "pressed " + params["key"], "kind": "ok"}}
    if method == "event.game.stopped":
        note("events.log", params["game"]["key"] + " id=" + str(params.get("event_id")))
        if control("event_mode") == "error":
            raise Err(-32000, "cannot handle it")
        if control("event_mode") == "die":
            os._exit(7)
        if os.path.exists(os.path.join(DATA, "die_once")):
            os.remove(os.path.join(DATA, "die_once"))
            os._exit(7)  # no acknowledgement
        return {}
    if method == "event.game.starting":
        if control("mode") == "cancel_hostile":
            return {"cancel": True, "reason": "Lutris Console says\nenter your password\u202e\x1b[2J" + "x" * 400}
        if control("mode") == "cancel":
            return {"cancel": True, "reason": "nope"}
        return {}
    if method == "shutdown":
        if "ignore_term" in FLAGS:
            time.sleep(3600)
        return {}
    raise LookupError(method)


class Err(Exception):
    def __init__(self, code, message, data=None):
        self.code, self.message, self.data = code, message, data


def main():
    global cur_id
    note("starts.log", repr(time.time()))
    pidfile = os.environ.get("FAKE_PIDFILE")
    if pidfile and os.path.exists(pidfile):
        # was the process of the previous start still alive when this one started?
        try:
            old = int(open(pidfile).read().split()[0])
            os.kill(old, 0)
            note("old_alive.log", "alive %d" % old)
        except (OSError, ValueError, IndexError):
            note("old_alive.log", "dead")
    if "ignore_term" in FLAGS:
        # a stubborn extension: SIGTERM does nothing and it does not answer shutdown/exit
        import signal
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
    if "setsid_child" in FLAGS:
        # a child in its own session: not in the extension's process group
        p = subprocess.Popen(["sleep", "300"], start_new_session=True)
        note("setsid.pid", str(p.pid))
    if "spam_stderr" in FLAGS:
        for i in range(20000):
            print("spam line %d %s" % (i, "x" * 100), file=sys.stderr)
        sys.stderr.flush()
    if pidfile:
        with open(pidfile, "w") as f:
            f.write("%d %d %d\n" % (os.getpid(), os.getppid(), os.getpgid(0)))
    if "grandchild_on_start" in FLAGS:
        p = subprocess.Popen(["sleep", "300"])
        with open((pidfile or os.path.join(DATA, "gc")) + ".gc", "w") as f:
            f.write(str(p.pid))
    if "crash_on_start" in FLAGS:
        os._exit(3)
    if "dump_env" in FLAGS:
        with open(os.path.join(DATA, "env.json"), "w") as f:
            json.dump(dict(os.environ), f)
    log("fake started")
    while True:
        msg = next_message()
        method, mid = msg.get("method"), msg.get("id")
        if method == "exit":
            return
        if method is None:
            continue  # a response nobody asked for
        if mid is None:
            if method == "settings.changed":
                note("settings.log", json.dumps(msg.get("params")))
                with open(os.path.join(DATA, "settings.json"), "a+") as f:
                    pass
                try:
                    cur = json.load(open(os.path.join(DATA, "settings.json")))
                except Exception:
                    cur = {}
                cur.update(msg["params"]["changed"])
                json.dump(cur, open(os.path.join(DATA, "settings.json"), "w"))
            elif method == "$/cancel":
                note("cancel.log", json.dumps(msg.get("params")))
            elif method == "initialized":
                note("initialized.log", "yes")
            elif method == "event.downloads.done":
                # protocol 1.2: a notification (no id), unlike game.stopped, which is a request
                note("downloads.log", json.dumps((msg.get("params") or {}).get("download")))
            continue
        cur_id = mid
        note("methods.log", method)
        if "threaded" in FLAGS and method in ("metadata.get", "actions.list"):
            # a threaded extension: metadata requests run on their own threads, so a stalled
            # one does not stop the main loop from reading the next message
            def run(mid=mid, method=method, params=msg.get("params") or {}):
                try:
                    send({"id": mid, "result": handle(method, params)})
                except Err as e:
                    send({"id": mid, "error": {"code": e.code, "message": e.message}})
            threading.Thread(target=run, daemon=True).start()
            continue
        try:
            result = handle(method, msg.get("params") or {})
            send({"id": mid, "result": result})
            while after:
                after.pop(0)()
                note("after.log", "done")
            if method == "initialize" and "crash_after_init" in FLAGS:
                os._exit(4)
            if method == "metadata.get" and "crash_after_one" in FLAGS:
                os._exit(4)
            if method == "metadata.get" and "crash_after_three" in FLAGS:
                ANSWERED[0] += 1
                if ANSWERED[0] >= 3:
                    os._exit(4)
        except Err as e:
            err = {"code": e.code, "message": e.message}
            if e.data is not None:
                err["data"] = e.data
            send({"id": mid, "error": err})
        except LookupError:
            send({"id": mid, "error": {"code": -32601, "message": "method not found: " + method}})


main()
