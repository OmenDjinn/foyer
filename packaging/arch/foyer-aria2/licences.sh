#!/bin/bash
# The licences of aria2-next and of everything that is built into it:  licences.sh SOURCE OUT
set -euo pipefail
S=$1 O=$2; mkdir -p "$O"
install -m644 "$S/COPYING" "$O/COPYING"
install -m644 "$S/docs/licenses/OPENSSL.md" "$O/LICENSE.OpenSSL"
for f in boost/LICENSE_1_0.txt curl/COPYING expat/COPYING ffmpeg/LICENSE.md ffmpeg/COPYING.LGPLv2.1 gpac/COPYING libssh2/COPYING \
  libtorrent/LICENSE libtorrent/src/ed25519/LICENSE libtorrent/deps/try_signal/LICENSE nghttp2/COPYING openssl/LICENSE.txt spdlog/LICENSE \
  zlib/LICENSE; do
  install -m644 "$S/third_party/$f" "$O/$(tr / - <<<"${f%.txt}")"
done
