"""Render the same generated stereo scene with two measured pairs of short FIRs."""
import argparse
import base64
import json
from array import array
from pathlib import Path

import numpy as np

from blind_abx import RATE, match, rms, wav_bytes

ROOT = Path(__file__).resolve().parent
OUT = ROOT.parent / "target" / "spatial-audit"


def render(impulses, source):
    if impulses.size != 2048 or not np.isfinite(impulses).all():
        raise ValueError("Invalid impulse response")
    result = np.zeros_like(source)
    for side, ir in enumerate(impulses.reshape(2, 512, 2)):
        offset = int(np.argmax(abs(ir[:, side])))
        other = 1 - side
        energy = np.sum(ir ** 2, axis=0)
        if energy[side] <= energy[other] or energy[other] <= 0:
            raise ValueError("The measured stimulus was not directional")
        print(f"Side {side} · near/far {10*np.log10(energy[side]/energy[other]):.2f} dB")
        # Align the near ear only, preserving the time difference between ears.
        for ear in (0, 1):
            signal = np.convolve(source[side], ir[:, ear])
            result[ear] += signal[offset:offset + source.shape[1]]
    peak = np.max(abs(result))
    if not np.isfinite(peak) or peak <= 0:
        raise ValueError("No output")
    return array("h", np.rint(result.T.flatten() * 4800 / peak).astype("<i2").tobytes())


def scene():
    # Original four-second phrase. Alternating plucked notes, a center chord and soft attacks.
    out = np.zeros((2, RATE * 4))
    rng = np.random.default_rng(471)
    t = np.arange(int(RATE * .68)) / RATE
    for i, note in enumerate([52, 59, 64, 67, 71, 67, 59, 64]):
        hz = 440 * 2 ** ((note - 69) / 12)
        sound = sum(np.sin(2 * np.pi * t * hz * k) * np.exp(-(5 + k) * t) / k
                    for k in range(1, 10))
        sound += rng.standard_normal(t.shape) * np.exp(-82 * t) * .22
        sound *= np.minimum(1, t * 900) * np.minimum(1, (.68 - t) * 100)
        start = int((.08 + i * .45) * RATE)
        weights = [(1., 0.), (0., 1.), (.65, .65), (0., 1.), (1., 0.),
                   (.2, .8), (.8, .2), (.6, .6)][i]
        for ear, gain in enumerate(weights):
            out[ear, start:start + len(t)] += gain * sound
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--atmos-confirmed", action="store_true",
                        help="Only use after verifying the active Windows format for this measurement")
    args = parser.parse_args()
    src = scene()
    renders = match(*(render(np.fromfile(OUT / (name + ".ir"), dtype="<f4"), src)
                      for name in ("volume-tools", "windows")))
    print("RMS difference %.5f dB" % abs(20 * np.log10(rms(renders[0]) / rms(renders[1]))))
    audio = []
    for name, pcm in zip(("volume-tools", "windows"), renders):
        wav = wav_bytes(pcm)
        (OUT / (name + ".wav")).write_bytes(wav)
        audio.append("data:audio/wav;base64," + base64.b64encode(wav).decode("ascii"))
    title = "Windows · Atmos for Headphones açık" if args.atmos_confirmed else "Windows Spatial Audio"
    template = (ROOT / "blind_abx.html").read_text(encoding="utf-8")
    (OUT / "VolumeTools-ABX.html").write_text(
        template.replace("__AUDIO__", json.dumps(audio)).replace("__FORMAT__", title),
        encoding="utf-8")


if __name__ == "__main__":
    main()
