#!/usr/bin/env python3
"""Make Lumen's ambient music (themes/lumen/assets/music/home.ogg and hub/*.ogg): five original loops, computed
from nothing but this file. Needs numpy and ffmpeg. SPDX-License-Identifier: GPL-3.0-only

    make-lumen-music.py [name ...]      no name: all five.  LUMEN_OUT=dir writes somewhere else.

Everything lives in a circular buffer as long as the loop: notes and bells wrap round it, the room is a circular
convolution, held tones and slow waves have whole cycles per loop and the noise is made in the frequency domain.
So the end runs into the start like any other moment.

There is no melody. Each piece walks round a ring of chords, every voice moving by small steps and at its own
moment, and now and then a glass bell or a drop of water strikes a note of the chord that is sounding, sometimes
two or three of them as a small step up or down."""
import os
import re
import subprocess
import sys
from pathlib import Path
import numpy as np

RATE = 48000
SEED = 20261220
HOME_LUFS = -20.0
HUB_LUFS = -21.0
PEAK_DB = -5.5
QUALITY = "3"
CUTOFF = "12000"  # nothing is written above this; keeps the theme under its size limit
ROOM = 7.0
SCALE = {11, 1, 2, 4, 6, 7, 9}  # B natural minor / D major, the scale of the UI sounds too
OUT = Path(os.environ.get("LUMEN_OUT") or Path(__file__).resolve().parent.parent / "themes/lumen/assets/music")

# One piece: length in seconds; the ring of chords (MIDI notes, voice by voice); the bass note under each chord
# (None: the foundation is gone there); the low pass that opens and closes (Hz, and how often per loop); bells
# and drops (gap in seconds, range in Hz); the levels of the parts against the held voices, in dB.
PIECES = {
    "home": dict(
        seconds=208.0, seed=0, lufs=HOME_LUFS,
        chords=[[47, 54, 62, 64, 69], [47, 55, 62, 66, 69], [47, 52, 62, 66, 69],
                [45, 52, 61, 66, 71], [45, 54, 61, 64, 69], [49, 54, 61, 64, 71]],
        bass=[35, None, 40, 33, None, 42], filt=(700, 1800, 3), gap=(7.0, 12.0), ring=(700, 2100),
        sub=-11, shimmer=-17, air=-31, events=1.0, figures=0.5, breathe=1.45, pulse=None,
    ),
    "hub/glade": dict(  # bright and high, D lydian
        seconds=96.0, seed=1, lufs=HUB_LUFS,
        chords=[[62, 69, 73, 76, 78], [62, 67, 71, 73, 78], [64, 67, 71, 74, 78], [64, 69, 73, 76, 78]],
        bass=[50, None, None, 45], filt=(1500, 3200, 2), gap=(15.0, 22.0), ring=(1100, 2400),
        sub=-18, shimmer=-15, air=-28, events=0.85, figures=0.6, breathe=1.5, pulse=None,
    ),
    "hub/deep": dict(  # low and slow, E
        seconds=112.0, seed=2, lufs=HUB_LUFS,
        chords=[[40, 47, 55, 59, 66], [40, 47, 54, 57, 64], [38, 45, 54, 57, 64], [43, 47, 54, 59, 62]],
        bass=[35, 35, None, 38], filt=(420, 950, 2), gap=(17.0, 25.0), ring=(400, 1000),
        sub=-12, shimmer=-24, air=-36, events=0.8, figures=0.3, breathe=0.95, pulse=None,
    ),
    "hub/tide": dict(  # a slow pulse, F sharp
        seconds=96.0, seed=3, lufs=HUB_LUFS,
        chords=[[54, 61, 64, 69, 71], [54, 59, 62, 66, 71], [52, 59, 61, 66, 69], [54, 59, 61, 64, 69]],
        bass=[42, 35, None, 42], filt=(650, 1500, 3), gap=(16.0, 24.0), ring=(800, 1600),
        sub=-13, shimmer=-20, air=-33, events=0.8, figures=0.2, breathe=1.2, pulse=4.0,
    ),
    "hub/drift": dict(  # airy and sparse, A mixolydian
        seconds=88.0, seed=4, lufs=HUB_LUFS,
        chords=[[57, 64, 69, 71, 76], [57, 62, 66, 73, 76], [57, 64, 67, 71, 74], [57, 61, 66, 71, 76]],
        bass=[None, 45, 45, None], filt=(1100, 2600, 2), gap=(15.0, 24.0), ring=(900, 2000),
        sub=-17, shimmer=-15, air=-22, events=0.9, figures=0.4, breathe=1.8, pulse=None,
    ),
}


class Loop:
    """A stretch of time that goes round. Everything made here is periodic in it."""

    def __init__(self, seconds, seed):
        self.seconds = seconds
        self.n = int(round(seconds * RATE))
        self.t = np.arange(self.n) / RATE
        self.freq = np.fft.rfftfreq(self.n, 1 / RATE)
        self.rng = np.random.default_rng(seed)

    def whole(self, f):
        """The nearest frequency with a whole number of cycles in the loop."""
        return max(1, round(f * self.seconds)) / self.seconds

    def slow(self, period, phase):
        """A slow sine of about this period, with a whole number of cycles in the loop."""
        return np.sin(2 * np.pi * self.whole(1 / period) * self.t + phase)

    def filt(self, x, curve):
        return np.fft.irfft(np.fft.rfft(x) * curve, self.n)

    def where(self, first, length):
        return (int(round(first * RATE)) + np.arange(length)) % self.n

    def add(self, bus, at, wave, pan, gain=1.0):
        """Lay a mono sound on a stereo bus; what runs past the end comes in at the start."""
        i = self.where(at, len(wave))
        bus[0, i] += wave * gain * np.cos(pan * np.pi / 2)
        bus[1, i] += wave * gain * np.sin(pan * np.pi / 2)


def hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def lowpass(freq, cut):
    return 1 / np.sqrt(1 + (freq / cut) ** 4)


def highpass(freq, cut, order=4):
    r = (freq / cut) ** order
    return r / np.sqrt(1 + r**2)


def db(x):
    return 10 ** (x / 20)


def rms(x):
    return np.sqrt(np.mean(x**2))


def voice_notes(chords, voice, span, offset):
    """(note, start, end, fade in, fade out) for one voice. A note held through a change stays one note. A voice
    that moves by a semitone changes faster, so that the old and the new note do not rub for long."""
    notes = [c[voice] for c in chords]
    count = len(notes)
    changes = [k for k in range(count) if notes[k] != notes[k - 1]]
    if not changes:
        return []
    fade = {k: 3.0 if abs(notes[k] - notes[k - 1]) == 1 else 7.0 for k in changes}
    out = []
    for i, k in enumerate(changes):
        nxt = changes[(i + 1) % len(changes)]
        length = ((nxt - k) % count or count) * span
        out.append((notes[k], k * span + offset, k * span + offset + length, fade[k], fade[nxt]))
    return out


def shaped(start, end, up, down):
    """The envelope of a held note: it takes over from the one before with even power."""
    first = start - up / 2
    t = np.arange(int((end + down / 2 - first) * RATE)) / RATE + first
    a = np.sin(np.pi / 2 * np.clip((t - first) / up, 0, 1))
    b = np.cos(np.pi / 2 * np.clip((t - (end - down / 2)) / down, 0, 1))
    return first, a * b


# offsets of the five voices inside a chord change, in seconds, and how loud each voice is
OFFSETS = (0.0, 3.1, 6.2, 1.6, 4.7)
WEIGHT = (0.55, 0.75, 1.0, 0.85, 0.7)
PARTIALS = (1.0, 0.42, 0.24, 0.13, 0.08, 0.05)


def pads(loop, p):
    """The held voices: three slightly detuned tones each, swelling on their own every 8 to 14 s."""
    bus = np.zeros((2, loop.n))
    span = loop.seconds / len(p["chords"])
    for voice in range(5):
        swell = 1 + 0.42 * loop.slow(loop.rng.uniform(8, 14), loop.rng.uniform(0, 2 * np.pi))
        for note, start, end, up, down in voice_notes(p["chords"], voice, span, OFFSETS[voice]) or [
            (p["chords"][0][voice], 0.0, None, 0, 0)
        ]:
            if end is None:  # one note all the way round
                first, env = 0.0, np.ones(loop.n)
            else:
                first, env = shaped(start, end, up, down)
            i = loop.where(first, len(env))
            t = np.arange(len(env)) / RATE
            # low down the same number of cents is a slow throb, so low notes are tuned closer
            near = float(np.interp(note, [40, 66], [0.35, 1.0]))
            tones = []
            for cents in (-6.0, 0.0, 7.0):
                f = hz(note) * 2 ** (cents * near / 1200)
                if end is None:  # a note that never changes must not throb in a steady beat
                    f = loop.whole(hz(note) * 2 ** (cents * near * 0.3 / 1200))
                ph = 2 * np.pi * f * t + loop.rng.uniform(0, 2 * np.pi)
                tones.append(sum(a * np.sin(k * ph) for k, a in enumerate(PARTIALS, 1) if k * f < 5000))
            low, mid, high = tones
            amp = env * swell[i] * WEIGHT[voice] * (min(1.0, (hz(note) / 220) ** 0.35))
            side = float(np.interp(note, [40, 66], [0.25, 0.6]))
            bus[0, i] += amp * (mid + side * low) / (1 + side)
            bus[1, i] += amp * (mid + side * high) / (1 + side)
    return bus


def shimmer(loop, p):
    """The chord's upper notes an octave or two up, very soft, each side on its own slow tremble: the light above
    the low pass."""
    bus = np.zeros((2, loop.n))
    span = loop.seconds / len(p["chords"])
    for voice in (2, 3, 4):
        for note, start, end, up, down in voice_notes(p["chords"], voice, span, OFFSETS[voice] + 1.0):
            note += 24 if hz(note + 24) < 3000 else 12
            first, env = shaped(start, end, up + 1, down + 1)
            i = loop.where(first, len(env))
            t = np.arange(len(env)) / RATE
            for ch in range(2):
                wob = loop.slow(loop.rng.uniform(5, 11), loop.rng.uniform(0, 2 * np.pi))
                ph = 2 * np.pi * hz(note) * 2 ** ((ch * 4 - 2) / 1200) * t + loop.rng.uniform(0, 2 * np.pi)
                bus[ch, i] += env * (0.25 + 0.75 * (0.5 + 0.5 * wob[i]) ** 2) * np.sin(ph) * (900 / hz(note)) ** 0.5
    return bus


def foundation(loop, p):
    """A soft low note under some of the chords, coming and going over many seconds."""
    mono = np.zeros(loop.n)
    span = loop.seconds / len(p["chords"])
    for k, note in enumerate(p["bass"]):
        if note is None:
            continue
        first, env = shaped(k * span + 2.0, (k + 1) * span + 2.0, 10.0, 10.0)
        i = loop.where(first, len(env))
        t = np.arange(len(env)) / RATE
        ph = 2 * np.pi * hz(note) * t
        # the second and third partial let a small speaker show the note
        mono[i] += env * (np.sin(ph) + 0.35 * np.sin(2 * ph) + 0.1 * np.sin(3 * ph))
    return np.array([mono, mono])


def pulse(loop, p):
    """A slow heartbeat of soft, round notes from the chord."""
    bus = np.zeros((2, loop.n))
    count = int(round(loop.seconds / p["pulse"]))
    span = loop.seconds / len(p["chords"])
    t = np.arange(int(3.6 * RATE)) / RATE
    edge = np.sin(np.pi / 2 * np.clip(t / 0.35, 0, 1)) ** 2 * np.clip((3.6 - t) / 1.0, 0, 1)
    for n in range(count):
        at = n * loop.seconds / count
        chord = p["chords"][int((at + 0.5) / span) % len(p["chords"])]
        note = chord[(1, 3, 2, 4)[n % 4]]
        f = hz(note)
        wave = edge * np.exp(-t / 1.1) * (np.sin(2 * np.pi * f * t) + 0.25 * np.sin(4 * np.pi * f * t))
        loop.add(bus, at, wave, 0.5 + (0.12 if n % 2 else -0.12), 1.0 if n % 2 == 0 else 0.65)
    return bus


def sweep(loop, bus, dark, light, turns):
    """The low pass that opens and closes: two filtered copies, one faded into the other."""
    a = 0.5 - 0.5 * np.cos(2 * np.pi * turns * loop.t / loop.seconds)
    return np.array(
        [(1 - a) * loop.filt(x, lowpass(loop.freq, dark)) + a * loop.filt(x, lowpass(loop.freq, light)) for x in bus]
    )


def air(loop):
    """A breath of noise between 1.5 and 6 kHz, the two sides on their own, swelling slowly."""
    f = loop.freq
    band = highpass(f, 1500, 4) * lowpass(f, 4200) ** 2 / np.sqrt(np.maximum(f, 500) / 500)
    out = np.zeros((2, loop.n))
    for ch in range(2):
        spec = band * np.exp(1j * loop.rng.uniform(0, 2 * np.pi, len(f)))
        spec[0] = 0
        x = np.fft.irfft(spec, loop.n)
        out[ch] = x / rms(x) * (1 + 0.45 * loop.slow(13.0 + 4 * ch, ch * 2.1))
    return out


def impulse(loop):
    """A large room: noise that dies away and has little top. Both sides share all of it low down, so that no
    held note can come out with its two sides against each other."""
    t = np.arange(int(ROOM * RATE)) / RATE
    tone = lowpass(loop.freq, 3400) * highpass(loop.freq, 110, 2)
    noise = []
    for _ in range(3):
        ir = np.zeros(loop.n)
        ir[: len(t)] = (
            loop.rng.standard_normal(len(t))
            * np.exp(-t / 1.25)
            * np.clip(t / 0.04, 0, 1)
            * np.clip((ROOM - t) / 1.0, 0, 1)
        )
        noise.append(loop.filt(ir, tone))
    apart = 1.2 * highpass(loop.freq, 200, 2)
    out = np.array([noise[0] + loop.filt(noise[c], apart) for c in (1, 2)])
    return out / np.sqrt(np.sum(out**2, axis=1, keepdims=True))


def room(loop, ir, bus, dry, wet):
    """The bus in the room. Circular, so the tail folds over by itself."""
    out = np.array([np.fft.irfft(np.fft.rfft(bus[ch]) * np.fft.rfft(ir[ch]), loop.n) for ch in range(2)])
    return dry * bus + wet * out


def bell(note):
    """A glass bell with a soft edge: a sine, its octave and a quiet inharmonic glint that dies first."""
    t = np.arange(int(8.0 * RATE)) / RATE
    f = hz(note)
    parts = [(1.0, 1.0, 2.2), (2.0, 0.22, 1.2), (2.76, 0.10, 0.5), (5.4, 0.025, 0.18)]
    out = sum(a * np.sin(2 * np.pi * k * f * t) * np.exp(-t / tau) for k, a, tau in parts if k * f < 7500)
    edge = np.sin(np.pi / 2 * np.clip(t / 0.02, 0, 1)) ** 2
    return out * edge * np.clip((8.0 - t) / 2.0, 0, 1)


def droplet(note):
    """A drop of water: a short sine that slides a little way up onto its note."""
    t = np.arange(int(1.4 * RATE)) / RATE
    now = hz(note) * 1.06 ** (np.clip(t / 0.050, 0, 1) - 1)
    ph = 2 * np.pi * np.cumsum(now) / RATE
    edge = np.sin(np.pi / 2 * np.clip(t / 0.02, 0, 1)) ** 2
    return np.sin(ph) * np.exp(-t / 0.22) * edge * np.clip((1.4 - t) / 0.3, 0, 1)


def event_times(loop, gap):
    """Times whose gaps lie within the range all the way round, the gap over the seam too."""
    low, high = gap
    count = int(round(loop.seconds / ((low + high) / 2)))
    while loop.seconds / count > high:
        count += 1
    while True:
        gaps = loop.rng.uniform(low, high, count)
        gaps *= loop.seconds / gaps.sum()
        if gaps.min() >= low and gaps.max() <= high:
            return np.sort((loop.rng.uniform(0, loop.seconds) + np.cumsum(gaps)) % loop.seconds)


def events(loop, p):
    """Bells and drops on notes of the chord that sounds, at times that never make a beat."""
    bus = np.zeros((2, loop.n))
    span = loop.seconds / len(p["chords"])
    low, high = p["ring"]
    last, side, kinds = None, 1, []
    for n, at in enumerate(event_times(loop, p["gap"])):
        # away from a change of chord, so that a bell never rings against the next harmony for long
        chord = p["chords"][int(((at - 3.0) % loop.seconds) / span) % len(p["chords"])]
        notes = sorted({c + 12 * k for c in chord for k in range(6) if low <= hz(c + 12 * k) <= high})
        figure = 1 if loop.rng.random() > p["figures"] else int(loop.rng.integers(2, 4))
        make = bell if (n % 3 != 1) else droplet
        i = int(loop.rng.choice([k for k, x in enumerate(notes) if x != last]))
        way = 1 if loop.rng.random() < 0.5 else -1
        if not 0 <= i + way * (figure - 1) < len(notes):
            way = -way
        side = -side
        pan = 0.5 + side * loop.rng.uniform(0.08, 0.3)
        when = at
        for step in range(figure):
            note = notes[max(0, min(len(notes) - 1, i + way * step))]
            last = note
            # higher notes are struck softer, so that none stands out as sharp
            gain = (0.85**step) * min(1.0, (900 / hz(note)) ** 0.5) * (1.25 if make is droplet else 1.0)
            loop.add(bus, when, make(note), pan + 0.06 * step * way, gain)
            when += loop.rng.uniform(0.42, 0.75)
        kinds.append((round(float(at), 1), "bell" if make is bell else "drop", figure))
    return bus, kinds


def piece(name):
    p = PIECES[name]
    assert all(n % 12 in SCALE for c in p["chords"] for n in c), name
    assert all(n % 12 in SCALE for n in p["bass"] if n is not None), name
    loop = Loop(p["seconds"], SEED + p["seed"])
    held = sweep(loop, pads(loop, p), *p["filt"])
    base = rms(held)
    light = shimmer(loop, p)
    held += light * (base / rms(light) * db(p["shimmer"]))
    if p["pulse"]:
        beat = pulse(loop, p)
        held += beat * (base / rms(beat) * db(-7))
    ir = impulse(loop)
    bed = room(loop, ir, held, 0.75, 0.65)
    base = rms(bed)
    low = foundation(loop, p)
    bed += low * (base / rms(low) * db(p["sub"]))
    bed += air(loop) * (base * db(p["air"]))
    # the whole bed breathes, two waves that do not line up
    wave = 0.62 * loop.slow(31.0, loop.rng.uniform(0, 2 * np.pi)) + 0.38 * loop.slow(17.0, loop.rng.uniform(0, 2 * np.pi))
    bed = bed * db(p["breathe"] * wave)
    struck, log = events(loop, p)
    # a struck note's loudest moment against the level of the bed; its own room is wetter than the bed's
    struck = room(loop, ir, struck * (base * p["events"]), 0.8, 0.9)
    print(f"{name}: {len(log)} events (at s, kind, notes): {log}")
    mix = bed + struck
    cut = highpass(loop.freq, 38, 8)
    mix = np.array([loop.filt(x, cut) for x in mix])
    # a little less wide than the raw parts: it has to hold together on two near speakers
    mid, side = (mix[0] + mix[1]) / 2, (mix[0] - mix[1]) / 2
    return np.array([mid + 0.9 * side, mid - 0.9 * side])


def ffmpeg(args, data):
    cmd = ["ffmpeg", "-nostdin", "-hide_banner", "-nostats", "-y", "-threads", "1"] + args
    return subprocess.run(cmd, input=data, check=True, capture_output=True).stderr.decode()


def measure(path):
    """Integrated loudness and true peak, as ffmpeg's ebur128 sees the file."""
    log = ffmpeg(["-i", str(path), "-af", "ebur128=peak=true:framelog=quiet", "-f", "null", "-"], None)
    summary = log[log.rindex("Summary:") :]
    lufs = float(re.search(r"I:\s+(-?[\d.]+) LUFS", summary).group(1))
    peak = float(re.search(r"Peak:\s+(-?[\d.]+) dBFS", summary).group(1))
    return lufs, peak


def encode(mix, gain, path):
    raw = (mix.T * gain).astype("<f4").tobytes()
    ffmpeg(
        ["-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-map_metadata", "-1"]
        + ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", QUALITY, "-cutoff", CUTOFF, str(path)],
        raw,
    )


def decode(path):
    cmd = ["ffmpeg", "-nostdin", "-v", "error", "-threads", "1", "-i", str(path), "-f", "f32le", "-"]
    raw = subprocess.run(cmd, check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, 2).T.astype(float)


def seam(x):
    """How the join of end and start compares with the inside: the step and the bend there, each as a share of
    the usual largest one in stretches of the same length. About 1 or less cannot be told from the rest."""
    across = np.concatenate([x[:, -33:], x[:, :33]], axis=1)
    worst = 0.0
    for order in (1, 2):
        here = np.abs(np.diff(across, order)).max()
        inside = np.abs(np.diff(x, order)).max(axis=0)
        usual = np.median(inside[: len(inside) // 64 * 64].reshape(-1, 64).max(axis=1))
        worst = max(worst, here / usual)
    return worst


def round_off(mix, gain, path):
    """Vorbis codes the two ends of a file without knowing of each other, so its small errors need not meet.
    The loop is round: it may start anywhere. Try places until the decoded ends meet as if nothing were there."""
    best = None
    step = mix.shape[1] // 32 + 1777  # places all over the piece
    for place in [k * step for k in range(24)] + [k * 1777 for k in range(1, 128)]:
        turned = np.roll(mix, -place, axis=1)
        encode(turned, gain, path)
        score = seam(decode(path))
        if best is None or score < best[0]:
            best = (score, turned)
        if score <= 1.0:
            break
    encode(best[1], gain, path)
    return best[1], best[0]


def write(name, mix, target):
    path = OUT / f"{name}.ogg"
    path.parent.mkdir(parents=True, exist_ok=True)
    # a first guess from the plain level, then the gain that ebur128 asks for, measured after the encode
    gain = db(target - 3) / rms(mix)
    for _ in range(2):
        encode(mix, gain, path)
        gain *= db(target - measure(path)[0])
    mix, join = round_off(mix, gain, path)
    lufs, peak = measure(path)
    n = decode(path).shape[1]
    if abs(lufs - target) > 0.3 or peak > PEAK_DB or n != mix.shape[1] or join > 1.5:
        said = f"{lufs} LUFS, true peak {peak} dBFS, {n} samples, seam {join:.2f}"
        raise SystemExit(f"{name}: {said}: outside the limits")
    print(path, path.stat().st_size, "bytes", n, "samples", lufs, "LUFS, true peak", peak, "dBFS, seam", round(join, 2))


if __name__ == "__main__":
    for name in sys.argv[1:] or PIECES:
        write(name, piece(name), PIECES[name]["lufs"])
