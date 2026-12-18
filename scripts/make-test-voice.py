"""Writes engine/tests/fixtures/voice.wav: 1.5 s of an invented speech-like voice,
48 kHz mono 16-bit, with the six syllables of "Hello, can you hear me".

The voice is made here, from a pulse train through vowel resonators, so it is
this project's own work: it is not a recording of a person or the output of
another company's speech software. It is the same on every run.

    python scripts/make-test-voice.py
"""

import wave
from pathlib import Path

import numpy as np
from scipy.signal import lfilter

RATE = 48_000
SECONDS = 1.5
OUT = Path(__file__).resolve().parent.parent / "engine" / "tests" / "fixtures" / "voice.wav"

# Vowel formants in Hz (F1, F2, F3), as in standard tables of an adult male voice.
VOWELS = {
    "EH": (530, 1840, 2480),
    "OW": (570, 840, 2410),
    "AE": (660, 1720, 2410),
    "UW": (300, 870, 2240),
    "IY": (270, 2290, 3010),
}

# (vowel, start s, end s, pitch Hz at start, pitch Hz at end, loudness, breathy start s)
SYLLABLES = [
    ("EH", 0.10, 0.30, 118, 132, 0.9, 0.04),  # hel-
    ("OW", 0.34, 0.60, 132, 104, 0.8, None),  # -lo
    ("AE", 0.72, 0.92, 112, 126, 1.0, None),  # can
    ("UW", 0.94, 1.12, 126, 118, 0.8, None),  # you
    ("IY", 1.17, 1.33, 122, 138, 0.9, 1.12),  # hear
    ("IY", 1.35, 1.46, 138, 100, 0.7, None),  # me
]

rng = np.random.default_rng(7)
n = int(RATE * SECONDS)
t = np.arange(n) / RATE


def ramp(start, end, a, b):
    """`a` before `start`, `b` after `end`, straight between."""
    return np.interp(t, [start, end], [a, b])


# The pitch and the loudness over time.
pitch = np.full(n, 110.0)
loud = np.zeros(n)
for _, s, e, p0, p1, level, _ in SYLLABLES:
    inside = (t >= s) & (t < e)
    pitch[inside] = np.interp(t[inside], [s, e], [p0, p1])
    rise, fall = 0.025, 0.045
    envelope = np.minimum(1.0, np.minimum((t - s) / rise, (e - t) / fall))
    loud = np.maximum(loud, np.where(inside, np.clip(envelope, 0, 1) * level, 0.0))
pitch *= 1 + 0.006 * np.cumsum(rng.standard_normal(n)) / np.sqrt(n / 40)  # slow drift

# Glottal source: a band-limited pulse train that follows the pitch.
phase = np.cumsum(pitch / RATE)
jitter = 1 + 0.01 * rng.standard_normal(int(phase[-1]) + 2)
source = np.zeros(n)
last = 0
for k in range(1, int(phase[-1]) + 1):
    at = int(np.searchsorted(phase, k))
    if at >= n:
        break
    source[at] += jitter[k]
    last = at
source = lfilter([1.0], [1.0, -0.97], source)  # lip radiation and a soft slope
source -= np.convolve(source, np.ones(480) / 480, mode="same")  # remove the drift

# The vocal tract: three resonators whose formants glide between the vowels.
formants = np.zeros((3, n))
for i in range(3):
    track = np.full(n, float(VOWELS["EH"][i]))
    for vowel, s, e, *_ in SYLLABLES:
        mid = (s + e) / 2
        inside = (t >= s - 0.04) & (t < e + 0.04)
        track[inside] = np.interp(t[inside], [s, mid], [track[inside][0], VOWELS[vowel][i]])
        track[(t >= mid) & (t < e + 0.04)] = VOWELS[vowel][i]
    formants[i] = track

voiced = np.zeros(n)
frame = 240  # 5 ms
states = [np.zeros(2) for _ in range(3)]
for start in range(0, n, frame):
    chunk = slice(start, min(n, start + frame))
    x = source[chunk]
    for i, bandwidth in enumerate((70.0, 110.0, 160.0)):
        f = formants[i][start]
        r = np.exp(-np.pi * bandwidth / RATE)
        a = [1.0, -2 * r * np.cos(2 * np.pi * f / RATE), r * r]
        x, states[i] = lfilter([1 - r], a, x, zi=states[i])
    voiced[chunk] = x

# Breath: the h of "hello" and "hear", and a little of it all through.
breath = lfilter([1.0, -1.0], [1.0], rng.standard_normal(n))
breath = lfilter([0.3], [1.0, -0.4], breath)
puff = np.zeros(n)
for _, s, _, _, _, _, b in SYLLABLES:
    if b is not None:
        puff += np.where((t >= b) & (t < s + 0.03), np.minimum(1, (t - b) / 0.01), 0.0)
puff = np.clip(puff, 0, 1) * 0.35

# Nasals ("can", "me") are quieter and duller: a soft dip at the end of the syllable.
dip = np.ones(n)
for s, e in ((0.84, 0.92), (1.40, 1.46)):
    dip *= 1 - 0.55 * np.clip((t - s) / (e - s), 0, 1) * ((t >= s) & (t < e))

signal = voiced * loud * dip + breath * (0.02 * (loud > 0) + puff) * 0.6
signal += 0.0015 * rng.standard_normal(n)  # the room's floor

signal = signal / np.max(np.abs(signal)) * 0.95
pcm = np.round(signal * 32767).astype("<i2")

with wave.open(str(OUT), "wb") as wav:
    wav.setnchannels(1)
    wav.setsampwidth(2)
    wav.setframerate(RATE)
    wav.writeframes(pcm.tobytes())

print(f"wrote {OUT} ({OUT.stat().st_size} bytes, {n / RATE:.2f} s)")
