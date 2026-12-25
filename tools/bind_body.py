"""Bind the baked head and body to the bones of `chronicles_motion`.

Usage: python tools/bind_body.py PATH/TO/makehuman/data
Run it after tools/convert_face.py: it reads the two tables that one writes.
See docs/BODY.md. Needs numpy and scipy.

Every point of the shared cage gets up to four bones.
  Limbs: ramps along the bones, with a half joint at shoulder, elbow, hip and
  knee that keeps the volume of a deep bend.
  Hands and hips: heat from the bones (Baran and Popovic 2007), solved on the
  open pose of the CC0 MakeHuman base, where fingers and thighs stand apart.
"""
from collections import defaultdict
from pathlib import Path
import re
import sys

import numpy as np
import scipy.sparse as sp
import scipy.sparse.linalg as sla

ROOT = Path(__file__).resolve().parents[1]
GAME = ROOT / "game/chronicles_game/src"
DATA = Path(sys.argv[1])

CORE = ["Pelvis", "Loin", "Ribs", "Chest", "Neck", "Nape", "Head"]
FINGERS = ["Thumb", "Index", "Middle", "Ring", "Little"]
SIDE = (["Clavicle", "Deltoid", "Arm", "ArmLow", "Elbow", "Forearm", "ForearmLow", "Hand"]
        + [f"{f}{k}" for f in FINGERS for k in (1, 2, 3)]
        + ["Hip", "Thigh", "ThighLow", "Knee", "Shin", "Foot", "Toe"])
# In the order of crates/chronicles_motion/src/bone.rs.
BONES = {n: k for k, n in enumerate(CORE + [s + n for s in "RL" for n in SIDE])}


def rows(path):
    source = (DATA / path).read_text(encoding="utf-8")
    if "CC0" not in source[:500]:
        raise ValueError(f"Check the license of {path}")
    for line in source.splitlines():
        if line and not line.startswith("#"):
            yield line.split()


def table(path, name):
    source = (GAME / path).read_text(encoding="utf-8")
    start = source.index("= [", source.index(name + ":")) + 3
    body = source[start:source.index("];", start)]
    return np.array([[int(x) for x in r.split(",") if x.strip()]
                     for r in re.findall(r"\[([^\]]*)\]", body)])


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


HEAD = table("face/anatomy.rs", "POINTS")
BODY = table("body/data.rs", "POINTS")
QUADS = np.concatenate([table("face/anatomy.rs", "QUADS"), table("body/data.rs", "QUADS")])
H, N = len(HEAD), len(HEAD) + len(BODY)

# The points of the open pose that the body table was made from.
base = np.array([list(map(float, v)) for t, *v in rows("3dobjs/base.obj") if t == "v"])
markers, low, high = defaultdict(set), set(), set()
group = None
for tag, *values in rows("3dobjs/base.obj"):
    if tag == "g":
        group = values[0]
    if tag == "f":
        q = [int(v.split("/")[0]) - 1 for v in values]
        if group == "body":
            (low if min(base[i][1] for i in q) <= 6.12 else high).update(q)
        if group.startswith("joint-"):
            markers[group[6:]].update(q)
IDS = sorted(low - high)
assert len(IDS) == len(BODY)


def rest(male):
    """The cage as body.rs stands it, metres, and the share of the arm."""
    head = HEAD[:, 6:9] if male else HEAD[:, :3]
    head = head * 1e-5 + [0, 1.616, 0.071]
    k = 3 if male else 0
    body, arm = BODY[:, k:k + 3] * 1e-4, BODY[:, 6] * 1e-3
    h = body[:, 1].copy()
    body[:, 1] -= 0.014 * smooth((h - 1.434) / 0.072)
    trunk = (1 - arm) * smooth((h - 0.79) / 0.16) * smooth((1.46 - h) / 0.12)
    body[:, 2] -= trunk * (0.026 * np.exp(-((h - 1.112) / 0.19) ** 2) + 0.010)
    foot = smooth((0.192 - h) / 0.129)
    body[:, 1] += (0.029 - h * 0.42) * foot
    body[:, 2] *= 1 - foot * 0.20
    return np.concatenate([head, body]), np.concatenate([np.zeros(H), arm])


def heat(points, bones, mask, allowed):
    """How much each bone, a pair of ends, warms each point in the mask."""
    ids = np.where(mask)[0]
    local = -np.ones(N, int)
    local[ids] = np.arange(len(ids))
    corners = local[QUADS]
    corners = corners[(corners >= 0).all(1)]
    faces = np.concatenate([corners[:, [0, 1, 2]], corners[:, [0, 2, 3]]])
    v, n = points[ids], len(ids)
    rows_, cols, values, area = [], [], [], np.zeros(n)
    for k in range(3):
        i, j, o = faces[:, k], faces[:, (k + 1) % 3], faces[:, (k + 2) % 3]
        a, b = v[i] - v[o], v[j] - v[o]
        cross = np.linalg.norm(np.cross(a, b), axis=1)
        cot = np.clip((a * b).sum(1) / np.maximum(cross, 1e-12), 0, 50) / 2
        rows_ += [i, j, i, j]
        cols += [j, i, i, j]
        values += [-cot, -cot, cot, cot]
        np.add.at(area, o, cross / 6)
    laplace = sp.csr_matrix((np.concatenate(values), (np.concatenate(rows_), np.concatenate(cols))), (n, n))
    far = np.zeros((n, len(bones)))
    for s, (a, b) in enumerate(bones):
        ab = b - a
        t = np.clip(((v - a) @ ab) / max(ab @ ab, 1e-12), 0, 1)
        far[:, s] = np.linalg.norm(v - (a + t[:, None] * ab), axis=1)
    far = np.where(allowed[ids], far, 1e3)
    near = far.min(1)
    source = far <= near[:, None] * 1.0001
    source = source / source.sum(1)[:, None]
    warm = np.maximum(area, 1e-12) / np.maximum(near, 1e-3) ** 2
    solve = sla.splu((laplace + sp.diags(warm)).tocsc())
    return ids, solve.solve(source * warm[:, None])


def bind(male):
    opened = base * 0.1
    sex = "male" if male else "female"
    for code, *delta in rows(f"targets/macrodetails/caucasian-{sex}-young.target"):
        opened[int(code)] += np.array(list(map(float, delta))) * 0.1
    mark = {n: opened[sorted(i)].mean(0) for n, i in markers.items()}
    at, arm = rest(male)
    # Only hips and hands need the open pose, and the head has neither.
    points = np.concatenate([at[:H], opened[IDS]])
    left = points[:, 0] > 0
    x, h, z = abs(at[:, 0]), at[:, 1], at[:, 2]

    def joint(name, side):
        return mark[("l-" if side == "L" else "r-") + name]

    # Trunk and neck by height. Joints tilt: the front lies lower.
    steps = [np.ones(N)]
    for y, half, tilt in [(1.010, .066, .12), (1.120, .062, .18), (1.245, .064, .24),
                          (1.440, .032, .10), (1.490, .026, .22), (1.533, .022, .45)]:
        steps.append(np.minimum(steps[-1], smooth((h + tilt * z - y) / (2 * half) + .5)))
    steps.append(np.zeros(N))
    trunk = np.stack([steps[k] - steps[k + 1] for k in range(7)], 1)

    # Hips.
    bones, label = [], []

    def add(name, a, b):
        label.append(name)
        bones.append((np.array(a, float), np.array(b, float)))

    pelvis, spine, waist = mark["pelvis"], mark["spine-4"], mark["spine-2"]
    hips = {s: joint("upper-leg", s) for s in "LR"}
    add("P", pelvis, spine)
    add("P", spine, waist)
    for s, sign in (("L", 1), ("R", -1)):
        add("P", pelvis + [0, .02, 0], hips[s] + [-.02 * sign, .03, 0])
        add("P", spine, hips[s] + [.01 * sign, .075, -.005])
        knee = joint("knee", s)
        add(s, hips[s] + (knee - hips[s]) * .06, knee)
    label = np.array(label)
    allowed = np.ones((N, len(bones)), bool)
    allowed[:, label == "L"] = (points[:, 0] > -.012)[:, None]
    allowed[:, label == "R"] = (points[:, 0] < .012)[:, None]
    trunkish = arm < .02
    ids, w = heat(points, bones, trunkish & (h < 1.10) & (h > .46), allowed)
    thigh = np.zeros((N, 2))
    thigh[ids, 0] = w[:, label == "R"].sum(1)
    thigh[ids, 1] = w[:, label == "L"].sum(1)
    below = trunkish & (h <= .46)
    thigh[below] = np.stack([~left, left], 1)[below]
    # The waist belongs to the trunk, whatever the heat says.
    thigh = np.clip(thigh * smooth((1.030 - h) / .09)[:, None], 0, 1)

    # Hands: the palm, then fifteen finger bones.
    hand = np.zeros((N, 2, 16))
    for side, s in enumerate("RL"):
        bones, label = [], []
        wrist = joint("hand", s)
        for f in range(5):
            j = [joint(f"finger-{f + 1}-{k}", s) for k in (1, 2, 3, 4)]
            if f:
                add(0, wrist + (j[0] - wrist) * .12, wrist + (j[0] - wrist) * .90)
            else:
                add(0, wrist, wrist + (j[0] - wrist) * .8)
            for k in range(3):
                span = j[k + 1] - j[k]
                add(1 + 3 * f + k, j[k] + span * (.10 if k else .04), j[k] + span * .94)
        mask = (arm > .5) & (h < .905) & (left == (s == "L"))
        ids, w = heat(points, bones, mask, np.ones((N, len(bones)), bool))
        label = np.array(label)
        for k in range(16):
            hand[ids, side, k] = w[:, label == k].sum(1)
        hand[ids, side] /= hand[ids, side].sum(1)[:, None]

    out = np.zeros((N, len(BONES)))
    for side, s in enumerate("RL"):
        on = (left == (s == "L")).astype(float)

        def give(name, w):
            out[:, BONES[s + name]] += w

        shoulder, elbow, wrist = (joint(n, s) for n in ("shoulder", "elbow", "hand"))
        upper, lower = elbow - shoulder, wrist - elbow
        axis = (wrist - shoulder) / np.linalg.norm(wrist - shoulder)
        folded = smooth(.5 + (points - elbow) @ axis / .070)
        along = np.clip((points - shoulder) @ upper / (upper @ upper), 0, 1)
        beyond = np.clip((points - elbow) @ lower / (lower @ lower), 0, 1)
        cuff = smooth(.5 + (.866 - h) / .046) * (arm > .5)
        a = arm * on
        # Shoulder girdle: trapezius, shoulder blade, outer chest.
        give("Clavicle", smooth((x - .040) / .105) * smooth((h - 1.215 - .10 * smooth(z / .06)) / .135)
             * smooth((1.475 - h) / .05) * on * (1 - a))
        # The half joint takes most where trunk and arm share the skin evenly.
        half = .42 * a * (1 - a) * 4
        give("Deltoid", half * a)
        limb = a * (1 - half)
        bend = 4 * folded * (1 - folded) * .62
        give("Elbow", limb * (1 - cuff) * bend)
        twist = smooth((along - .18) / .62)
        give("Arm", limb * (1 - folded) * (1 - bend) * (1 - twist))
        give("ArmLow", limb * (1 - folded) * (1 - bend) * twist)
        twist = smooth((beyond - .20) / .62)
        give("Forearm", limb * folded * (1 - bend) * (1 - cuff) * (1 - twist))
        give("ForearmLow", limb * folded * (1 - bend) * (1 - cuff) * twist)
        held = hand[:, side].sum(1) > 0
        give("Hand", limb * cuff * np.where(held, hand[:, side, 0], 1))
        for f, name in enumerate(FINGERS):
            for k in range(3):
                give(f"{name}{k + 1}", limb * cuff * hand[:, side, 1 + 3 * f + k])
        leg = thigh[:, side] * (1 - a)
        knee = smooth(.5 + (.48 - h) / .150)
        ankle = smooth(.5 + (.112 - .10 * z - h) / .070)
        half = 4 * leg * (1 - leg) * .40 * smooth((h - .70) / .08)
        give("Hip", leg * half)
        leg = leg * (1 - half)
        bend = 4 * knee * (1 - knee) * .60
        twist = smooth((.80 - h) / .26)
        give("Thigh", leg * (1 - knee) * (1 - bend) * (1 - twist))
        give("ThighLow", leg * (1 - knee) * (1 - bend) * twist)
        give("Knee", leg * bend)
        ball = smooth(.5 + (z - (.137 if male else .122)) / .030) * smooth((.10 - h) / .03)
        shin = leg * knee * (1 - bend)
        give("Shin", shin * (1 - ankle))
        give("Foot", shin * ankle * (1 - ball))
        give("Toe", shin * ankle * ball)
    left_over = 1 - out.sum(1)
    assert left_over.min() > -1e-6
    out[:, :7] += trunk * np.maximum(left_over, 0)[:, None]
    return out


def settle(w):
    """A little averaging over the surface takes the edges off the ramps."""
    i = np.concatenate([QUADS[:, k] for k in range(4)] * 2)
    j = np.concatenate([QUADS[:, (k + d) % 4] for d in (1, 3) for k in range(4)])
    near = sp.csr_matrix((np.ones(len(i)), (i, j)), (N, N))
    near.data[:] = 1
    near = sp.diags(1 / np.maximum(np.asarray(near.sum(1)).ravel(), 1)) @ near
    for _ in range(2):
        w = .5 * w + .5 * (near @ w)
    # The armpit is drawn out most when an arm goes up or round the knees.
    # Let more of the skin about it share that.
    (a, arm), (b, _) = rest(False), rest(True)
    h = (a[:, 1] + b[:, 1]) / 2
    soft = (smooth(arm / .08) * smooth((1 - arm) / .08) * smooth((1.41 - h) / .09) * .6)[:, None]
    for _ in range(24):
        w = w + soft * (near @ w - w)
    return w / w.sum(1)[:, None]


def pack(w):
    """The four strongest bones of each point, in 255 parts."""
    top = np.argsort(-w, 1, kind="stable")[:, :4]
    share = np.take_along_axis(w, top, 1)
    share = share / share.sum(1)[:, None] * 255
    parts = np.floor(share).astype(int)
    rest_ = share - parts
    for i in range(len(parts)):
        for k in np.argsort(-rest_[i], kind="stable")[:255 - parts[i].sum()]:
            parts[i, k] += 1
    return np.concatenate([np.where(parts > 0, top, 0), parts], 1)


# One table for both bodies: they differ by a few millimetres.
packed = pack(settle((bind(False) + bind(True)) / 2))


def text(b, after):
    """One byte. A digit after a zero would look like an octal number."""
    if after == 0 and 48 <= b < 56:
        return f"\\x{b:02x}"
    return {0: "\\0", 34: '\\"', 92: "\\\\"}.get(b) or (chr(b) if 32 < b < 127 else f"\\x{b:02x}")


# As one string, which costs the compiler nothing.
with (GAME / "body/weights.rs").open("w", encoding="utf-8", newline="\n") as out:
    print("// Generated from CC0 MakeHuman by tools/bind_body.py. See docs/BODY.md.", file=out)
    print("// Four bones and their shares of 255 for each point of the head, then the body.", file=out)
    print("#[rustfmt::skip]", file=out)
    print('pub(super) static WEIGHTS: &[u8] = b"\\', file=out)
    for i in range(0, len(packed), 6):
        row = [int(b) for r in packed[i:i + 6] for b in r]
        print("".join(map(text, row, [None] + row)) + "\\", file=out)
    print('";', file=out)
print(f"{len(packed)} points on {len(BONES)} bones")
