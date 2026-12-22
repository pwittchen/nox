#!/usr/bin/env python3
"""Synthesize the attention sounds in assets/sounds/ (SPEC §7.11): soft, short tones with a
gentle attack, a fade-out and no sharp transients. The names are the values of
`terminal.attention_sound_name`. Usage: make_chime.py [name…] (default: all; needs afconvert)."""
import math, os, struct, subprocess, sys, tempfile, wave

RATE = 44100
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/sounds")


def sine(freq, t):
    return math.sin(2 * math.pi * freq * t)


def swell(t, attack):
    """Raised-cosine fade-in from 0 to 1 over `attack` seconds (0 before the start)."""
    return 0.0 if t <= 0 else 1.0 if t >= attack else 0.5 - 0.5 * math.cos(math.pi * t / attack)


def chime(t):
    """Two high, light partials (E6 + B6) with a touch of the octave."""
    s = 0.55 * sine(1318.5, t) + 0.30 * sine(1975.5, t) + 0.08 * sine(2637.0, t)
    return s * min(1.0, t / 0.025) * math.exp(-t * 9.0)


def marimba(t):
    """One muted wooden note (G5): the overtone dies away almost at once."""
    s = sine(784.0, t) * math.exp(-t * 11.0) + 0.12 * sine(784.0 * 3.9, t) * math.exp(-t * 45.0)
    return s * swell(t, 0.012)


def drop(t):
    """A small water drop: a short upward glide from 520 to 780 Hz."""
    k = 28.0  # glide rate; the phase is the integral of 780 - 260 * exp(-k t)
    phase = 780.0 * t - 260.0 * (1 - math.exp(-k * t)) / k
    return math.sin(2 * math.pi * phase) * swell(t, 0.02) * math.exp(-t * 13.0)


def duet(t):
    """Two mellow notes, a rising fourth (E5, A5)."""
    def note(freq, t):
        return (sine(freq, t) + 0.10 * sine(2 * freq, t)) * swell(t, 0.02) * math.exp(-max(t, 0) * 9.0)
    return 0.8 * note(659.3, t) + note(880.0, t - 0.13)


def glow(t):
    """A warm, low chord (A4 + E5 + A5) that swells in and out without a distinct start."""
    s = 0.55 * sine(440.0, t) + 0.30 * sine(659.3, t) + 0.12 * sine(880.0, t)
    return s * swell(t, 0.14) * math.exp(-t * 4.5)


def bass(t):
    """A deep, muffled note (A2). The soft octave and twelfth keep it audible on laptop speakers."""
    s = (sine(110.0, t) + 0.45 * sine(220.0, t) * math.exp(-t * 3.0)
         + 0.15 * sine(330.0, t) * math.exp(-t * 8.0))
    return s * swell(t, 0.04) * math.exp(-t * 5.5)


def wood(t):
    """Two soft knocks on a hollow piece of wood: short, inharmonic and dry."""
    def knock(freq, t):
        if t <= 0:
            return 0.0
        s = (sine(freq, t) * math.exp(-t * 38.0) + 0.35 * sine(2.57 * freq, t) * math.exp(-t * 70.0)
             + 0.10 * sine(4.95 * freq, t) * math.exp(-t * 130.0))
        return s * swell(t, 0.006)
    return knock(430.0, t) + 0.7 * knock(390.0, t - 0.12)


# name: (function, seconds, peak level, fade-out seconds). None keeps the function's own level.
SOUNDS = {
    "chime": (chime, 0.32, None, 0.015),
    "marimba": (marimba, 0.38, 0.24, 0.06),
    "drop": (drop, 0.30, 0.24, 0.06),
    "duet": (duet, 0.52, 0.22, 0.08),
    "glow": (glow, 0.75, 0.22, 0.20),
    "bass": (bass, 0.65, 0.30, 0.15),
    "wood": (wood, 0.32, 0.26, 0.06),
}


def render(name):
    fn, dur, peak, fade = SOUNDS[name]
    samples = [fn(i / RATE) for i in range(int(RATE * dur))]
    gain = 0.35 if peak is None else peak / max(abs(s) for s in samples)
    frames = [int(max(-1, min(1, s * gain)) * 32767) for s in samples]
    n = int(RATE * fade)
    for k in range(n):
        frames[-n + k] = int(frames[-n + k] * (1 - k / n))
    return frames


for name in sys.argv[1:] or SOUNDS:
    frames = render(name)
    with tempfile.TemporaryDirectory() as tmp:
        wav = os.path.join(tmp, "out.wav")
        with wave.open(wav, "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(RATE)
            w.writeframes(struct.pack(f"<{len(frames)}h", *frames))
        subprocess.run(["afconvert", "-f", "caff", "-d", "LEI16", wav, f"{OUT}/{name}.caf"], check=True)
    rms = math.sqrt(sum(f * f for f in frames) / len(frames)) / 32767
    step = max(abs(a - b) for a, b in zip(frames, frames[1:])) / 32767
    print(f"{name}: {len(frames) / RATE:.2f} s, peak {max(map(abs, frames)) / 32767:.2f}, "
          f"rms {rms:.3f}, largest step {step:.3f}, ends at {frames[-1]}")
