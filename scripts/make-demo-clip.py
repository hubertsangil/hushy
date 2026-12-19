"""Makes the two clips for the website demo: site/public/demo/noisy.wav and clean.wav.

Everything in them is a real recording, cut from Freesound and released under CC0 1.0:

    demo-voice.wav   a person testing a microphone   Sadiquecat     freesound.org/s/817647
    demo-typing.wav  typing in an office             BeaconStudio   freesound.org/s/862604
    demo-fan.wav     a desk fan                      MWsfx          freesound.org/s/573692

The noise is mixed under the voice at a medium level. The clean clip is the noisy one after
RNNoise, the same noise stage the app uses (engine/examples/render.rs), with nothing done to it after.

    python scripts/make-demo-clip.py
"""

import subprocess
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "site" / "public" / "demo"
RATE = 48_000
LEAD, TAIL = 1.0, 0.7  # seconds of noise alone before and after the voice
TYPING_BELOW, FAN_BELOW = 13.0, 16.0  # dB under the voice


def read(path: Path) -> np.ndarray:
    with wave.open(str(path)) as w:
        assert w.getframerate() == RATE and w.getnchannels() == 1 and w.getsampwidth() == 2
        return np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16).astype(np.float64) / 32768


def write(path: Path, x: np.ndarray) -> None:
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype(np.int16).tobytes())


def db(x: np.ndarray) -> float:
    return float(20 * np.log10(np.sqrt(np.mean(x**2)) + 1e-9))


def speech_level(voice: np.ndarray) -> float:
    """The level of the voice while it speaks: 20 ms blocks within 26 dB of the loudest."""
    blocks = voice[: len(voice) // 960 * 960].reshape(-1, 960)
    level = np.sqrt(np.mean(blocks**2, axis=1))
    return db(blocks[level > level.max() * 0.05])


def bed(name: str, n: int, level: float) -> np.ndarray:
    """`n` samples of a noise recording at `level`, with its end faded into its start so it loops."""
    x = read(ROOT / "scripts" / name)
    fade = int(0.3 * RATE)
    assert len(x) >= n + fade, f"{name} is too short"
    out = x[:n].copy()
    up = np.sin(np.linspace(0, np.pi / 2, fade))
    out[:fade] = out[:fade] * up + x[n : n + fade] * up[::-1]
    return out * 10 ** ((level - db(out)) / 20)


def main() -> None:
    voice = read(ROOT / "scripts" / "demo-voice.wav")
    edge = int(0.04 * RATE)
    voice[:edge] *= np.linspace(0, 1, edge)
    voice[-edge:] *= np.linspace(1, 0, edge)

    at = int(LEAD * RATE)
    n = at + len(voice) + int(TAIL * RATE)
    level = speech_level(voice)
    noisy = bed("demo-typing.wav", n, level - TYPING_BELOW) + bed("demo-fan.wav", n, level - FAN_BELOW)
    noisy[at : at + len(voice)] += voice
    noisy *= 0.9 / np.max(np.abs(noisy))

    OUT.mkdir(parents=True, exist_ok=True)
    write(OUT / "noisy.wav", noisy)
    subprocess.run(
        ["cargo", "run", "-q", "-p", "hushy-engine", "--example", "render", "--", str(OUT / "noisy.wav"), str(OUT / "clean.wav")],
        cwd=ROOT,
        check=True,
    )

    clean = read(OUT / "clean.wav")
    quiet, voiced = slice(int(0.1 * RATE), at), slice(at, at + len(voice))
    print(f"noise only: noisy {db(noisy[quiet]):.1f} dB  clean {db(clean[quiet]):.1f} dB")
    print(f"voice:      noisy {db(noisy[voiced]):.1f} dB  clean {db(clean[voiced]):.1f} dB")


if __name__ == "__main__":
    main()
