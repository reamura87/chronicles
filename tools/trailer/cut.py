"""Joins the takes in target/trailer into target/video/the-chronicles-9x16.mp4,
or with --wide those in target/trailer/wide into the-chronicles-16x9.mp4.

Every shot says which take, from which second, how long, and how many times
as fast. Needs numpy and ffmpeg. Run from the root of the repository.
"""
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

WIDE = "--wide" in sys.argv
SRC, OUT = Path("target/trailer/wide" if WIDE else "target/trailer"), Path("target/video")
PARTS = SRC / "parts"
PARTS.mkdir(parents=True, exist_ok=True)
OUT.mkdir(parents=True, exist_ok=True)
FPS, RATE, LONG = 30, 48000, 48.0 if WIDE else 60.0

# what it shows, loudness aimed at, shots
SCENES = [
    ("The village", -30, [("walk", 0.0, 3.4, 1)]),
    ("Bicara dengan NPC", -20, [("talk", 0.1, 1.3, 1), ("talk", 2.4, 6.55, 1)]),
    ("Warga saling mengobrol", -23, [("chat", 0.0, 3.7, 1)]),
    ("Kedekatan", -31, [("love", 4.6, 3.3, 1)]),
    ("Studio karakter", -20, [("studio", 1.3, 2.7, 1.5), ("studio", 6.0, 1.8, 1.4), ("studio", 9.85, 2.75, 1)]),
    ("Cuaca dan waktu", -29, [("rain", 0.0, 1.6, 1), ("sky", 17.5, 1.3, 1), ("sky", 21.9, 2.0, 1)]),
    ("Satu planet untuk dijelajahi", -30, [("land-polar", 1.2, 1.0, 1), ("land-savanna", 0.4, 1.0, 1), ("land-rainforest", 0.4, 1.0, 1),
      ("land-cherry", 0.0, 1.0, 1)]),
    ("Sungai dan samudra", -30, [("river", 2.2, 2.0, 1), ("sea", 0.6, 2.0, 1)]),
    ("Kumpulkan bahan", -31, [("work", 0.8, 1.5, 1)]),
    ("Bangun rumah", -31, [("build", 0.8, 1.4, 1), ("build", 4.2, 3.4, 7.9), ("build", 32.0, 0.8, 1)]),
    ("Membunuh NPC", -20, [("knife", 0.5, 0.8, 1), ("knife", 3.4, 5.5, 1), ("knife", 10.8, 1.8, 1), ("knife", 19.4, 2.0, 1),
      ("knife", 27.0, 1.8, 1)]),
    ("Night", -34, [("sky", 24.3, None, 1)]),
]
# The preview in the README. No knife here: anybody may open that page.
if WIDE:
    SCENES = [
        ("The village", -30, [("walk", 0.0, 3.6, 1)]),
        ("Talking", -20, [("talk", 0.1, 1.2, 1), ("talk", 2.1, 7.9, 1)]),
        ("Residents among themselves", -23, [("chat", 0.0, 3.5, 1)]),
        ("Closeness", -31, [("love", 6.0, 3.2, 1)]),
        ("The studio", -20, [("studio", 1.3, 2.7, 1.5), ("studio", 6.0, 1.8, 1.4), ("studio", 9.85, 2.75, 1)]),
        ("Weather", -29, [("rain", 0.0, 1.6, 1), ("sky", 17.5, 1.3, 1), ("sky", 21.9, 2.0, 1)]),
        ("One planet", -30, [("land-polar", 1.2, 1.1, 1), ("land-savanna", 0.4, 1.1, 1), ("land-cherry", 0.0, 1.1, 1)]),
        ("River and ocean", -30, [("river", 3.2, 2.4, 1), ("sea", 0.6, 2.2, 1)]),
        ("A house", -31, [("build", 0.8, 1.4, 1), ("build", 4.2, 3.4, 7.9), ("build", 32.0, 1.2, 1)]),
        ("Night", -34, [("sky", 24.3, None, 1)]),
    ]
# What the studio says about its keys is not for the film.
PLATE = "drawbox=x={}:y={}:w={}:h={}:color=0x0b1216:t=fill"
HINTS = {1.3: PLATE.format(30, 658, 284, 80), 6.0: PLATE.format(30, 376, 284, 80), 9.85: PLATE.format(30, 518, 284, 80)}


def sound(take, start, long):
    x = np.fromfile(SRC / f"{take}.f32", "<f4").reshape(-1, 2)
    a, n = round(start * RATE), round(long * RATE)
    x = x[a:a + n].copy()
    return np.pad(x, ((0, n - len(x)), (0, 0)))


def db(x):
    return 20 * np.log10(np.sqrt((x**2).mean()) + 1e-7)


shots, audio, at = [], [], 0.0
for _, aim, takes in SCENES:
    pieces = []
    for take, start, long, fast in takes:
        long = long or LONG - at
        frames = round((at + long) * FPS) - round(at * FPS)
        shots.append((take, start, frames, fast))
        x = sound(take, start, frames / FPS)
        ramp = np.minimum(1, np.arange(len(x)) / (0.04 * RATE))[:, None]
        pieces.append(x * ramp * ramp[::-1])
        at += frames / FPS
    x = np.concatenate(pieces)
    voiced = np.abs(x).max(1) > 10 ** (-40 / 20)
    x = x * 10 ** (min(aim - db(x[voiced] if voiced.sum() > RATE else x), 22) / 20)
    audio.append(x)
assert abs(at - LONG) < 1e-6, at

x = np.concatenate(audio)
x = np.pad(x, ((0, max(0, int(LONG * RATE) - len(x))), (0, 0)))[:int(LONG * RATE)]
x[-RATE:] *= np.linspace(1, 0, RATE)[:, None]
x.astype("<f4").tofile(PARTS / "sound.f32")


def cut(job):
    n, (take, start, frames, fast) = job
    look = [f"setpts=(PTS-STARTPTS)/{fast}", f"fps={FPS}", "setsar=1"]
    if take == "studio" and not WIDE:
        look.append(HINTS[start])
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(start), "-i", SRC / f"{take}.mp4", "-an",
                    "-vf", ",".join(look), "-frames:v", str(frames), "-c:v", "libx264", "-preset", "veryfast",
                    "-crf", "14", "-threads", "3", PARTS / f"{n:02}.mp4"], check=True)


with ThreadPoolExecutor(3) as pool:
    list(pool.map(cut, enumerate(shots)))
(PARTS / "list.txt").write_text("".join(f"file '{n:02}.mp4'\n" for n in range(len(shots))))
subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-i", PARTS / "list.txt", "-f", "f32le", "-ar", str(RATE),
                "-ac", "2", "-i", PARTS / "sound.f32", "-vf", f"fade=t=in:d=0.4,fade=t=out:st={LONG - 0.7}:d=0.7", "-af", "volume=4.5dB,alimiter=limit=0.84:level=0",
                "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k",
                "-movflags", "+faststart", "-t", str(LONG), OUT / ("the-chronicles-16x9.mp4" if WIDE else "the-chronicles-9x16.mp4")], check=True)
