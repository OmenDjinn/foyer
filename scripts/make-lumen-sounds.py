#!/usr/bin/env python3
"""Make Lumen's UI sounds (themes/lumen/assets/sounds/*.flac): original sounds, computed from nothing but this file.
Needs numpy and ffmpeg. SPDX-License-Identifier: GPL-3.0-only

One instrument plays them all: low sines that swell up in a few hundredths of a second and are let go, without a click, without noise and with
next to nothing over 1 kHz. A step is one short tone whose octave comes in a little later. What opens is D major (A3 and up to D4, under F#5
and A5), what closes is G major (G3 and down to D3, under B4 and D5). Every pitch is a note of B natural minor / D major, the scale of the music.
Register, softness, lengths and the levels among them follow what was measured in the menus of a console of 2020, on video; notes, shapes and
the code are this file's own, and no recording is in them."""
import os
import subprocess
from pathlib import Path
import numpy as np

RATE = 48000
SEED = 20261220
OUT = Path(os.environ.get("LUMEN_OUT") or Path(__file__).resolve().parent.parent / "themes/lumen/assets/sounds")

# name: (length ms, sample peak dBFS, release ms, K-weighted energy dB)
# The energy is 10 log10(sum of K-weighted squares / 48000), both sides added, measured from the made file. It is a note, not a setting:
# the script prints it again on every run. A step and an opening are alike, choosing and closing 6 to 7 dB stronger, a notice 5 to 6.
TABLE = {
    "move":         (135,  -15.5, 20,  -29.1),
    "row-step":     (135,  -15.5, 20,  -29.1),
    "channel":      (135,  -15.5, 20,  -29.1),
    "list-click":   (135,  -15.5, 20,  -29.1),
    "scroll":       (125,  -18,   20,  -31.6),
    "tab":          (170,  -16,   30,  -29.0),
    "bump":         (130,  -15.5, 30,  -32.1),
    "key":          (75,   -14.5, 20,  -33.8),
    "accept":       (520,  -9.5,  90,  -22.1),
    "accept-layer": (380,  -11,   80,  -24.8),
    "page-in":      (520,  -9.5,  90,  -22.1),
    "back":         (620,  -10.5, 90,  -22.0),
    "back-layer":   (420,  -11,   80,  -24.4),
    "close":        (620,  -11,   90,  -22.5),
    "open":         (430,  -15.5, 60,  -29.0),
    "launch":       (1150, -8,    420, -18.5),
    "favourite":    (300,  -15,   60,  -26.4),
    "home":         (980,  -9.5,  340, -19.3),
    "error":        (300,  -13,   70,  -24.1),
    "toast":        (880,  -13,   200, -23.7),
    "capture":      (260,  -13.5, 60,  -28.7),
    "award":        (1500, -9,    550, -18.5),
    "boot":         (2800, -8,    650, -14.5),
}

SCALE = (11, 1, 2, 4, 6, 7, 9)  # B C# D E F# G A, as pitch classes
NAMES = ("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B")
SCALE_HZ = np.array([440.0 * 2 ** ((m - 69) / 12) for m in range(24, 136) if m % 12 in SCALE])


def note(name):
    """'D6' -> Hz. Refuses a note outside the scale."""
    pitch, octave = NAMES.index(name[:-1]), int(name[-1])
    assert pitch in SCALE, name
    return 440.0 * 2 ** ((12 * (octave + 1) + pitch - 69) / 12)


def snap(f):
    """The scale note nearest to f, so that an overtone never clashes either."""
    return float(SCALE_HZ[np.argmin(np.abs(np.log(SCALE_HZ / f)))])


def times(n):
    return np.arange(n) / RATE


def rise(t, attack):
    return np.sin(np.clip(t / attack, 0, 1) * np.pi / 2) ** 2


def envelope(t, attack, tau, hold=0.0):
    """Silent before 0, a soft rise, a short hold, then an exponential fall."""
    return np.where(t < 0, 0.0, rise(t, attack) * np.exp(-np.maximum(t - attack - hold, 0) / tau))


def add(out, at, wave_, gain=1.0):
    """Mix wave_ into out, starting at 'at' seconds."""
    i = int(round(at * RATE))
    j = min(out.shape[-1], i + wave_.shape[-1])
    out[..., i:j] += gain * wave_[..., : j - i]


def tone(n, name, attack, tau, hold=0.0, end=None, out=0.05, turn=0.25):
    """One soft sine on both sides, a little apart in phase, which makes it wide and stays whole in mono. 'end': closed there, over 'out'."""
    t = times(n)
    e = envelope(t, attack, tau, hold)
    if end is not None:
        e = e * (1 - rise(t - (end - out), out))
    w = 2 * np.pi * (note(name) if isinstance(name, str) else name) * t
    return np.stack([np.sin(w - turn / 2), np.sin(w + turn / 2)]) * e


def glass(n, f, tau, attack=0.003, over=((2.0, 0.06), (2.76, 0.10), (5.4, 0.03)), hold=0.0):
    """A sine and a few overtones, the higher ones dying sooner: the long sounds, which nobody hears twice in a minute."""
    t = times(n)
    out = np.sin(2 * np.pi * f * t) * envelope(t, attack, tau, hold)
    for k, (ratio, amp) in enumerate(over):
        g = snap(f * ratio)
        if g < 9000:
            out += amp * np.sin(2 * np.pi * g * t) * envelope(t, attack, tau / (1.6 + 0.8 * k), hold)
    return out


def glide(n, f0, f1, over_s, attack, tau):
    """A sine that slides from f0 to f1 (evenly in pitch) and then stays."""
    t = times(n)
    f = f0 * (f1 / f0) ** np.clip(t / over_s, 0, 1)
    phase = 2 * np.pi * np.cumsum(f) / RATE
    return np.sin(phase - phase[0]) * envelope(t, attack, tau)


def shape(x, curve):
    """Filter by multiplying the spectrum with curve(Hz). The ends are padded, so nothing wraps round."""
    pad = 4096
    n = x.shape[-1] + 2 * pad
    wide = np.concatenate([np.zeros(x.shape[:-1] + (pad,)), x, np.zeros(x.shape[:-1] + (pad,))], axis=-1)
    f = np.fft.rfftfreq(n, 1 / RATE)
    return np.fft.irfft(np.fft.rfft(wide) * curve(f), n)[..., pad:-pad]


def lowpass(x, cut, order=4):
    return shape(x, lambda f: 1 / np.sqrt(1 + (f / cut) ** (2 * order)))


def highpass(x, cut, order=2):
    return shape(x, lambda f: (f / cut) ** order / np.sqrt(1 + (f / cut) ** (2 * order)))


def room(rng, x, wet, rt):
    """A room round a long sound: dying noise, dull at the top, no mud at the bottom. rt = time to fall 60 dB."""
    n = int(rt * RATE)
    t = times(n)
    out = x.copy()
    for ch in out:  # each side gets its own walls
        ir = rng.standard_normal(n) * np.exp(-6.9 * t / rt) * rise(t - 0.004, 0.004) * (t > 0.004)
        ir = highpass(lowpass(ir, 3000), 250)
        ir /= np.sqrt(np.sum(ir**2))
        size = len(ch) + n
        ch += wet * np.fft.irfft(np.fft.rfft(ch, size) * np.fft.rfft(ir, size), size)[: len(ch)]
    return out


def echo(x, after, gain, apart=0.028):
    """What comes back once from the other wall: duller, later on one side than on the other, the sides changed."""
    dull = lowpass(x, 1000, 2) * gain
    out = x.copy()
    add(out[0], after - apart / 2, dull[1])
    add(out[1], after + apart / 2, dull[0])
    return out


# ---- the sounds, one function each. n = number of samples, rng = this sound's own noise ----

def step(n, first="F#4", second="F#5", late=0.034, soft=0.18):
    """The one step: a tone that swells up in 22 ms and is gone after 125, and softly behind it a second one."""
    x = tone(n, first, 0.022, 0.040, hold=0.020, end=0.125)
    add(x, late, tone(n, second, 0.022, 0.034, hold=0.008, end=0.098, out=0.045, turn=-0.4), soft)
    return x


def move(n, rng):
    return step(n)


def tab(n, rng):
    """A step to the side: the second tone is a fourth above the first, and nearly as strong."""
    return step(n, "F#4", "B4", late=0.045, soft=0.50)


def bump(n, rng):
    """There is nothing there: the step without its octave, dull and lower, sinking a little."""
    x = np.stack([glide(n, note("B3"), note("G3"), 0.070, 0.016, 0.034)] * 2)
    return lowpass(x, 600)


def key(n, rng):
    x = tone(n, "D5", 0.010, 0.016, hold=0.006, end=0.070, out=0.040)
    add(x, 0, tone(n, "D4", 0.012, 0.018, hold=0.006, end=0.070, out=0.040), 0.45)
    return x


def chosen(n, low, high, apart, top, fade, back_at, tail=1.0):
    """Two low pulses one after the other ('apart'), under two tones that swell up together to their 'top' and fade: 'low' and 'high' are
    (note, gain) twice. 'back_at': when the room answers."""
    x = tone(n, low[0][0], 0.058, 0.045, hold=0.024, end=0.140, out=0.045) * low[0][1]
    add(x, apart, tone(n, low[1][0], 0.066, 0.055 * tail, hold=0.022, end=0.135 + 0.080 * tail, out=0.070 * tail), low[1][1])
    for (name, gain), late, turn in zip(high, (1.0, 0.88), (0.3, -0.3)):
        # up to a third at once, so that the press is answered, then the swell
        v = 0.30 * tone(n, name, 0.026, 1.25 * fade, hold=0.050, turn=turn) + 0.80 * tone(n, name, top * late, fade, turn=turn)
        add(x, 0, v, gain)
    return echo(x, back_at, 0.27)


def accept(n, rng):
    return chosen(n, (("A3", 0.42), ("D4", 0.44)), (("F#5", 0.27), ("A5", 0.15)), 0.105, 0.112, 0.056, 0.222)


def accept_layer(n, rng):
    return chosen(n, (("A3", 0.36), ("D4", 0.38)), (("F#5", 0.27), ("A5", 0.15)), 0.085, 0.090, 0.040, 0.180, 0.7)


def back(n, rng):
    return chosen(n, (("G3", 0.26), ("D3", 0.42)), (("B4", 0.38), ("D5", 0.32)), 0.150, 0.128, 0.090, 0.290, 1.2)


def back_layer(n, rng):
    return chosen(n, (("G3", 0.24), ("D3", 0.36)), (("B4", 0.38), ("D5", 0.32)), 0.105, 0.100, 0.055, 0.195, 0.8)


def open_(n, rng):
    """Something comes up: a fourth as one soft pulse, and its answer an octave below."""
    x = np.zeros((2, n))
    for at, low, high, gain in ((0.0, "A4", "D5", 1.0), (0.160, "A3", "D4", 0.42)):
        add(x, at, tone(n, low, 0.090, 0.060, hold=0.012, end=0.190, out=0.075), gain)
        add(x, at, tone(n, high, 0.102, 0.060, hold=0.012, end=0.195, out=0.075, turn=-0.4), 0.52 * gain)
    return x


def launch(n, rng):
    """A game begins: what was chosen, and a low chord that swells under it and leaves slowly to all sides."""
    x = chosen(n, (("A3", 0.42), ("D4", 0.46)), (("F#5", 0.28), ("A5", 0.17)), 0.110, 0.130, 0.105, 0.260, 1.7)
    for name, gain, attack, turn in (("D3", 0.34, 0.30, 0.5), ("A3", 0.26, 0.34, -0.7), ("F#4", 0.15, 0.38, 0.9), ("D5", 0.06, 0.42, -1.1)):
        add(x, 0.060, tone(n, name, attack, 0.20, hold=0.06, turn=turn), gain)
    return room(rng, x, 0.22, 0.70)


def home(n, rng):
    """From a game to Home: the way back, and under it a low chord that opens while the picture comes and leaves to all sides."""
    x = chosen(n, (("G3", 0.26), ("D3", 0.42)), (("B4", 0.38), ("D5", 0.32)), 0.150, 0.128, 0.090, 0.290, 1.5)
    for name, gain, attack, turn in (("D3", 0.30, 0.28, 0.5), ("A3", 0.24, 0.32, -0.7), ("D4", 0.17, 0.36, 0.9), ("F#4", 0.09, 0.40, -1.1)):
        add(x, 0.100, tone(n, name, attack, 0.17, hold=0.05, turn=turn), gain)
    return room(rng, x, 0.20, 0.65)


def favourite(n, rng):
    x = step(n, "A4", "A5", soft=0.14)
    add(x, 0.095, step(n, "D5", "D6", soft=0.10), 0.95)
    return echo(x, 0.120, 0.16)


def error(n, rng):
    """That does not go: two dull pulses, the second a whole tone lower."""
    x = np.zeros((2, n))
    for at, name in ((0.0, "A3"), (0.115, "G3")):
        add(x, at, tone(n, name, 0.018, 0.050, hold=0.020, end=0.150 if at else 0.110))
        add(x, at, tone(n, 2 * note(name), 0.020, 0.030, end=0.100, turn=-0.4), 0.16)
    return lowpass(x, 1200)


def toast(n, rng):
    """A chime in three steps up, the last one only a glimmer."""
    x = np.zeros((2, n))
    for at, voices in (
        (0.000, (("A4", 1.00, 1.2), ("A5", 0.34, -1.5), ("D4", 0.30, 0.5))),
        (0.140, (("D5", 0.72, -0.6), ("F#5", 0.30, 0.8), ("D4", 0.24, 0.3))),
        (0.290, (("F#5", 0.34, 0.9), ("A5", 0.26, -1.0), ("D6", 0.15, 1.2))),
    ):
        for name, gain, turn in voices:
            add(x, at, tone(n, name, 0.030, 0.115, hold=0.030, turn=turn), gain)
    return echo(room(rng, x, 0.14, 0.45), 0.230, 0.16, 0.040)


def capture(n, rng):
    """A picture is taken: a short dull breath of a shutter, then a tone that opens."""
    x = np.zeros((2, n))
    for ch in x:
        add(ch, 0, lowpass(rng.standard_normal(n), 2200) * envelope(times(n), 0.004, 0.009), 0.35)
    add(x, 0.045, np.stack([glide(n, note("A4"), note("D5"), 0.060, 0.016, 0.045)] * 2))
    add(x, 0.085, tone(n, "A5", 0.022, 0.034, end=0.130), 0.16)
    return echo(x, 0.110, 0.14)


def award(n, rng):
    """Something was earned: three warm voices that rise by fifths and stay, and a glint over the last one."""
    x = np.zeros((2, n))

    def place(at, wave_, left, gain):
        add(x, at, np.stack([wave_ * np.cos(left * np.pi / 2), wave_ * np.sin(left * np.pi / 2)]), gain)

    for at, name, tau, left, gain in (
        (0.000, "E4", 0.50, 0.50, 0.80),
        (0.160, "B4", 0.48, 0.36, 0.85),
        (0.340, "F#5", 0.46, 0.62, 1.00),
    ):
        # each comes in two shades a few cents apart, so that the held chord slowly shimmers
        for cents, turn, share in ((0, -0.08, 0.75), (5, 0.08, 0.25)):
            f = note(name) * 2 ** (cents / 1200)
            v = glass(n, f, tau, attack=0.050 if at == 0 else 0.022, over=((2.0, 0.24), (3.0, 0.09), (5.4, 0.015)))
            place(at, v, left + turn, share * gain)
    place(0.0, glass(n, note("E3"), 0.40, attack=0.080, over=((2.0, 0.20),)), 0.5, 0.30)
    for at, name, left in ((0.420, "C#7", 0.25), (0.500, "F#7", 0.75)):
        place(at, glass(n, note(name), 0.180, attack=0.030, over=()), left, 0.10)
    return room(rng, x, 0.22, 0.70)


def boot(n, rng):
    t = times(n)
    x = np.zeros((2, n))
    for name, amp in (("D2", 0.20), ("A2", 0.22), ("D3", 0.20)):
        f = note(name)
        for side, cents in enumerate((-3, 3)):
            g = f * 2 ** (cents / 1200)
            tone_ = np.sin(2 * np.pi * g * t) + 0.20 * np.sin(2 * np.pi * 2 * g * t)
            x[side] += amp * tone_ * rise(t, 0.600) * np.exp(-np.maximum(t - 1.6, 0) / 0.9)
    for at, name, left in ((1.00, "A4", 0.62), (1.45, "D5", 0.38), (1.90, "F#5", 0.55)):
        v = glass(n, note(name), 0.420, attack=0.012, over=((2.0, 0.12), (2.76, 0.08), (5.4, 0.02)))
        add(x, at, np.stack([v * np.sin(left * np.pi / 2), v * np.cos(left * np.pi / 2)]), 0.55)
    return room(rng, x, 0.30, 1.20)


SOUNDS = {
    "move": move, "row-step": move, "channel": move, "list-click": move, "scroll": move, "tab": tab, "bump": bump, "key": key,
    "accept": accept, "accept-layer": accept_layer, "page-in": accept, "back": back, "back-layer": back_layer, "close": back,
    "open": open_, "launch": launch, "home": home, "favourite": favourite, "error": error, "toast": toast, "capture": capture,
    "award": award, "boot": boot,
}


# ---- finishing and writing ----

def finish(x, peak_db, release_ms):
    """Take out the top and the rumble, close both ends at exact zero, leave no DC, set the peak."""
    n = x.shape[-1]
    x = shape(x, lambda f: np.cos(np.clip((f - 8500) / 3000, 0, 1) * np.pi / 2) ** 2)
    x = highpass(x, 35)
    t = times(n)
    window = rise(t, 0.0008) * rise(t[::-1], release_ms / 1000)
    x = x * window
    x -= window * (x.sum(axis=-1, keepdims=True) / window.sum())
    return x * (10 ** (peak_db / 20) / np.max(np.abs(x)))


def to_int16(x, rng):
    """16 bit with triangular dither. The first and last frame stay exactly zero."""
    y = x * 32767 + rng.random(x.shape) - rng.random(x.shape)
    y = np.clip(np.round(y), -32768, 32767).astype("<i2")
    y[..., 0] = 0
    y[..., -1] = 0
    return y


def k_energy(x):
    """K-weighted energy in dB (ITU-R BS.1770 filters at 48 kHz), both sides added."""
    n = x.shape[-1] + RATE
    z = np.exp(-2j * np.pi * np.fft.rfftfreq(n, 1 / RATE) / RATE)

    def biquad(b, a):
        return (b[0] + b[1] * z + b[2] * z * z) / (1 + a[0] * z + a[1] * z * z)

    h = biquad((1.53512485958697, -2.69169618940638, 1.19839281085285), (-1.69065929318241, 0.73248077421585))
    h *= biquad((1.0, -2.0, 1.0), (-1.99004745483398, 0.99007225036621))
    y = np.fft.irfft(np.fft.rfft(np.atleast_2d(x), n) * h, n)
    return 10 * np.log10(np.sum(y**2) / RATE)


def make(name):
    ms, peak, release, _ = TABLE[name]
    rng = np.random.default_rng([SEED, *name.encode()])
    x = SOUNDS[name](ms * RATE // 1000, rng)
    assert x.shape == (2, ms * RATE // 1000), name
    return to_int16(finish(x, peak, release), rng)


def write(path, y):
    """A quarter of a WAV, and the same to the last bit."""
    raw = ["-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-"]
    flac = ["-c:a", "flac", "-compression_level", "12", "-fflags", "+bitexact", "-flags:a", "+bitexact", str(path)]
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *raw, *flac], input=y.T.astype("<i2").tobytes(), check=True)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in TABLE:
        y = make(name)
        write(OUT / f"{name}.flac", y)
        x = y / 32767
        print(f"{name:13s} {TABLE[name][0]:5d} ms  peak {20 * np.log10(np.abs(x).max()):6.2f} dBFS  K {k_energy(x):6.1f} dB")


if __name__ == "__main__":
    main()
