#!/bin/bash
# runs inside the hidden session: timed checkpoint requests beside probe-inner.sh
D=$1; shift
( sleep 16; : > "$D/req-settled"; sleep 34; : > "$D/req-library"; sleep 34; : > "$D/req-scrolled"; sleep 62; : > "$D/req-idle60" ) &
exec "$@"
