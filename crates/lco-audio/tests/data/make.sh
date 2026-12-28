#!/bin/bash
# Makes the small test files of tests/audio.rs from a synthesised tone (our own content, no licence):
# 0.3 s of 440 Hz in wav, ogg (Vorbis), flac, mp3 and Opus (in an .opus and in an .ogg file), and a 5 s ogg.
# Needs ffmpeg with libvorbis, libmp3lame and libopus. Run it from anywhere; it writes next to itself.
set -eu
cd "$(dirname "$0")"
t="-f lavfi -i sine=frequency=440:sample_rate=22050:duration=0.3"
q="-hide_banner -loglevel error -y"
ffmpeg $q $t -ac 1 tone.wav
ffmpeg $q $t -ac 1 -c:a libvorbis -q:a 0 tone.ogg
ffmpeg $q $t -ac 1 -c:a flac tone.flac
ffmpeg $q $t -ac 1 -c:a libmp3lame -b:a 32k tone.mp3
ffmpeg $q -f lavfi -i sine=frequency=440:sample_rate=48000:duration=0.3 -ac 1 -c:a libopus -b:a 16k tone.opus
cp tone.opus tone-opus.ogg
ffmpeg $q -f lavfi -i sine=frequency=330:sample_rate=22050:duration=5 -ac 1 -c:a libvorbis -q:a 0 long.ogg
