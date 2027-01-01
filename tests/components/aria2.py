"""A download with an aria2c, asked for the way Foyer does it (crates/lco-services/src/downloads/engine.rs): a port and a secret in its
own configuration file, the calls over JSON-RPC. aria2.py PROGRAM URL FOLDER LIMIT, for tests/components/run.sh."""
import json, os, socket, subprocess, sys, time, urllib.request

program, url, folder, limit = sys.argv[1:]
os.makedirs(folder, exist_ok=True)
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
conf = os.path.join(folder, "engine.conf")
with open(conf, "w") as f:
    f.write(f"rpc-listen-port={port}\nrpc-secret=for-this-test\nstate-dir={folder}/state\nincomplete-suffix=.part\n")
engine = subprocess.Popen([
    program, "--enable-rpc", "--rpc-listen-all=false", "--quiet=true", "--split=16", "--max-connection-per-server=16", "--min-split-size=1M",
    "--file-allocation=none", "--enable-dht=false", "--enable-dht6=false", f"--conf-path={conf}", f"--max-overall-download-limit={limit}", f"--dir={folder}",
])


def call(method, *args):
    body = json.dumps({"jsonrpc": "2.0", "id": "1", "method": method, "params": ["token:for-this-test", *args]}).encode()
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/jsonrpc", body, timeout=5) as r:
        return json.load(r)["result"]


try:
    for _ in range(80):
        try:
            print("aria2", call("aria2.getVersion")["version"])
            break
        except OSError:
            time.sleep(0.1)
    gid = call("aria2.addUri", [url])
    for _ in range(300):
        now = call("aria2.tellStatus", gid, ["status", "completedLength", "totalLength", "errorMessage"])
        if now["status"] in ("complete", "error", "removed"):
            break
        time.sleep(0.1)
    print(now)
    sys.exit(now["status"] != "complete")
finally:
    engine.kill()
    engine.wait()
