"""Retarget the HM08 body to the game's walk rig. Units here are mm."""
from collections import defaultdict
from math import hypot
from statistics import mean


def sub(a, b):
    return tuple(x-y for x, y in zip(a, b))


def add(a, b):
    return tuple(x+y for x, y in zip(a, b))


def mul(a, k):
    return tuple(x*k for x in a)


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def cross(a, b):
    x, y, z = a
    i, j, k = b
    return y*k-z*j, z*i-x*k, x*j-y*i


def smooth(t):
    t = min(max(t, 0), 1)
    return t*t*(3-2*t)


def segment(a, b, c, d):
    """Shortest arc from ab to cd, scaling along the bone only."""
    u, v = sub(b, a), sub(d, c)
    src, dst = mul(u, 1/hypot(*u)), mul(v, 1/hypot(*v))
    k = cross(src, dst)

    def transform(point):
        p = sub(point, a)
        w = cross(k, p)
        rotate = add(w, mul(cross(k, w), 1/(1 + dot(src, dst))))
        stretch = mul(dst, dot(p, src)*(hypot(*v)/hypot(*u)-1))
        return add(c, add(p, add(rotate, stretch)))
    return transform


def curve(t, knots):
    if t < knots[0][0]:
        return knots[0][1]
    for (a, x), (b, y) in zip(knots, knots[1:]):
        if t < b:
            return x+(y-x)*(t-a)/(b-a)
    return knots[-1][1]


def bake(root, rows, base, head, table):
    joints = defaultdict(set)
    quads = []
    group = None
    for tag, *values in rows("3dobjs/base.obj"):
        if tag == "g":
            group = values[0]
        if tag == "f":
            q = tuple(int(v.split("/")[0])-1 for v in values)
            if group == "body" and min(base[i][1] for i in q) <= 6.12:
                quads.append(q)
            if group.startswith("joint-"):
                joints[group[6:]].update(q)
    body = {i for q in quads for i in q}
    seam = body.intersection(head)
    ids = sorted(body-seam)
    assert len(seam) == 46 and len(ids) == 9174 and len(quads) == 9196
    index = dict(head)
    index.update({i: len(head)+j for j, i in enumerate(ids)})

    def arm(i):
        x, y, _ = mul(base[i], 100)
        x = abs(x)
        if y < 0:
            return 0.
        half = 16 + 47*smooth((y-425)/99)
        boundary = 165 + max(0, 420-y)*.47 - 15*smooth((y-425)/130)
        return smooth(.5+(x-boundary)/(2*half))*smooth((600-y)/65)

    def fit(male):
        pts = [mul(v, 100) for v in base]
        sex = "male" if male else "female"
        for code, *delta in rows(f"targets/macrodetails/caucasian-{sex}-young.target"):
            i = int(code)
            pts[i] = add(pts[i], mul(map(float, delta), 100))

        def joint(name):
            return tuple(mean(pts[i][k] for i in joints["l-"+name]) for k in range(3))
        s, e, w = map(joint, ("shoulder", "elbow", "hand"))
        hip, knee, ankle = map(joint, ("upper-leg", "knee", "ankle"))
        foot = min(pts[i][1] for i in ids)
        top = min(pts[i][1] for i in seam)
        shoulder = (190 if male else 161, 1380, 0)
        elbow = (239 if male else 210, 1087, -20)
        wrist = (257 if male else 246, 864, 37)
        upper = segment(s, e, shoulder, elbow)
        lower = segment(e, w, elbow, wrist)
        axis = mul(sub(w, s), 1/hypot(*sub(w, s)))
        height = [(foot, 0), (ankle[1], 85), (knee[1], 480), (hip[1], 910),
                  (s[1], 1380), (top, 1503), (top+80, 1583)]
        result = []
        for i in ids:
            xx, y, z = pts[i]
            x = abs(xx)
            h = curve(y, height)
            shift = curve(h, [(85, ankle[0]-92), (480, knee[0]-92),
                              (910, hip[0]-92), (1000, 0)])
            side = x - shift*smooth(x/max(10, shift+15))
            depth = z - curve(h, [(85, ankle[2]), (480, knee[2]), (910, hip[2]),
                                  (1380, s[2]), (1503, 37 if male else 31)])
            neck = smooth((h-1390)/110)
            side *= 1-(.24 if male else .14)*neck
            depth *= 1-.18*neck
            trunk = (side, h, depth)
            p = x, y, z
            f = smooth(.5+dot(sub(p, e), axis)/107)
            limb = add(mul(upper(p), 1-f), mul(lower(p), f))
            # Relax and cup the hand slightly along the forearm.
            hand = smooth((875-limb[1])/65)
            dx, dy, dz = sub(limb, wrist)
            limb = add(wrist,(dx*(1-.23*hand), dy*(1-.11*hand), dz*(1-.18*hand)))
            a, b, c = add(mul(trunk, 1-arm(i)), mul(limb, arm(i)))
            result.append([round(v*10) for v in (a if xx >= 0 else -a, b, c)])
        return result

    female, male = fit(False), fit(True)
    path = root / "game/chronicles_game/src/body/data.rs"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="\n") as out:
        print("// Generated from CC0 MakeHuman by tools/convert_face.py. See docs/FACE.md.", file=out)
        print("// Two rest poses (0.1 mm), arm weight (per mille). Neck shares head indices.", file=out)
        table(out, "POINTS", [a+b+[round(arm(i)*1000)]
                              for i, a, b in zip(ids, female, male)], "i16", 3)
        table(out, "QUADS", [[index[i] for i in q] for q in quads], "u16", 5)
    print(f"{len(ids)} body vertices, {len(seam)} welded neck vertices, {len(quads)} quads")
