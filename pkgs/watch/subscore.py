"""Score how well subtitles line up with a film's speech.

usage: watch-subscore REF.npz SUB.srt...
REF.npz is ffsubsync --serialize-speech output (speech per 10 ms).
Prints "<r> <lag> <path>" for each subtitle file: r is the correlation of
speech and subtitle timing at the best shift, lag is that shift in seconds.
Subtitles that belong to the film score about 0.25-0.3 and those that don't
about 0.1; well-synced ones have a lag near 0.
"""

import re
import sys

import numpy as np

RATE = 100  # ffsubsync's speech frames per second
MAX_LAG = 60 * RATE
TIMING = re.compile(
    r"(\d+):(\d+):(\d+)[,.](\d+)\s*-->\s*(\d+):(\d+):(\d+)[,.](\d+)"
)


def seconds(h, m, s, frac):
    return int(h) * 3600 + int(m) * 60 + int(s) + int(frac.ljust(3, "0")[:3]) / 1000


def timeline(path, length):
    sub = np.zeros(length)
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            if match := TIMING.search(line):
                g = match.groups()
                start = max(int(seconds(*g[:4]) * RATE), 0)
                end = min(int(seconds(*g[4:]) * RATE), length)
                sub[start:end] = 1
    return sub


def score(ref, sub):
    if sub.sum() < 30 * RATE:  # under 30 s of dialogue in the window
        return 0.0, 0.0
    r, s = ref - ref.mean(), sub - sub.mean()
    n = 1 << (2 * len(r) - 1).bit_length()
    xc = np.fft.irfft(np.fft.rfft(r, n) * np.conj(np.fft.rfft(s, n)), n)
    lags = np.r_[np.arange(0, MAX_LAG + 1), np.arange(-MAX_LAG, 0)]
    values = xc[lags]
    best = int(np.argmax(values))
    return values[best] / (np.linalg.norm(r) * np.linalg.norm(s)), lags[best] / RATE


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__.strip().splitlines()[2])
    with np.load(sys.argv[1]) as npz:
        ref = npz[npz.files[0]].astype(float).ravel()
    for path in sys.argv[2:]:
        try:
            r, lag = score(ref, timeline(path, len(ref)))
        except (OSError, ValueError) as err:
            print(f"watch-subscore: {path}: {err}", file=sys.stderr)
            r, lag = 0.0, 0.0
        print(f"{r:.3f} {lag:+.2f} {path}")


if __name__ == "__main__":
    main()
