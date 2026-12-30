#!/usr/bin/env python3
"""Make Iris' sounds (themes/iris/assets/sounds/*.flac): original sounds, computed from nothing but this file.
Needs numpy and ffmpeg. SPDX-License-Identifier: GPL-3.0-only

Small things of wood and felt play them: a finger nail on a bar of a marimba for every step, two or three bars for what opens, closes and
starts. Every pitch is one of five notes, E flat, F, G, B flat and C, so nothing ever clashes. Each round button of Home has a noise of the
thing it stands for (paper, a gear, a drop, a shutter) and one or two of the notes.
How short they are, which of them are soft and which kinds of steps differ follows what was measured in the menus of a console of 2025, on
video; notes, shapes, instruments and the code are this file's own, and no recording is in them."""
import os
import subprocess
from pathlib import Path
import numpy as np

RATE = 48000
SEED = 20261230
OUT = Path(os.environ.get("IRIS_OUT") or Path(__file__).resolve().parent.parent / "themes/iris/assets/sounds")

NAMES = ("C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B")
FAMILY = ("Eb", "F", "G", "Bb", "C")


def note(name):
    """'Eb4' -> Hz. Refuses a note outside the five."""
    pitch, octave = name[:-1], int(name[-1])
    assert pitch in FAMILY, name
    return 440.0 * 2 ** ((12 * (octave + 1) + NAMES.index(pitch) - 69) / 12)


def times(n):
    return np.arange(n) / RATE


def shape(x, curve):
    """A filter by its curve over the frequencies."""
    n = x.shape[-1]
    size = 2 * n
    return np.fft.irfft(np.fft.rfft(x, size) * curve(np.fft.rfftfreq(size, 1 / RATE)), size)[..., :n]


def band(x, low, high, order=4):
    return shape(x, lambda f: 1 / np.sqrt(1 + (f / high) ** (2 * order)) / np.sqrt(1 + (low / np.maximum(f, 1e-3)) ** (2 * order)))


class Sheet:
    """What is played into: two sides, seconds as places."""

    def __init__(self, ms, rng):
        self.n = ms * RATE // 1000
        self.x = np.zeros((2, self.n))
        self.rng = rng

    def add(self, at, mono, gain=1.0, pan=0.0):
        i = int(round(at * RATE))
        j = min(self.n, i + mono.shape[-1])
        if j > i:
            self.x[0, i:j] += gain * np.sqrt((1 - pan) / 2) * np.sqrt(2) * mono[: j - i]
            self.x[1, i:j] += gain * np.sqrt((1 + pan) / 2) * np.sqrt(2) * mono[: j - i]

    def tick(self, at, hz, ms, gain=1.0, over=(), click=0.35, pan=0.0):
        """A nail on wood: a click of a millisecond, and a tone that is gone after `ms`."""
        n = int((ms / 1000 * 1.6 + 0.004) * RATE)
        t = times(n)
        fall = np.exp(-t / (ms / 1000 / 3.2))
        y = np.sin(2 * np.pi * hz * t) * fall
        for ratio, part, quick in over:
            y += part * np.sin(2 * np.pi * hz * ratio * t + ratio) * np.exp(-t * quick / (ms / 1000 / 3.2))
        y *= np.minimum(1, t / 0.0004)
        c = band(self.rng.standard_normal(n), 2500, 9000) * np.exp(-t / 0.0006)
        self.add(at, y + click * c, gain, pan)

    def bar(self, at, name, tau=0.16, gain=1.0, pan=0.0, felt=0.5):
        """A bar of a marimba, struck with felt: the tone, its fourth partial that is soon gone, and the soft knock of the mallet."""
        hz = note(name)
        n = min(self.n, int(tau * 9 * RATE))
        t = times(n)
        y = np.sin(2 * np.pi * hz * t) * np.exp(-t / tau)
        y += 0.20 * np.sin(2 * np.pi * hz * 3.93 * t + 0.3) * np.exp(-t / (tau * 0.22))
        y += 0.05 * np.sin(2 * np.pi * hz * 9.2 * t + 1.1) * np.exp(-t / (tau * 0.07))
        y *= 1 - np.exp(-t / 0.0011)
        k = band(self.rng.standard_normal(n), 150, 1400, 2) * np.exp(-t / 0.006)
        self.add(at, y + felt * 0.35 * k, gain, pan)

    def hiss(self, at, ms, low, high, gain, curve, pan=0.0):
        """Noise between two pitches; `curve(p)` is how loud it is on its way from 0 to 1."""
        n = int(ms / 1000 * RATE)
        y = band(self.rng.standard_normal(n), low, high, 3)
        y /= np.max(np.abs(y))
        self.add(at, y * curve(np.arange(n) / n), gain, pan)

    def slide(self, at, ms, f0, f1, gain, tau, pan=0.0):
        """A tone that glides: a drop, a bubble."""
        n = int(ms / 1000 * RATE)
        t = times(n)
        f = f0 + (f1 - f0) * (np.arange(n) / n) ** 1.6
        y = np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-t / tau) * np.minimum(1, t / 0.003)
        self.add(at, y * np.minimum(1, (n - np.arange(n)) / (0.004 * RATE)), gain, pan)

    def room(self, wet, rt):
        """A small wooden room behind it."""
        n = self.n
        tail = self.rng.standard_normal((2, n)) * np.exp(-6.9 * times(n) / rt)
        tail[:, : int(0.006 * RATE)] = 0
        tail = band(tail, 180, 3800, 2)
        tail /= np.sqrt(np.sum(tail ** 2, axis=-1, keepdims=True))
        size = 2 * n
        self.x += wet * np.fft.irfft(np.fft.rfft(self.x, size) * np.fft.rfft(tail, size), size)[:, :n]


swell = lambda p: np.sin(np.pi * p) ** 2
fade = lambda p: np.minimum(1, p * 40) * (1 - p) ** 2
WOOD = ((2.71, 0.34, 2.2), (4.43, 0.16, 3.4))


# ---- steps ----
def row(s): s.tick(0, note("Bb6"), 18)
def left(s): s.tick(0, note("Bb7"), 16)
def turn(s): s.tick(0, note("C7"), 18)
def tile(s): s.tick(0, note("Eb6"), 20, over=WOOD, click=0.5)
def disc(s): s.tick(0, note("F6"), 17, click=0.18)
def channel(s): s.tick(0, note("G6"), 18)
def letter(s): s.tick(0, note("G6"), 13, over=((2.71, 0.2, 2.0),), click=0.5)


def tab(s):
    s.tick(0, note("F6"), 16)
    s.tick(0.032, note("Bb6"), 18, 0.8)


def bump(s):
    s.tick(0, note("Bb6"), 14, 0.55)
    s.tick(0.022, note("Eb4"), 34, 1.0, click=0.05)


# ---- yes, no, a question ----
def accept(s):
    s.tick(0, note("F6"), 26, 0.8, click=0.3)
    s.tick(0, note("Bb6"), 30, 0.8, click=0)
    s.bar(0, "Bb4", 0.03, 0.25)


def accept_layer(s):
    s.tick(0, note("F6"), 20, 0.8, click=0.25)
    s.tick(0, note("Bb6"), 22, 0.7, click=0)


def back(s):
    s.tick(0, note("Bb5"), 20, 0.8, click=0.3)
    s.tick(0.007, note("F5"), 34, 1.0, click=0)
    s.bar(0.007, "F4", 0.03, 0.25)


def back_layer(s):
    s.tick(0, note("Bb5"), 16, 0.8, click=0.25)
    s.tick(0.007, note("F5"), 24, 0.9, click=0)


def open_(s): s.slide(0, 60, note("F6") * 0.97, note("F6"), 1.0, 0.018)
def close(s): s.slide(0, 60, note("F5") * 1.03, note("F5"), 1.0, 0.018)


def page_in(s):
    s.hiss(0, 90, 900, 5200, 0.35, swell)
    s.tick(0.03, note("G6"), 24, 0.7, click=0)


def error(s):
    for at in (0, 0.085):
        s.tick(at, 296.0, 34, 1.0, over=((1.52, 0.4, 1.5), (2.31, 0.2, 2.5)), click=0.08)


def favourite(s):
    s.bar(0, "G5", 0.05, 0.8, -0.1)
    s.bar(0.055, "C6", 0.07, 0.8, 0.1)


# ---- larger ones ----
def home(s):
    for at, name, pan in ((0, "Bb4", -0.25), (0.075, "G5", 0.0), (0.16, "Eb5", 0.25)):
        s.bar(at, name, 0.11, 0.9, pan)
    s.room(0.16, 0.35)


def launch(s):
    s.hiss(0, 210, 700, 6500, 0.5, lambda p: p ** 2.4 * np.minimum(1, (1 - p) * 14))
    s.bar(0.19, "Eb3", 0.24, 1.0, 0, 0.9)
    s.bar(0.19, "Bb3", 0.13, 0.35)
    s.bar(0.21, "G5", 0.10, 0.18, 0.2)
    s.room(0.14, 0.45)


def toast(s):
    s.bar(0, "C5", 0.10, 0.8, -0.2)
    s.bar(0.09, "G5", 0.16, 0.8, 0.2)
    s.room(0.15, 0.4)


def capture(s):
    s.hiss(0, 26, 1800, 9000, 0.9, fade)
    s.hiss(0.062, 34, 1200, 7000, 0.7, fade)
    s.tick(0.062, note("C6"), 26, 0.5, click=0)


def award(s):
    for i, name in enumerate(("Eb5", "G5", "Bb5", "Eb6")):
        s.bar(0.085 * i, name, 0.16 + 0.05 * i, 0.75, -0.3 + 0.2 * i)
    s.bar(0.34, "Eb4", 0.3, 0.45)
    s.room(0.2, 0.7)


def boot(s):
    n = s.n
    t = times(n)
    for name, gain, pan in (("Eb3", 0.32, -0.3), ("Bb3", 0.22, 0.3), ("F4", 0.13, 0.0), ("C5", 0.06, 0.2)):
        hz = note(name)
        pad = (np.sin(2 * np.pi * hz * t) + 0.5 * np.sin(2 * np.pi * hz * 1.003 * t + 1)) * np.sin(np.clip(t / 0.5, 0, 1) * np.pi / 2) ** 2 * np.exp(-np.maximum(t - 0.75, 0) / 0.33)
        s.add(0, pad, gain, pan)
    for at, name, pan in ((0.02, "Bb4", -0.3), (0.21, "G5", 0.0), (0.42, "Eb5", 0.3)):
        s.bar(at, name, 0.24, 0.85, pan)
    s.bar(0.95, "C6", 0.2, 0.3, 0.1)
    s.room(0.2, 0.9)


# ---- the round buttons of Home ----
def v_welcome(s):  # a sheet of paper is turned
    s.hiss(0, 70, 2200, 9000, 0.45, swell)
    s.hiss(0.06, 110, 1200, 6000, 0.6, swell, 0.2)
    s.bar(0.15, "G5", 0.05, 0.6)


def v_search(s):  # a glass is polished, twice
    s.slide(0, 80, note("Bb5"), note("Eb6"), 0.7, 0.05, -0.2)
    s.slide(0.1, 90, note("C6"), note("F6"), 0.7, 0.05, 0.2)


def v_collections(s):  # boxes are put on each other
    for at, name, pan in ((0, "Eb5", -0.2), (0.07, "G5", 0.0), (0.14, "Bb5", 0.2)):
        s.tick(at, note(name), 34, 0.8, over=WOOD, click=0.5, pan=pan)
    s.bar(0.14, "Bb4", 0.05, 0.45)


def v_gallery(s):  # a shutter
    s.hiss(0, 24, 2000, 9500, 0.8, fade)
    s.hiss(0.055, 40, 1500, 7500, 0.7, fade)
    s.bar(0.075, "C6", 0.05, 0.55)


def v_downloads(s):  # a drop falls into water
    s.slide(0, 60, note("F6"), note("Bb5"), 0.35, 0.04)
    s.slide(0.09, 90, note("Eb5"), note("C6"), 0.9, 0.045)
    s.bar(0.16, "F5", 0.05, 0.35)


def v_apps(s):  # four blocks drop into place
    for i, name in enumerate(("Bb5", "F5", "C6", "G5")):
        s.tick(0.045 * i, note(name), 26, 0.75, over=WOOD, click=0.4, pan=(-0.3, 0.3)[i % 2])
    s.bar(0.135, "G5", 0.04, 0.35)


def v_extensions(s):  # a piece snaps in
    s.hiss(0, 60, 500, 3000, 0.4, swell)
    s.tick(0.075, note("Eb5"), 40, 1.0, over=WOOD, click=0.8)
    s.tick(0.11, note("Bb5"), 40, 0.6, click=0.1)
    s.bar(0.075, "Eb4", 0.05, 0.45)


def v_pads(s):  # a controller shakes once in the hands, and answers
    t = times(int(0.11 * RATE))
    hum = np.sin(2 * np.pi * note("Eb4") * t) + 0.6 * np.sin(2 * np.pi * note("Eb3") * t)
    hum *= (0.55 + 0.45 * np.sin(2 * np.pi * 34 * t)) * np.sin(np.pi * t / t[-1]) ** 0.6
    s.add(0, hum, 0.55)
    s.tick(0.085, note("C6"), 30, 0.55, over=WOOD, click=0.3, pan=0.25)


def v_settings(s):  # something is wound up and clicks home
    s.slide(0, 140, note("Eb4"), note("Bb4"), 0.75, 0.2, -0.15)
    s.tick(0.14, note("G5"), 34, 0.7, over=WOOD, click=0.7, pan=0.15)
    s.bar(0.14, "Eb5", 0.06, 0.45)


def v_power(s):  # a light goes out
    s.slide(0, 200, note("Bb4"), note("Eb4"), 0.9, 0.09)
    s.tick(0, note("Bb5"), 12, 0.35)


def v_other(s):
    s.bar(0, "F5", 0.05, 0.7)
    s.bar(0.06, "Bb5", 0.05, 0.6)


# the loudest twentieth of a second of a round button's noise is not above this: the long ones would stand out among the short ones
VOICE = -24.0

# name: (how, length ms, release ms, peak dBFS). A held step is the same sound 8 dB softer
STEPS = {"move": (row, 60, -13), "scroll": (row, 60, -13), "row-step": (tile, 70, -11), "dock-step": (disc, 60, -13), "list-click": (left, 55, -16),
         "switch-step": (turn, 60, -13)}
TABLE = {name: (how, ms, 12, peak) for name, (how, ms, peak) in STEPS.items()}
TABLE |= {name + "-held": (how, ms, 12, peak - 8) for name, (how, ms, peak) in STEPS.items()}
TABLE |= {
    "channel": (channel, 60, 12, -13), "tab": (tab, 100, 15, -13), "bump": (bump, 130, 25, -13), "key": (letter, 50, 12, -14),
    "accept": (accept, 160, 30, -10), "accept-layer": (accept_layer, 90, 20, -11.5), "page-in": (page_in, 150, 30, -14),
    "back": (back, 170, 30, -8.5), "back-layer": (back_layer, 100, 20, -10.5), "open": (open_, 80, 20, -20), "close": (close, 80, 20, -20),
    "error": (error, 220, 40, -10), "favourite": (favourite, 340, 60, -13),
    "home": (home, 620, 160, -9), "launch": (launch, 1000, 320, -10), "toast": (toast, 800, 240, -12), "capture": (capture, 180, 40, -12),
    "award": (award, 1500, 500, -9), "boot": (boot, 2300, 700, -8),
    "voice-welcome": (v_welcome, 360, 60, -13), "voice-search": (v_search, 260, 50, -14), "voice-collections": (v_collections, 260, 40, -13),
    "voice-gallery": (v_gallery, 320, 60, -13), "voice-downloads": (v_downloads, 360, 60, -13), "voice-apps": (v_apps, 240, 40, -13),
    "voice-extensions": (v_extensions, 240, 40, -13), "voice-pads": (v_pads, 200, 40, -13), "voice-settings": (v_settings, 360, 60, -13),
    "voice-power": (v_power, 320, 60, -13), "voice-other": (v_other, 300, 60, -13),
}


def finish(x, peak_db, release_ms):
    """Take out the rumble and the very top, close the end at exact zero, set the peak."""
    n = x.shape[-1]
    x = shape(x, lambda f: np.cos(np.clip((f - 14000) / 5000, 0, 1) * np.pi / 2) ** 2 / np.sqrt(1 + (45 / np.maximum(f, 1e-3)) ** 4))
    r = int(release_ms / 1000 * RATE)
    x[:, n - r:] *= np.cos(np.arange(r) / (r - 1) * np.pi / 2) ** 2
    x[:, 0] = 0
    return x * (10 ** (peak_db / 20) / np.max(np.abs(x)))


def make(name):
    how, ms, release, peak = TABLE[name]
    # (a held step is the very same sound: the same chances)
    rng = np.random.default_rng([SEED, *name.removesuffix("-held").encode()])
    s = Sheet(ms, rng)
    how(s)
    x = finish(s.x, peak, release)
    if name.startswith("voice-"):
        x *= min(1.0, 10 ** ((VOICE - strongest(x)) / 20))
    x = x * 32767
    y = np.clip(np.round(x + rng.random(x.shape) - rng.random(x.shape)), -32768, 32767).astype("<i2")
    y[:, 0] = 0
    y[:, -1] = 0
    return y


def strongest(x):
    """the level of its loudest twentieth of a second, in dB"""
    w = RATE // 20
    m = x.mean(0) ** 2
    return 10 * np.log10(np.max(np.convolve(m, np.ones(w) / w)))


def loud(x):
    """how strong it is in all, in dB: enough to compare them among each other"""
    y = band(np.pad(x, ((0, 0), (0, 4800))), 300, 12000, 1)
    return 10 * np.log10(np.sum(y ** 2) / RATE)


def write(path, y):
    raw = ["-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-"]
    flac = ["-c:a", "flac", "-compression_level", "12", "-fflags", "+bitexact", "-flags:a", "+bitexact", str(path)]
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *raw, *flac], input=y.T.astype("<i2").tobytes(), check=True)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in TABLE:
        y = make(name)
        write(OUT / f"{name}.flac", y)
        x = y / 32767
        print(f"{name:18s} {TABLE[name][1]:5d} ms  peak {20 * np.log10(np.abs(x).max()):6.1f} dBFS  strength {loud(x):6.1f} dB")


if __name__ == "__main__":
    main()
