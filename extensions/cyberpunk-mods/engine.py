"""Amethyst Mod Manager as a child process: `AppRun headless --stdio`, JSON-RPC 2.0, one message a line."""
import json
import os
import queue
import subprocess
import threading
import time

# a request that takes longer than this has hung; jobs are polled, so they may take any time
ANSWER_S = 90
# how long one look at a job's events may wait; a cancel is noticed this fast
POLL_MS = 400


class EngineError(Exception):
    """`code` is the engine's own word for it ("installer_unsupported"), "" when it did not get that far."""

    def __init__(self, message, code="", data=None):
        super().__init__(message)
        self.message = message
        self.code = code
        self.data = data or {}


class Cancelled(Exception):
    pass


class Engine:
    def __init__(self, app, home, log):
        os.makedirs(os.path.join(home, "tmp"), exist_ok=True)
        # its settings and its scratch space stay on the game's disk: /tmp of the box is small
        env = {"HOME": home, "TMPDIR": os.path.join(home, "tmp"), "PATH": os.environ.get("PATH", "/usr/bin"),
               "LANG": "C.UTF-8", "USER": "foyer"}
        self.err = open(log, "w")
        try:
            self.p = subprocess.Popen([app, "headless", "--stdio"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                      stderr=self.err, text=True, bufsize=1, env=env, cwd=home)
        except OSError as e:
            self.err.close()
            raise EngineError("The mod engine did not start: %s" % e.strerror)
        began = time.monotonic()
        self.n = 0
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        try:
            self.call("system.handshake", protocol_version=1, client={"name": "foyer", "version": "1"})
        except EngineError:
            self.close()
            raise
        self.note("started, %.1f s" % (time.monotonic() - began))

    def note(self, text):
        """One line of ours between the engine's own in its log."""
        try:
            self.err.write("[foyer] %s\n" % text)
            self.err.flush()
        except (OSError, ValueError):
            pass

    def _read(self):
        for line in self.p.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def call(self, method, **params):
        self.n += 1
        try:
            self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
            self.p.stdin.flush()
            until = time.monotonic() + ANSWER_S
            while True:
                line = self.lines.get(timeout=max(0.1, until - time.monotonic()))
                if line is None:
                    raise EngineError("The mod engine stopped by itself.")
                m = json.loads(line)
                if m.get("id") == self.n:
                    break
        except queue.Empty:
            self.p.kill()
            raise EngineError("The mod engine did not answer.")
        except (OSError, ValueError):
            raise EngineError("The mod engine stopped by itself.")
        if "error" in m:
            raise error_of(m["error"])
        return m["result"]

    def job(self, method, on_event=None, cancelled=None, **params):
        """Starts a job and waits for its end. `cancelled()` true asks the engine to stop it."""
        began = time.monotonic()
        job = self.call(method, **params)["job"]["id"]
        seq, asked = 0, False
        while True:
            if cancelled and not asked and cancelled():
                asked = True
                try:
                    self.call("jobs.cancel", job_id=job)
                except EngineError:
                    pass  # past the point where it can be stopped: it runs to its end
            e = self.call("jobs.events", job_id=job, after=seq, wait_ms=POLL_MS)
            for ev in e["events"]:
                if on_event:
                    on_event(ev)
            seq = e["next_sequence"]
            if e["complete"]:
                break
        j = self.call("jobs.get", job_id=job)
        j = j.get("job", j)
        self.note("%s %s, %.1f s" % (method, j["state"], time.monotonic() - began))
        if j["state"] == "succeeded":
            return j.get("result") or {}
        if j["state"] == "cancelled":
            raise Cancelled()
        raise error_of(j.get("error") or {})

    def alive(self):
        return self.p.poll() is None

    def close(self):
        try:
            self.p.stdin.close()
            self.p.wait(10)
        except (OSError, subprocess.TimeoutExpired):
            self.p.kill()
            self.p.wait()
        self.err.close()


def error_of(e):
    """An answer's error keeps its name in `data.name`, a job's in `name`."""
    data = e.get("data") if isinstance(e.get("data"), dict) else {}
    details = data.get("details") or e.get("details")
    return EngineError(str(e.get("message") or "The mod engine could not do it."),
                       str(data.get("name") or e.get("name") or ""), details if isinstance(details, dict) else {})
