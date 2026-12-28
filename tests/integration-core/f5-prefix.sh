#!/bin/sh
# Command prefix used by the F5 test: records that it ran, with its argv and environment,
# then runs the real command. Installed into the fixture by run.sh.
here=$(dirname "$0")
markers=${LGUI_MARKER_DIR:-$here/../markers}
mkdir -p "$markers"
python3 - "$markers" "$@" <<'PY'
import json, os, sys
d, argv = sys.argv[1], sys.argv[2:]
tmp = os.path.join(d, ".f5-prefix.tmp")
with open(tmp, "w") as f:
    json.dump({"kind": "ran", "argv": argv, "env": dict(os.environ)}, f)
os.replace(tmp, os.path.join(d, "f5-prefix.ran.json"))
PY
exec "$@"
