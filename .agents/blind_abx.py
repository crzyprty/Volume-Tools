"""Blind comparison of two pre-rendered headphone signals. No audio leaves the PC."""
import argparse
import io
import math
import secrets
import sys
import wave
from array import array
from pathlib import Path

RATE = 48000


def read_render(path):
    with wave.open(str(path), "rb") as source:
        if (source.getnchannels(), source.getsampwidth(), source.getframerate(),
                source.getcomptype()) != (2, 2, RATE, "NONE"):
            raise ValueError("Use stereo PCM16 WAV at 48 kHz")
        frames = source.getnframes()
        if not RATE <= frames <= 30 * RATE:
            raise ValueError("Use aligned excerpts of 1 to 30 seconds")
        pcm = array("h", source.readframes(frames))
        if len(pcm) != 2 * frames:
            raise ValueError("Incomplete WAV data")
        if sys.byteorder != "little":
            pcm.byteswap()
        return pcm


def rms(pcm):
    return math.sqrt(sum(x * x for x in pcm) / len(pcm))


def match(first, second):
    if len(first) != len(second) or not first or len(first) % 2:
        raise ValueError("Both excerpts need the same number of complete stereo frames")
    levels = [rms(x) for x in (first, second)]
    peaks = [max(map(abs, x)) for x in (first, second)]
    if min(levels) < 8 or max(peaks) >= 32767:
        raise ValueError("A signal is too quiet or reaches full scale")
    # Attenuate only. Both files receive the same target RMS with >= 6 dB headroom.
    target = min(*levels, *(16300 * l / p for l, p in zip(levels, peaks)))
    result = [array("h", (round(v * target / level) for v in data))
              for data, level in zip((first, second), levels)]
    if result[0] == result[1]:
        raise ValueError("Identical signals after level matching")
    if abs(20 * math.log10(rms(result[0]) / rms(result[1]))) > 0.1:
        raise ValueError("RMS levels differ by more than 0.1 dB")
    return result


def wav_bytes(pcm):
    out = io.BytesIO()
    with wave.open(out, "wb") as dest:
        dest.setparams((2, 2, RATE, 0, "NONE", ""))
        dest.writeframes(pcm.tobytes())
    return out.getvalue()


def probability(correct, n):
    return sum(math.comb(n, k) for k in range(correct, n + 1)) / (2 ** n)


def trial(renders, play, ask, bit):
    mapping = bit()
    key = bit()
    choices = {"a": mapping, "b": 1 - mapping, "x": key}
    heard = set()
    while True:
        reply = ask("A / B / X dinle  |  1 = X, A ile aynı  |  2 = X, B ile aynı  |  Q çık  ").strip().lower()
        if reply == "q":
            raise KeyboardInterrupt
        if reply in choices:
            play(renders[choices[reply]])
            heard.add(reply)
        elif reply in ("1", "2") and len(heard) == 3:
            correct = choices["a" if reply == "1" else "b"] == key
            break
    while True:
        pref = ask("Tercih  A / B / - (fark yok)  ").strip().lower()
        if pref == "q":
            raise KeyboardInterrupt
        if pref in ("a", "b", "-"):
            return correct, choices.get(pref, 2)


def self_test():
    a, b = match([500, -200] * 50, [300, 1500] * 50)
    assert abs(rms(a) - rms(b)) < 1
    assert len(wav_bytes(a)) == 244
    assert abs(probability(10, 10) - 1 / 1024) < 1e-8
    for x, y in [([0, 0], [50, 50]), ([100, 100], [200, 200]),
                 ([50, 40], [50, 40, 30, 60]), ([32767, 40], [40, 30])]:
        try:
            match(x, y)
        except ValueError:
            continue
        raise AssertionError("Invalid input accepted")
    for mapping in (0, 1):
        for key in (0, 1):
            bits = iter([mapping, key])
            answers = iter(["1", "a", "b", "x", "1" if mapping == key else "2", "a"])
            played = []
            result = trial([a, b], played.append, lambda _: next(answers), lambda: next(bits))
            assert result == (True, mapping) and played[2] == [a, b][key]
    print("ABX self-test OK")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--volume-tools", type=Path)
    parser.add_argument("--dolby", type=Path)
    parser.add_argument("--trials", type=int, default=16, choices=range(8, 41))
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.volume_tools or not args.dolby:
        parser.error("Supply both --volume-tools and --dolby")
    import winsound
    renders = [wav_bytes(x) for x in match(read_render(args.volume_tools), read_render(args.dolby))]
    print("Aynı sahnenin hizalanmış kayıtlarını kullanın. Çıkışta ek ses efektlerini kapatın.")
    print("Düşük sesle başlayın. Her turda A ve B etiketleri yeniden atanır.")
    score, preferences = 0, [0, 0, 0]
    for n in range(args.trials):
        print(f"\nTur {n+1}/{args.trials}")
        ok, pref = trial(renders, lambda data: winsound.PlaySound(data, winsound.SND_MEMORY),
                         input, lambda: secrets.randbelow(2))
        score += ok
        preferences[pref] += 1
    print(f"Doğru {score}/{args.trials} · şans altında tek yönlü p = {probability(score,args.trials):.5f}")
    print(f"Tercih · Volume Tools {preferences[0]} · Dolby {preferences[1]} · eşit {preferences[2]}")


if __name__ == "__main__":
    try:
        main()
    except (KeyboardInterrupt, EOFError):
        sys.exit("Oturum tamamlanmadı. Sonuç hesaplanmadı.")
    except (ValueError, wave.Error, OSError, RuntimeError) as exc:
        sys.exit(str(exc))
