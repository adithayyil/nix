"""Measure and fix subtitle timing against the speech in a few windows of a film.

usage:
  watch-subsync fit START:SPEECH.npz... -- SUB.srt...
  watch-subsync apply SHIFT SCALE IN.srt OUT.srt

fit: each SPEECH.npz is ffsubsync --serialize-speech output (speech per 10 ms)
for the audio from START seconds on. For each subtitle file it prints
"<r> <shift> <scale> <spread> <windows> <path>": r is how well subtitle timing matches
the speech (subtitles for the film score about 0.3, others about 0.1), the fix
is t -> t * scale + shift, and spread is how far, in seconds, any window is
from that fix (small: the windows agree), over that many usable windows.
Windows with little dialogue are left out. The scale is only fitted when the
windows show steady drift, as with a frame rate mismatch.

apply: rewrite IN.srt with that fix.
"""

import re
import sys

import numpy as np

RATE = 100  # ffsubsync's speech frames per second
MAX_LAG = 60 * RATE
MIN_DIALOGUE = 10 * RATE  # a window needs this much subtitle time to count
MIN_WINDOW_R = 0.2  # below this a window is mostly music or silence: ignored
STEADY = 1.0  # windows within this many seconds of each other agree
MIN_DRIFT = 1.5  # seconds of drift across the film before scale is fitted
MAX_DRIFT = 0.05  # largest frame rate ratio worth fixing (25 vs 23.976 is 4.3%)
TIMING = re.compile(r"(\d+):(\d+):(\d+)[,.](\d+)(\s*-->\s*)(\d+):(\d+):(\d+)[,.](\d+)")


def seconds(h, m, s, frac):
    return int(h) * 3600 + int(m) * 60 + int(s) + int(frac.ljust(3, "0")[:3]) / 1000


def stamp(t):
    ms = max(int(round(t * 1000)), 0)
    return f"{ms // 3600000:02d}:{ms // 60000 % 60:02d}:{ms // 1000 % 60:02d},{ms % 1000:03d}"


def cues(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return [
            (seconds(*g[:4]), seconds(*g[5:]))
            for g in (m.groups() for m in TIMING.finditer(f.read()))
        ]


def speech(path):
    with np.load(path) as npz:
        return npz[npz.files[0]].astype(float).ravel()


def window_fit(ref, subs, start):
    """Correlation and best shift (seconds to add to the subtitles) in one window."""
    sub = np.zeros(len(ref))
    for a, b in subs:
        i, j = int((a - start) * RATE), int((b - start) * RATE)
        if j > 0 and i < len(ref):
            sub[max(i, 0):min(j, len(ref))] = 1
    if sub.sum() < MIN_DIALOGUE:
        return None
    r, s = ref - ref.mean(), sub - sub.mean()
    n = 1 << (2 * len(r) - 1).bit_length()
    xc = np.fft.irfft(np.fft.rfft(r, n) * np.conj(np.fft.rfft(s, n)), n)
    lags = np.r_[np.arange(0, MAX_LAG + 1), np.arange(-MAX_LAG, 0)]
    values = xc[lags]
    best = int(np.argmax(values))
    return values[best] / (np.linalg.norm(r) * np.linalg.norm(s)), lags[best] / RATE


def fit(windows, path):
    subs = cues(path)
    found = []
    for start, ref in windows:
        w = window_fit(ref, subs, start)
        if w is not None and w[0] >= MIN_WINDOW_R:
            found.append((start + len(ref) / RATE / 2, *w))
    if not found:
        return 0.0, 0.0, 1.0, float("inf"), 0
    t = np.array([x[0] for x in found])
    r = float(np.mean([x[1] for x in found]))
    lag = np.array([x[2] for x in found])
    shift, scale, spread = float(np.median(lag)), 1.0, float(np.ptp(lag))
    if spread > STEADY and len(found) >= 3:
        # steady drift: lag = base + drift * t, so the fix is t * (1 + drift) + base
        drift, base = np.polyfit(t, lag, 1)
        residual = float(np.max(np.abs(lag - (base + drift * t))))
        if abs(drift) <= MAX_DRIFT and abs(drift) * np.ptp(t) >= MIN_DRIFT and residual <= STEADY / 2:
            shift, scale, spread = float(base), 1.0 + float(drift), residual
    return r, shift, scale, spread, len(found)


def apply(shift, scale, src, dst):
    def fix(m):
        g = m.groups()
        a = seconds(*g[:4]) * scale + shift
        b = seconds(*g[5:]) * scale + shift
        return stamp(a) + g[4] + stamp(b)

    with open(src, encoding="utf-8", errors="replace") as f:
        text = TIMING.sub(fix, f.read())
    with open(dst, "w", encoding="utf-8") as f:
        f.write(text)


def main(args):
    if len(args) == 5 and args[0] == "apply":
        apply(float(args[1]), float(args[2]), args[3], args[4])
    elif len(args) >= 4 and args[0] == "fit" and "--" in args:
        split = args.index("--")
        windows = []
        for spec in args[1:split]:
            start, path = spec.split(":", 1)
            windows.append((float(start), speech(path)))
        for path in args[split + 1:]:
            try:
                r, shift, scale, spread, n = fit(windows, path)
            except (OSError, ValueError) as err:
                print(f"watch-subsync: {path}: {err}", file=sys.stderr)
                continue
            print(f"{r:.3f} {shift:+.3f} {scale:.6f} {spread:.2f} {n} {path}")
    else:
        sys.exit("usage: watch-subsync fit START:SPEECH.npz... -- SUB.srt...\n"
                 "       watch-subsync apply SHIFT SCALE IN.srt OUT.srt")


if __name__ == "__main__":
    main(sys.argv[1:])
