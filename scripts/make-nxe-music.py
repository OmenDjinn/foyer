#!/usr/bin/env python3
"""Make NXE's ambient music (nxe/nxe/assets/music/home.ogg): an original piece, computed from nothing but this file.
Needs numpy and ffmpeg. SPDX-License-Identifier: GPL-3.0-only"""
import subprocess
from pathlib import Path
import numpy as np

RATE = 44100
BAR = 20.0
OUT = Path(__file__).resolve().parent.parent / "nxe/nxe/assets/music/home.ogg"
# eight slow chords (MIDI notes), D with a raised fourth now and then, so that it stays open and bright
CHORDS = [
    (38, [57, 62, 64, 66, 69]),
    (35, [57, 59, 62, 66, 73]),
    (43, [55, 59, 62, 66, 69]),
    (40, [55, 59, 64, 66, 71]),
    (38, [57, 61, 64, 68, 69]),
    (42, [57, 61, 64, 66, 69]),
    (43, [57, 59, 62, 66, 74]),
    (45, [57, 59, 62, 64, 69]),
]
SCALE = [74, 76, 78, 81, 83, 86, 88]
rng = np.random.default_rng(20261202)
total = int(BAR * len(CHORDS) * RATE)
dry = np.zeros((2, total + 12 * RATE))


def hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def add(at, wave, pan, gain):
    i = int(at * RATE)
    j = min(i + len(wave), dry.shape[1])
    wave = wave[: j - i] * gain
    dry[0, i:j] += wave * np.cos(pan * np.pi / 2)
    dry[1, i:j] += wave * np.sin(pan * np.pi / 2)


def pad(note, length):
    """A soft held tone: three voices a little apart, upper partials that come and go."""
    t = np.arange(int(length * RATE)) / RATE
    f = hz(note)
    out = np.zeros_like(t)
    for cents in (-5.0, 0.0, 6.0):
        g = f * 2 ** (cents / 1200)
        ph = rng.uniform(0, 2 * np.pi)
        bright = 0.5 + 0.5 * np.sin(2 * np.pi * t / rng.uniform(11, 19) + ph)
        p = 2 * np.pi * g * t + ph
        out += np.sin(p) + 0.30 * bright * np.sin(2 * p) + 0.10 * bright**2 * np.sin(3 * p)
    edge = np.clip(np.minimum(t / 6.5, (length - t) / 7.5), 0, 1)
    return out / 3 * (np.sin(edge * np.pi / 2) ** 2)


def bell(note):
    t = np.arange(int(5.0 * RATE)) / RATE
    f = hz(note)
    out = np.sin(2 * np.pi * f * t + 0.9 * np.exp(-t / 0.35) * np.sin(2 * np.pi * 2 * f * t))
    out += 0.18 * np.exp(-t / 0.5) * np.sin(2 * np.pi * 3.01 * f * t)
    return out * np.exp(-t / 1.3) * np.clip(t / 0.012, 0, 1)


for i, (low, notes) in enumerate(CHORDS):
    at = i * BAR
    length = BAR + 7.0 if i < len(CHORDS) - 1 else BAR + 4.0
    for k, note in enumerate(notes):
        add(at + 0.35 * k, pad(note, length - 0.35 * k), 0.2 + 0.15 * k, 0.085)
    add(at, pad(low, length), 0.5, 0.13)
    # a few bells, never in a row and never on a beat
    when = at + rng.uniform(3.0, 5.0)
    while when < at + BAR - 2.0:
        near = [n for n in SCALE if any((n - c) % 12 in (0, 2, 7) for c in notes)]
        add(when, bell(rng.choice(near)), rng.uniform(0.15, 0.85), rng.uniform(0.020, 0.042))
        if rng.random() < 0.35:
            add(when + 0.62, bell(rng.choice(near)), rng.uniform(0.15, 0.85), 0.018)
        when += rng.uniform(3.4, 6.2)

# a room: noise that dies away and loses its highs
n = int(5.5 * RATE)
t = np.arange(n) / RATE
wet = np.zeros_like(dry)
size = 1 << int(np.ceil(np.log2(dry.shape[1] + n)))
for ch in range(2):
    ir = rng.normal(size=n) * np.exp(-t / 1.15) * np.clip(t / 0.03, 0, 1)
    f = np.fft.rfft(ir, size)
    freq = np.fft.rfftfreq(size, 1 / RATE)
    f *= 1 / (1 + (freq / 2600) ** 2)
    f /= np.sqrt(np.sum(ir**2))
    wet[ch] = np.fft.irfft(np.fft.rfft(dry[ch], size) * f, size)[: dry.shape[1]]
mix = 0.8 * dry + 0.55 * wet
# what rings on behind the end belongs to the beginning: the piece goes round without a seam
loop = mix[:, :total].copy()
loop[:, : mix.shape[1] - total] += mix[:, total:]
loop *= 10 ** (-6 / 20) / np.max(np.abs(loop))
OUT.parent.mkdir(parents=True, exist_ok=True)
raw = (loop.T * 32767).astype("<i2").tobytes()
subprocess.run(
    ["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-"]
    + ["-map_metadata", "-1", "-fflags", "+bitexact", "-c:a", "libvorbis", "-q:a", "3", str(OUT)],
    input=raw,
    check=True,
)
print(OUT, OUT.stat().st_size, "bytes", total / RATE, "s")
