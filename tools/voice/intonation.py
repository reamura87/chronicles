"""Measures how a feeling is spoken: the melody, the stress, the pauses and
the roughness, without keeping anything of the voice or of the words.

    python -I tools/voice/intonation.py LIST.csv OUT

LIST.csv has a line `file,speaker,feeling` for each recording. OUT gets
`patterns.json`, what each feeling does against the same speaker's middle, and
one picture for each feeling with its waves and melodies. Needs numpy, scipy
and matplotlib. Recordings stay where they are and are never copied.
"""
import csv
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from math import gcd
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import find_peaks, resample_poly

RATE = 16000
HOP = 160
WIDE = 640
LOW, HIGH = 65.0, 700.0
POINTS = 24


def read(path):
    rate, x = wavfile.read(path)
    x = x.astype(np.float64) / (np.iinfo(x.dtype).max if x.dtype.kind == "i" else 1.0)
    if x.ndim > 1:
        x = x.mean(1)
    k = gcd(rate, RATE)
    x = resample_poly(x, RATE // k, rate // k)
    return x - x.mean()


def melody(x):
    """Pitch in hertz (0 where there is none), how regular it is, and power."""
    n = max(0, (len(x) - WIDE) // HOP + 1)
    frames = np.lib.stride_tricks.sliding_window_view(x, WIDE)[::HOP][:n]
    power = np.sqrt((frames**2).mean(1) + 1e-12)
    a, b = int(RATE / HIGH), int(RATE / LOW)
    window = np.hanning(WIDE)
    pad = 2 * WIDE
    own = np.fft.irfft(np.abs(np.fft.rfft(window, pad)) ** 2)[: b + 2]
    spec = np.fft.rfft((frames - frames.mean(1, keepdims=True)) * window, pad)
    like = np.fft.irfft(np.abs(spec) ** 2)[:, : b + 2]
    like = like / (like[:, :1] + 1e-12) / (own / own[0])
    # The best way through the candidates of all frames, without leaps.
    lags = np.arange(a, b)
    score = like[:, a:b] - 0.012 * np.log2(lags / a)
    top = np.argsort(-score, 1)[:, :6]
    cost = np.zeros((n, 6))
    back = np.zeros((n, 6), int)
    for t in range(n):
        here = -score[t, top[t]]
        if t:
            leap = np.abs(np.log2(lags[top[t]][:, None] / lags[top[t - 1]][None]))
            way = cost[t - 1][None] + 0.55 * leap
            back[t] = way.argmin(1)
            here = here + way.min(1)
        cost[t] = here
    path = np.zeros(n, int)
    if n:
        path[-1] = cost[-1].argmin()
        for t in range(n - 1, 0, -1):
            path[t - 1] = back[t, path[t]]
    lag = lags[top[np.arange(n), path]]
    sure = like[np.arange(n), lag]
    left, mid, right = like[np.arange(n), lag - 1], sure, like[np.arange(n), lag + 1]
    bend = left - 2 * mid + right
    bend = np.where(np.abs(bend) > 1e-9, bend, np.inf)
    fine = lag + (0.5 * (left - right) / bend).clip(-0.5, 0.5)
    loud = power > max(0.06 * np.percentile(power, 95), 10 ** (-52 / 20))
    voiced = loud & (sure > 0.45)
    return np.where(voiced, RATE / fine, 0.0), np.clip(sure, 0.0, 0.999), power


def spread(v, low=5, high=95):
    return float(np.percentile(v, high) - np.percentile(v, low)) if len(v) else 0.0


def measure(path):
    x = read(path)
    hertz, sure, power = melody(x)
    on = hertz > 0
    if on.sum() < 15:
        return None
    said = np.flatnonzero(power > 0.08 * np.percentile(power, 95))
    a, b = said[0], said[-1] + 1
    hertz, sure, power, on = hertz[a:b], sure[a:b], power[a:b], on[a:b]
    tones = 12 * np.log2(np.where(on, hertz, 1.0) / 55.0)
    at = np.flatnonzero(on)
    whole = np.interp(np.arange(len(on)), at, tones[at])
    box = np.ones(5) / 5
    smooth = np.convolve(np.pad(whole, 2, mode="edge"), box, "valid")
    level = 20 * np.log10(power + 1e-6)
    quiet = level < np.percentile(level, 95) - 26
    # Silences of at least a tenth of a second, and swells of loudness.
    rests, run = [], 0
    for q in list(quiet) + [False]:
        if q:
            run += 1
        else:
            if run >= 10:
                rests.append(run * 0.01)
            run = 0
    slow = np.convolve(np.pad(power, 4, mode="edge"), np.hanning(9) / 4, "valid")
    crest, _ = find_peaks(slow, height=0.2 * slow.max(), prominence=0.12 * slow.max())
    # What trembles between four and nine times a second.
    line = smooth - np.convolve(np.pad(smooth, 15, mode="edge"), np.ones(31) / 31, "valid")
    spec = np.abs(np.fft.rfft(line * np.hanning(len(line)))) ** 2
    rate = np.fft.rfftfreq(len(line), 0.01)
    shake = spec[(rate > 4) & (rate < 9)].sum() / (spec[(rate > 0.8) & (rate < 20)].sum() + 1e-9)
    step = np.abs(np.diff(tones))[on[1:] & on[:-1]]
    tail = max(8, len(smooth) // 8)
    bands = np.abs(np.fft.rfft(x)) ** 2
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    bright = 10 * np.log10(bands[(f > 1500) & (f < 5000)].sum() / bands[(f > 80) & (f < 1000)].sum())
    grid = np.linspace(0, len(smooth) - 1, POINTS)
    noise = 10 * np.log10(sure[on] / (1 - sure[on]))
    return {
        "middle": float(np.median(tones[on])),
        "range": spread(tones[on]),
        "moves": float(np.abs(np.diff(smooth)).mean() * 100),
        "end": float(np.median(smooth[-tail:]) - np.median(tones[on])),
        "start": float(np.median(smooth[:tail]) - np.median(tones[on])),
        "peaks": float(len(crest) / (len(on) * 0.01)),
        "loudness_range": spread(level[~quiet], 10, 95),
        "rests": float(sum(rests) / (len(on) * 0.01)),
        "longest_rest": float(max(rests, default=0)),
        "clean": float(np.median(noise)),
        "uneven": float(np.median(step)) if len(step) else 0.0,
        "tremble": float(shake),
        "bright": float(bright),
        "seconds": len(on) * 0.01,
        "melody": (np.interp(grid, np.arange(len(smooth)), smooth) - np.median(tones[on])).tolist(),
        "stress": (np.interp(grid, np.arange(len(level)), level) - np.percentile(level, 95)).clip(-40).tolist(),
    }


def job(row):
    try:
        return row, measure(row["file"])
    except (OSError, ValueError) as e:
        return row, str(e)


def picture(out, feeling, rows):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    rows = rows[:4]
    fig, axes = plt.subplots(len(rows), 2, figsize=(13, 2.1 * len(rows)), squeeze=False)
    for (row, _), (left, right) in zip(rows, axes):
        x = read(row["file"])
        hertz, _, _ = melody(x)
        left.plot(np.arange(len(x)) / RATE, x, lw=0.3, color="#33608c")
        left.set_ylabel(row["speaker"], fontsize=8)
        t = np.arange(len(hertz)) * HOP / RATE
        right.plot(t[hertz > 0], hertz[hertz > 0], ".", ms=2.5, color="#b8442f")
        right.set_yscale("log")
        right.set_ylim(70, 700)
        right.set_yticks([100, 200, 400], ["100", "200", "400 Hz"])
        for ax in (left, right):
            ax.tick_params(labelsize=7)
            ax.set_xlim(0, len(x) / RATE)
    axes[0][0].set_title(f"{feeling}: gelombang", fontsize=10)
    axes[0][1].set_title(f"{feeling}: nada", fontsize=10)
    fig.tight_layout()
    fig.savefig(out / f"{feeling}.png", dpi=90)
    plt.close(fig)


def main():
    rows = list(csv.DictReader(open(sys.argv[1], encoding="utf-8"), fieldnames=["file", "speaker", "feeling"]))
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(4) as pool:
        all_ = list(pool.map(job, rows, chunksize=4))
    good = [(r, m) for r, m in all_ if isinstance(m, dict)]
    for r, m in all_:
        if not isinstance(m, dict):
            print("skipped", r["file"], m or "no voice in it")
    names = [k for k in good[0][1] if k not in ("melody", "stress")]
    # Everybody is measured against the middle of all their own feelings.
    base = {}
    for who in {r["speaker"] for r, _ in good}:
        kinds = {}
        for r, m in good:
            if r["speaker"] == who:
                kinds.setdefault(r["feeling"], []).append(m)
        base[who] = {k: float(np.mean([np.median([m[k] for m in v]) for v in kinds.values()])) for k in names}
    result = {}
    for feeling in sorted({r["feeling"] for r, _ in good}):
        mine = [(r, m) for r, m in good if r["feeling"] == feeling]
        result[feeling] = {
            "count": len(mine),
            "speakers": len({r["speaker"] for r, _ in mine}),
            "plain": {k: round(float(np.median([m[k] for _, m in mine])), 3) for k in names},
            "against_own_middle": {
                k: round(float(np.median([m[k] - base[r["speaker"]][k] for r, m in mine])), 3) for k in names
            },
            "melody": np.round(np.median([m["melody"] for _, m in mine], 0), 2).tolist(),
            "stress": np.round(np.median([m["stress"] for _, m in mine], 0), 1).tolist(),
        }
        picture(out, feeling, mine)
    (out / "patterns.json").write_text(json.dumps(result, indent=1), encoding="utf-8")
    show = ["middle", "range", "moves", "end", "peaks", "loudness_range", "rests", "clean", "uneven", "tremble", "bright"]
    print(f"{'':12}" + "".join(f"{s[:9]:>10}" for s in show))
    for feeling, r in result.items():
        v = {**r["plain"], "middle": r["against_own_middle"]["middle"]}
        print(f"{feeling:12}" + "".join(f"{v[s]:10.2f}" for s in show))


if __name__ == "__main__":
    main()
