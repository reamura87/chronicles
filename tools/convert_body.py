"""Retarget the HM08 body to the game's walk rig. Units here are mm."""
from collections import defaultdict
from math import acos, cos, exp, hypot, sin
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


def thin(p, a, b, by):
    """Less round the bone from a to b, and all of its length."""
    along = sub(b, a)
    along = mul(along, 1/hypot(*along))
    off = sub(p, a)
    on = mul(along, dot(off, along))
    return add(a, add(on, mul(sub(off, on), by)))


class Swing:
    """The turn that takes direction `a` to `b`, or a share of it."""

    def __init__(self, a, b):
        a, b = mul(a, 1/hypot(*a)), mul(b, 1/hypot(*b))
        k = cross(a, b)
        self.angle = acos(dot(a, b))
        self.axis = mul(k, 1/hypot(*k))

    def turn(self, v, share):
        t = self.angle*share
        k = self.axis
        return add(add(mul(v, cos(t)), mul(cross(k, v), sin(t))), mul(k, dot(k, v)*(1-cos(t))))

    def back(self, v):
        return self.turn(v, -1)


# Shoulder, elbow and wrist at rest. Shoulders lie at 0.79 of the stature and
# slope down from the neck; wrists hang at the height of the hip joint.
FEMALE_ARM = (148, 1366, 0), (191, 1074, -20), (226, 851, 37)
MALE_ARM = (178, 1370, 0), (224, 1077, -20), (242, 854, 37)
# How thick upper arms and forearms are against the average of the source, and
# how much leaner hips and legs are.
SLIM = (.84, .90), (.88, .93)
LEAN = (.050, .110), (.0, .04)
# Where the skin is evened out: people are dressed, and what lies under the
# clothes is a plain shape. The spot, how far it reaches, how much, how often.
PLAIN = (
    [((101, 1259, 139), 19, 1, 400), ((0, 845, 40), (34, 52, 60), .9, 40)],
    [((97, 1253, 129), 17, 1, 300), ((0, 855, 50), (40, 60, 70), .9, 30)],
)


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
        shoulder, elbow, wrist = MALE_ARM if male else FEMALE_ARM
        upper = segment(s, e, shoulder, elbow)
        lower = segment(e, w, elbow, wrist)
        axis = mul(sub(w, s), 1/hypot(*sub(w, s)))
        lowered = Swing(sub(e, s), sub(elbow, shoulder))
        level = shoulder[1]
        height = [(foot, 0), (ankle[1], 85), (knee[1], 480), (hip[1], 910),
                  (s[1], level), (top, 1503), (top+80, 1583)]
        result = {}
        for i in ids:
            xx, y, z = pts[i]
            x = abs(xx)
            h = curve(y, height)
            shift = curve(h, [(85, ankle[0]-92), (480, knee[0]-92),
                              (910, hip[0]-92), (1000, 0)])
            side = x - shift*smooth(x/max(10, shift+15))
            depth = z - curve(h, [(85, ankle[2]), (480, knee[2]), (910, hip[2]),
                                  (level, s[2]), (1503, 37 if male else 31)])
            # The girdle ends at the joint the arm hangs from.
            side += (shoulder[0]-s[0])*smooth((x-45)/(s[0]-45))*smooth((h-1130)/170)
            neck = smooth((h-1390)/110)
            side *= 1-(.24 if male else .14)*neck
            depth *= 1-.18*neck
            trunk = (side, h, depth)
            p = x, y, z
            f = smooth(.5+dot(sub(p, e), axis)/107)
            limb = add(mul(thin(upper(p), shoulder, elbow, SLIM[male][0]), 1-f),
                       mul(thin(lower(p), elbow, wrist, SLIM[male][1]), f))
            # Relax and cup the hand slightly along the forearm.
            hand = smooth((wrist[1]+11-limb[1])/65)
            dx, dy, dz = sub(limb, wrist)
            limb = add(wrist, (dx*(1-.23*hand), dy*(1-.11*hand), dz*(1-.18*hand)))
            # Between trunk and arm the skin turns about the joint by its
            # share, as over a deltoid. Straight averaging of the lowered and
            # the raised place would square the shoulder.
            t = arm(i)
            raised = lowered.back(sub(limb, shoulder))
            rel = add(mul(sub(trunk, shoulder), 1-t), mul(raised, t))
            a, b, c = add(shoulder, lowered.turn(rel, t)) if 0 < t < 1 else (limb if t else trunk)
            seat, slim = LEAN[male]
            hips = seat*smooth((b-790)/110)*smooth((1060-b)/110)*(1-t)
            a -= a*hips
            c -= min(c+20, 0)*hips*1.6
            k = slim*smooth((870-b)/120)*smooth((b-60)/90)*(1-t)
            a -= (a-92)*k
            c -= (c-8)*k
            result[i] = (a if xx >= 0 else -a, b, c)
        for spot, reach, amount, times in PLAIN[male]:
            relax(result, spot, reach, amount, times, True)
            wide = tuple(2*r for r in reach) if isinstance(reach, tuple) else 2*reach
            relax(result, spot, wide, .7, 10)
            if not isinstance(reach, tuple):
                bridge(result, spot, reach)
        relax(result, (shoulder[0]+4, shoulder[1]+18, 0), 62, .5, 5)
        return [[round(v*10) for v in result[i]] for i in ids]

    near = defaultdict(set)
    inside = set(ids)
    for q in quads:
        for i, j in zip(q, q[1:]+q[:1]):
            if i in inside and j in inside:
                near[i].add(j)
                near[j].add(i)

    def bridge(at, spot, reach):
        """Lay the skin near a spot on one cubic through what is round it, on
        both sides, so that the finer points there leave no mark."""
        def far(p):
            return hypot(abs(p[0])-spot[0], p[1]-spot[1], p[2]-spot[2])
        spot = min((p for p in at.values() if p[0] > 0), key=far)
        out = (0., 0., 0.)
        for q in quads:
            if inside.issuperset(q):
                a, b, c, d = (at[i] for i in q)
                if a[0] > 0 and far(a) < 2*reach:
                    (e, f, g), (h, i, j) = sub(c, a), sub(d, b)
                    out = add(out, (f*j-g*i, g*h-e*j, e*i-f*h))
        up = mul(out, 1/hypot(*out))
        side = mul((up[2], 0., -up[0]), 1/hypot(up[0], up[2]))
        rise = (up[1]*side[2], up[2]*side[0]-up[0]*side[2], -up[1]*side[0])

        def place(p):
            off = sub((abs(p[0]), p[1], p[2]), spot)
            return dot(off, side)/reach, dot(off, rise)/reach, dot(off, up)

        def terms(u, v):
            return [u**i*v**j for i in range(4) for j in range(4-i)]
        rows = []
        for p in at.values():
            u, v, h = place(p)
            r = hypot(u, v)
            if .9 < r < 2.4 and far(p) < 3*reach:
                w = exp(-(r-1.2)**2)
                rows.append((w, terms(u, v), h))
        n = 10
        m = [[sum(w*t[r]*t[c] for w, t, _ in rows)+(1e-9 if r == c else 0) for c in range(n)]
             + [sum(w*t[r]*h for w, t, h in rows)] for r in range(n)]
        for r in range(n):
            top = max(range(r, n), key=lambda k: abs(m[k][r]))
            m[r], m[top] = m[top], m[r]
            m[r] = [x/m[r][r] for x in m[r]]
            for k in range(n):
                if k != r:
                    m[k] = [x-m[k][r]*y for x, y in zip(m[k], m[r])]
        for i, p in at.items():
            u, v, h = place(p)
            k = smooth((1.5-hypot(u, v))/.8) if far(p) < 3*reach else 0
            if k > 0:
                x, y, z = mul(up, k*(sum(c[-1]*t for c, t in zip(m, terms(u, v)))-h))
                at[i] = add(p, (x if p[0] > 0 else -x, y, z))

    def relax(at, spot, reach, amount, times, flat=False):
        """Even out the skin round a spot, on both sides. A flat patch keeps
        nothing but its rim."""
        share = {}
        for i, (x, y, z) in at.items():
            off = [abs(x)-spot[0], y-spot[1], z-spot[2]]
            far = sum((d/r)**2 for d, r in zip(off, reach if isinstance(reach, tuple) else (reach,)*3))
            if far < 6 and len(near[i]) > 2:
                share[i] = amount*(smooth(2-far) if flat else exp(-far))
        for _ in range(times):
            moved = {i: tuple(mean(at[j][k] for j in near[i]) for k in range(3)) for i in share}
            for i, w in share.items():
                at[i] = add(mul(at[i], 1-w), mul(moved[i], w))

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
