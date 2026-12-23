"""Bake the CC0 MakeHuman HM08 head, body and corneal section into Rust.

Usage: python tools/convert_face.py PATH/TO/makehuman/data
See docs/FACE.md for versions. No third party Python modules required.
"""
from collections import defaultdict
from math import hypot
from pathlib import Path
from statistics import mean
import sys

ROOT = Path(__file__).resolve().parents[1]
DATA = Path(sys.argv[1])
OUT = ROOT / "game/chronicles_game/src/face/anatomy.rs"


def rows(path):
    source = (DATA / path).read_text(encoding="utf-8")
    if "CC0" not in source[:500]:
        raise ValueError(f"Check the license of {path}")
    for line in source.splitlines():
        if line and not line.startswith("#"):
            yield line.split()


base, faces, eye_joint = [], [], set()
group = None
for tag, *values in rows("3dobjs/base.obj"):
    if tag == "v":
        base.append(tuple(map(float, values)))
    if tag == "g":
        group = values[0]
    if tag == "f":
        quad = tuple(int(v.split("/")[0]) - 1 for v in values)
        if group == "body" and min(base[i][1] for i in quad) > 6.12:
            faces.append(quad)
        if group == "joint-l-eye":
            eye_joint.update(quad)
assert len(base) == 19158 and len(faces) == 4182 and len(eye_joint) == 8

incident = defaultdict(list)
for face in faces:
    for i in face:
        incident[i].append(face)


def loop(start, second, size):
    """Walk opposite edges along one anatomical ring of the quad mesh."""
    ids = [start, second]
    while len(ids) < size:
        prev, curr = ids[-2:]
        used = {i for q in incident[curr] if prev in q for i in q}
        options = {q[(q.index(curr) + d) % 4] for q in incident[curr] for d in (-1, 1)}
        (other,) = options - used
        ids.append(other)
    return ids


mirror = {(-x, y, z): i for i, (x, y, z) in enumerate(base)}
lids = loop(6785, 6784, 28)
lids = lids[21:] + lids[:21]  # medial canthus, upper edge, lateral, lower
lips = {}
for row, pair in enumerate([(455, 7214), (466, 7222), (467, 7223), (509, 7257),
                            (468, 7224), (474, 7229), (520, 7267)], 1):
    arc = loop(*pair, 20)
    for k, i in enumerate(arc):
        lips[i] = lips[mirror[base[i]]] = row if k < 12 else -row

# Remove back-of-socket geometry and the throat. Rebuild these openings
# procedurally so their visible surfaces always end on the moving rim.
rim = {i for i, row in lips.items() if abs(row) == 7}
rim.update(lids)
rim.update(mirror[base[i]] for i in lids)
skin = set()
todo = [297]
while todo:
    i = todo.pop()
    for face in incident[i]:
        if face not in skin:
            skin.add(face)
            todo.extend(j for j in face if j not in rim)
faces = [q for q in faces if q in skin]
ids = sorted({i for q in faces for i in q})
index = {i: k for k, i in enumerate(ids)}
assert rim <= set(ids)
adj = defaultdict(set)
for face in faces:
    for i, j in zip(face, face[1:] + face[:1]):
        adj[i].add(j)
        adj[j].add(i)


def morph(name=None):
    pts = base.copy()
    if name:
        for idx, *delta in rows(f"targets/macrodetails/{name}.target"):
            i = int(idx)
            pts[i] = tuple(x + float(d) for x, d in zip(base[i], delta))
    ex, ey, ez = [mean(pts[i][k] for i in eye_joint) for k in range(3)]
    return {i: (x * 31 / ex, (y - ey) * 112 / (ey - pts[991][1]), (z - ez) * 31 / ex)
            for i in ids for x, y, z in [pts[i]]}


def diffuse(pins):
    field = pins.copy()
    active = set(pins)
    for _ in range(9):
        active.update({j for i in active for j in adj[i]})
        field = {i: pins[i] if i in pins else tuple(
            sum(field.get(j, (0, 0, 0))[k] for j in adj[i]) / len(adj[i]) for k in range(3)
        ) for i in active}
    return field


# Match both lid margins at the same 15 horizontal stations. Propagate
# corrections along the surface rather than through the thin eyelid.
stations = [-1, -.96, -.90, -.81, -.69, -.52, -.27, 0, .27, .52, .70, .83, .92, .975, 1]
lid_coords = {}
for k, i in enumerate(lids):
    t = stations[min(k, 28 - k)]
    for j in (i, mirror[base[i]]):
        lid_coords[j] = (t, 1 if k <= 14 else -1)
blink = diffuse({i: (s * (1 - t*t)**.68, 0, 0) for i, (t, s) in lid_coords.items()})
neutral = morph()


def fit(name, amount):
    shape = morph(name)
    points = {i: [a + (b - a) * amount for a, b in zip(neutral[i], shape[i])] for i in ids}
    pins = {}
    for i, (x, y, z) in points.items():
        if i in lid_coords:
            t, s = lid_coords[i]
            h = (1 - t*t)**.68
            pins[i] = ((31 + 13.5*t) * (1 if x > 0 else -1) - x,
                       1.35*t + (4.7 if s > 0 else -4.3)*h - y,
                       16.8 - 4*t*t - 1.5*t - z)
        if i in lips:
            row = lips[i]
            # Register the upper and lower vermilion. The inner two rings
            # touch at rest while the peaks of the Cupid's bow stay distinct.
            w = min(abs(x)/24, 1)
            u = max(0, (abs(row)-2)/5)
            seam = -67 + 1.2*w - 1.1*w*w
            target_y = seam + (1 if row > 0 else -1) * [9, 7.4, 5.8, 3.9, 2, .12, 0][abs(row)-1] * (1-w*w)
            pins[i] = (0, (target_y-y) * (.18+.82*min(u*1.45,1)), 0)
    delta = diffuse(pins)
    return {i: [round((x + d)*100) for x, d in zip(points[i], delta.get(i, (0, 0, 0)))] for i in ids}


shapes = [fit("asian-female-young", .57), fit("caucasian-female-young", .50),
          fit("caucasian-male-young", .68)]
# Meridional profile of the high-poly eye, resampled from the outer shell.
eye = [(float(x), float(y), float(z)) for tag, *v in rows("eyes/high-poly/high-poly.obj")
       if tag == "v" for x, y, z in [v[:3]] if float(x) > 0]
assert len(eye) == 532
cx, cy, apex = max(eye, key=lambda p: p[2])
samples = [(hypot(x-cx, y-cy)*100, (apex-z)*100) for x, y, z in eye]
profile = [round(min(d for r, d in samples if abs(r-t) < 1.6)*100) for t in range(0, 17, 2)]


def table(file, name, data, ty, per_line):
    print("#[rustfmt::skip]", file=file)
    print(f"pub(super) static {name}: [[{ty}; {len(data[0])}]; {len(data)}] = [", file=file)
    for i in range(0, len(data), per_line):
        print("    " + "".join("[" + ",".join(map(str, row)) + "]," for row in data[i:i+per_line]), file=file)
    print("];", file=file)


OUT.parent.mkdir(parents=True, exist_ok=True)
with OUT.open("w", encoding="utf-8", newline="\n") as out:
    print("// Generated by tools/convert_face.py from CC0 MakeHuman data. See docs/FACE.md.", file=out)
    print("// Three rest poses in 0.01 mm, signed lid influence, signed lip ring, lid rim flag.", file=out)
    table(out, "POINTS", [sum([shape[i] for shape in shapes], []) +
          [round(blink.get(i, (0,))[0]*10000), lips.get(i, 0), int(i in lid_coords)] for i in ids], "i16", 2)
    table(out, "QUADS", [[index[i] for i in q] for q in faces], "u16", 5)
    print(f"pub(super) const CORNEA: [i16; {len(profile)}] = {profile};", file=out)
    print(f"pub(super) const LID: [u16; {len(lids)}] = {[index[i] for i in lids]};", file=out)
print(f"{len(ids)} vertices, {len(faces)} quads, cornea {profile}")

sys.dont_write_bytecode = True
from convert_body import bake
bake(ROOT, rows, base, index, table)
