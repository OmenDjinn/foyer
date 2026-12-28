#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""The sounds of the NXE theme, made from nothing: sine waves and our own noise, no sample of anything.

    sounds.py [--out DIR]           write every WAV (48 kHz, 16 bit, one channel); default: nxe/nxe/assets/sounds of
                                    the repository this file lies in (scripts/nxe/), else out/ beside it
    sounds.py --check [--out DIR]   make them again in memory and compare byte by byte; exit 1 when one differs
    sounds.py --list                name, length, what it is

Needs numpy and nothing else. The noise comes from a generator written here (splitmix64), so the files do
not depend on numpy's own random numbers; the same script gives the same bytes on every run.

What each sound has to be like (how long, how fast it rises, how loud against the others, which of two notes
is higher) was measured on footage. Pitches, timbres and noise are our own.

The family
  glass   a struck piece of glass: damped sines at 1, 2.25, 4 and 6.25 times the note (thin glass: the mode
          with n waves round the rim has about n x n / 4 times the pitch of the lowest). Every note and click.
  air     noise in a wide soft band with its loudness evened out a little, so that a puff of 60 ms has one shape and
          not a random one. The row step, the breath of a page, the sweep of a tab, and a trace of it in every note.
  notes   A (440, 880 Hz) and E (659.26 Hz) and their octaves, and the glass lines of these: A + E is neither major
          nor minor, and the line at 2.25 times a note is the tone above its octave (B and F sharp).
  level   the loudest peak of the set is that of the app's own built-in sounds (0.7, lco-audio synth.rs).
"""
import argparse
import pathlib
import struct
import sys

import numpy as np

SR = 48_000
# the loudness that counts as 1: RMS of the loudest 5 ms of the list click, in full scale
UNIT = 0.30
A4, E5, A5 = 440.0, 659.2551, 880.0


# ---------------------------------------------------------------- tools


def ms(t):
    """Milliseconds as a number of samples."""
    return int(round(t * SR / 1000.0))


def db(x):
    """Decibels as a factor."""
    return 10.0 ** (x / 20.0)


def ramp(n):
    """0 to 1 in n samples along a squared sine; the first value is exactly 0."""
    return np.sin(0.5 * np.pi * np.arange(n) / n) ** 2


def window(n, a, b):
    """1 everywhere, with a squared-sine fade of a samples at the start and b samples at the end. The first
    and the last sample are exactly 0."""
    w = np.ones(n)
    w[:a] *= ramp(a)
    w[n - b:] *= ramp(b)[::-1]
    return w


def hump(n, peak, a=1.0, b=1.0):
    """Up along a squared sine to 1 at sample `peak`, down along another to 0 at the end; a and b bend the two
    sides (above 1: thinner)."""
    e = np.empty(n)
    e[:peak] = ramp(peak) ** a
    e[peak:] = (ramp(n - peak)[::-1]) ** b
    return e


def noise(seed, n):
    """n numbers of white noise in -1 .. 1 (splitmix64, counter based)."""
    with np.errstate(over="ignore"):
        z = np.uint64(seed) + np.arange(1, n + 1, dtype=np.uint64) * np.uint64(0x9E3779B97F4A7C15)
        z = (z ^ (z >> np.uint64(30))) * np.uint64(0xBF58476D1CE4E5B9)
        z = (z ^ (z >> np.uint64(27))) * np.uint64(0x94D049BB133111EB)
        z = z ^ (z >> np.uint64(31))
    return (z >> np.uint64(11)).astype(np.float64) * (2.0 / 2**53) - 1.0


def analytic(x):
    """The analytic signal (real part x, length kept)."""
    n = len(x)
    X = np.fft.fft(x)
    h = np.zeros(n)
    h[0] = 1.0
    h[1:(n + 1) // 2] = 2.0
    if n % 2 == 0:
        h[n // 2] = 1.0
    return np.fft.ifft(X * h)


def soft_band(x, fc, lo, hi):
    """x through a band around fc whose sides are bell curves over the octave (lo and hi octaves wide): no
    edge, no ringing."""
    f = np.fft.rfftfreq(len(x), 1.0 / SR)
    g = np.zeros(len(f))
    o = np.log2(f[1:] / fc)
    g[1:] = np.exp(-0.5 * (o / np.where(o < 0, lo, hi)) ** 2)
    return np.fft.irfft(np.fft.rfft(x) * g, len(x))


def air(seed, n, fc, lo, hi, rounds=1):
    """Noise in a soft band, its loudness evened out a little (divide by its own envelope, put it back into the band).
    One round keeps it noise; more rounds turn it into a whistle. RMS 1."""
    pad = ms(40)
    x = soft_band(noise(seed, n + 2 * pad), fc, lo, hi)
    for _ in range(rounds):
        env = np.abs(analytic(x))
        x = x / np.maximum(env, 0.05 * env.max())
        x = soft_band(x, fc, lo, hi)
    x = x[pad:pad + n]
    return x / np.sqrt(np.mean(x * x))


def air_sweep(seed, n, f0, f1, width):
    """Air whose middle moves from f0 to f1 (Hz, evenly in octaves): bands half an octave apart whose strengths follow
    a bell (`width` octaves wide) that moves over them. RMS 1."""
    lo, hi = min(f0, f1) / 2.5, min(max(f0, f1) * 2.5, 15000.0)
    u = np.arange(n) / n
    at = np.log2(f0) + (np.log2(f1) - np.log2(f0)) * u
    x = np.zeros(n)
    for k, f in enumerate(2 ** np.arange(np.log2(lo), np.log2(hi), 0.5)):
        x += air(seed + 17 * k, n, f, 0.35, 0.35) * np.exp(-0.5 * ((np.log2(f) - at) / width) ** 2)
    return x / np.sqrt(np.mean(x * x))


def glass(n, f, modes):
    """Damped sines: modes = (times f, level in dB, time constant in ms, attack in ms). f: a number, or one for every
    sample. A low line needs a slow attack (two of its waves), else its start is a thump."""
    t = np.arange(n) / SR
    ph = 2 * np.pi * np.cumsum(np.broadcast_to(np.asarray(f, float), (n,))) / SR
    ph = ph - ph[0]
    y = np.zeros(n)
    for ratio, level, tau, *attack in modes:
        e = np.exp(-t * 1000.0 / tau)
        if attack:
            k = min(ms(attack[0]), n)
            e[:k] *= ramp(k)
        y += db(level) * np.sin(ratio * ph) * e
    return y


def loud(x):
    """RMS of the loudest 5 ms."""
    w = ms(5)
    if len(x) < w:
        x = np.pad(x, (0, w - len(x)))
    c = np.concatenate([[0.0], np.cumsum(x * x)])
    return float(np.sqrt(np.max(c[w:] - c[:-w]) / w))


def to(x, level):
    """x scaled so that its loudest 5 ms have `level` (list click = 1)."""
    return x * (level * UNIT / loud(x))


def add(y, x, at):
    """x added into y from sample `at` on."""
    y[at:at + len(x)] += x
    return y


def settle(x):
    """No DC: the mean is taken out under a bell that is 0 at both ends, so the ends stay 0."""
    n = len(x)
    w = np.sin(np.pi * np.arange(n) / (n - 1)) ** 2
    w[0] = w[-1] = 0.0
    return x - w * (x.sum() / w.sum())


# ---------------------------------------------------------------- the sounds


def row_step(body=8573, breath=9573):
    """A soft push of low air, a little breath over it; it swells for 40 ms and is gone in 20."""
    n = ms(70)
    x = air(body, n, 340, 0.7, 1.1) * hump(n, ms(44), 0.6) + db(-17) * air(breath, n, 2400, 0.8, 0.8) * hump(n, ms(37), 0.6)
    return to(x, 0.35)


def channel(k=1.0, seed=8145):
    """The tip of a nail on thin glass. k moves its pitch."""
    n = ms(18)
    f = 4 * E5 * k
    y = glass(n, f, [(1, 0, 3.6), (2.25, -2, 2.8), (4, -11, 1.7)])
    y += db(-12) * air(seed, n, 8000 * k, 0.4, 0.4) * np.exp(-np.arange(n) / ms(2))
    return to(y * window(n, ms(2.6), ms(5)), 0.85)


def list_click(seed=101):
    """A damped tap in the middle of the scale: one line that matters, noise round it, one blow."""
    n = ms(40)
    y = glass(n, A5, [(1, 0, 7.2), (2.25, -8, 4.5), (4, -14, 2.6)])
    y += db(-8) * air(seed, n, 1500, 0.7, 0.7) * np.exp(-np.arange(n) / ms(6))
    return to(y * window(n, ms(7), ms(12)), 1.0)


def layer_click(f, level, seed):
    """The list click's brighter brother, harder glass."""
    n = ms(34)
    y = glass(n, f, [(1, 0, 7.4), (2.25, -6, 4.8), (4, -15, 2.6)])
    y += db(-16) * air(seed, n, 5000, 0.5, 0.5) * np.exp(-np.arange(n) / ms(3))
    return to(y * window(n, ms(4.5), ms(10)), level)


def accept_layer():
    return layer_click(2 * A5, 0.9, 1492)


def back_layer():
    return layer_click(2.25 * E5, 0.9, 5283)


def note(n, f, modes, puff_seed, puff=-24, attack=3.6, release=20.0):
    """A struck glass with a puff of air at its start."""
    y = glass(n, f, modes)
    p = air(puff_seed, n, 4 * f, 0.7, 0.7) * np.exp(-np.arange(n) / ms(9))
    return (y + db(puff) * p) * window(n, ms(attack), ms(release))


def two_notes(total, gap, a, b, la, lb):
    """Note a at the start, note b after `gap` ms; b is scaled until the loudest 5 ms from there on have lb."""
    y = add(np.zeros(ms(total)), to(a, la), 0)
    g = 1.0
    b = to(b, lb)
    for _ in range(12):
        z = add(y.copy(), b * g, ms(gap))
        g *= lb * UNIT / loud(z[ms(gap):])
    return add(y, b * g, ms(gap))


def accept():
    """E then A above it. The first is full (its octave below, long lines), the second clear."""
    first = note(ms(210), E5, [(0.5, -9, 72, 12), (1, -0.7, 88), (1, -7, 10), (2.25, -11, 44), (4, -19, 22), (6.25, -27, 11)], 501, release=45)
    second = note(ms(95), A5, [(1, 0, 20), (2.25, -14, 14), (4, -23, 8), (6.25, -32, 4)], 502, release=35)
    return two_notes(210, 110, first, second, 0.8, 0.75)


def back():
    """A then E below it, both short: the mirror of accept."""
    first = note(ms(100), A5, [(1, 0, 27), (2.25, -12, 18), (4, -21, 10), (6.25, -30, 5)], 601, release=30)
    second = note(ms(105), E5, [(0.5, -10, 28, 12), (1, 0, 28), (2.25, -13, 19), (4, -22, 11)], 602, release=30)
    return two_notes(215, 110, first, second, 0.9, 0.75)


def swell(total, peak, parts, breath, level, bend, rise=0.6, fall=1.0):
    """Sines that rise and fall together: parts = (Hz, dB, how much later it comes and sooner it goes), under a breath
    that sweeps: breath = (seed, dB, from Hz, to Hz)."""
    n = ms(total)
    e = hump(n, ms(peak), rise, fall)
    k = 2.0 ** (bend(np.arange(n) / n) / 12.0)
    y = np.zeros(n)
    for f, lev, power in parts:
        y += db(lev) * np.sin(2 * np.pi * np.cumsum(f * k) / SR) * e**power
    seed, lev, f0, f1 = breath
    y += db(lev) * air_sweep(seed, n, f0, f1, 0.6) * e**1.2
    return to(y, level)


def open_(seed=1516):
    """A glass with a wet finger on its rim: A and E swell, their upper lines come later, air sweeps up."""
    parts = [(A4, 0, 1), (E5, -4, 1.2), (2.25 * A4, -11, 1.5), (2.25 * E5, -16, 1.8), (4 * A4, -21, 2.0), (4 * E5, -28, 2.4)]
    return swell(255, 123, parts, (seed, -21, 700, 1900), 0.45, lambda u: -0.5 * (1 - np.minimum(u / 0.48, 1.0)) ** 2)


def close(seed=1366):
    """The same from above: E leads, more of the upper lines, air sweeps down, the pitch sinks by a semitone."""
    parts = [(A4, -3, 1), (E5, 0, 1), (A5, -8, 1.2), (2.25 * A4, -9, 1.4), (2.25 * E5, -12, 1.6), (4 * A4, -18, 1.8), (4 * E5, -24, 2)]
    return swell(280, 96, parts, (seed, -20, 2600, 900), 0.6, lambda u: -1.0 * np.maximum(u - 0.33, 0.0) / 0.67)


def page_in(a=3972, b=4972, c=5972):
    """A breath: three bands of air, the highest gone first."""
    n = ms(86)
    x = air(a, n, 7200, 0.8, 0.5) * hump(n, ms(7), 1, 1.6) + air(b, n, 5000, 0.8, 0.6) * hump(n, ms(9), 1, 1.1) \
        + db(-5) * air(c, n, 3200, 0.8, 0.7) * hump(n, ms(13), 1, 1)
    return to(x, 0.15)


def tab(seed=1279):
    """Air that sweeps up."""
    n = ms(145)
    return to(air_sweep(seed, n, 1700, 5200, 0.5) * hump(n, ms(94), 0.6), 0.10)


def error():
    """Twice the same dull note: no."""
    n = ms(110)
    m = [(1, 0, 26, 9), (2.25, -10, 20, 5), (4, -20, 12)]
    a = note(n, E5 / 2, m, 1101, puff=-20, attack=5, release=40)
    b = note(n, E5 / 2, m, 1102, puff=-20, attack=5, release=40)
    return two_notes(225, 110, a, b, 0.7, 0.6)


# name -> (what makes it, what it is for)
SOUNDS = {
    "row-step": (row_step, "a step of a row, left or right, and the key at its end"),
    "channel": (channel, "a step up or down between channels"),
    "channel-2": (lambda: channel(1.035), "the same, a little higher"),
    "channel-3": (lambda: channel(0.968), "the same, a little lower"),
    "list-click": (list_click, "a row of a list: page, guide, dialog, keyboard"),
    "accept": (accept, "A on the dashboard and on pages"),
    "accept-layer": (accept_layer, "A in the guide or a dialog"),
    "back": (back, "B on the dashboard and on pages"),
    "back-layer": (back_layer, "B in the guide or a dialog that stays open"),
    "open": (open_, "the guide or a dialog opens"),
    "close": (close, "the guide or a dialog closes"),
    "page-in": (page_in, "the breath when a page comes or goes"),
    "tab": (tab, "another tab of the guide"),
    "error": (error, "a refused or failed action (ours: nothing was measured)"),
}


def samples(name):
    """The sound as 16-bit numbers."""
    x = settle(SOUNDS[name][0]())
    if np.max(np.abs(x)) >= 0.99:
        raise SystemExit(f"{name}: too loud, it would clip")
    return np.rint(x * 32767.0).astype("<i2")


def wav(name):
    """The sound as a RIFF WAVE file."""
    s = samples(name).tobytes()
    return (b"RIFF" + struct.pack("<I", 36 + len(s)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, SR, SR * 2, 2, 16)
            + b"data" + struct.pack("<I", len(s)) + s)


def default_out():
    here = pathlib.Path(__file__).resolve().parent
    theme = here.parent.parent / "nxe" / "nxe"
    return theme / "assets" / "sounds" if theme.is_dir() else here / "out"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", type=pathlib.Path, default=default_out())
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    if a.list:
        for name, (_, what) in SOUNDS.items():
            print(f"{name:14} {len(samples(name)) / SR * 1000:6.1f} ms  {what}")
        return 0
    if a.check:
        bad = [n for n in SOUNDS if not (a.out / f"{n}.wav").is_file() or (a.out / f"{n}.wav").read_bytes() != wav(n)]
        extra = sorted(p.name for p in a.out.glob("*") if p.stem not in SOUNDS or p.suffix != ".wav")
        for n in bad:
            print(f"differs or missing: {n}.wav")
        for n in extra:
            print(f"not made by this script: {n}")
        print(f"sounds.py --check: {len(SOUNDS) - len(bad)} of {len(SOUNDS)} the same")
        return 1 if bad or extra else 0
    a.out.mkdir(parents=True, exist_ok=True)
    for n in SOUNDS:
        (a.out / f"{n}.wav").write_bytes(wav(n))
    print(f"{len(SOUNDS)} sounds written to {a.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
