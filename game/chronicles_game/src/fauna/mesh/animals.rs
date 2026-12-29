use super::*;

/// Hinge is below the stop. The tongue sits just inside the closed muzzle
/// and curls down under its own weight when the mandible drops.
pub(super) fn jaw(belly: Vec3) -> Mesh {
    let mut b = Batch::new(Surface::Skin);
    tube_along(
        &mut b,
        &[
            Vec3::ZERO,
            Vec3::new(0., -0.011, 0.09),
            Vec3::new(0., -0.012, 0.144),
        ],
        &[(0.043, 0.021), (0.039, 0.018), (0.024, 0.013)],
        10,
        true,
        true,
        |_, n, _| {
            if n.y > 0.22 {
                srgb(0x401c20)
            } else {
                belly * 0.87
            }
        },
    );
    let start = b.start();
    tube_along(
        &mut b,
        &[
            Vec3::new(0., 0.004, 0.072),
            Vec3::new(0., 0.008, 0.111),
            Vec3::new(0., 0.007, 0.128),
            Vec3::new(0., 0.005, 0.136),
        ],
        &[
            (0.014, 0.005),
            (0.020, 0.006),
            (0.016, 0.005),
            (0.007, 0.003),
        ],
        10,
        false,
        true,
        |p, _, u| srgb(0xe38087) * (0.65 + 0.35 * u) * if p.x.abs() < 0.002 { 0.78 } else { 1. },
    );
    b.weight(start, |p| 2. + (p.z - 0.072).max(0.));
    b.mesh()
}

pub(super) fn whiskers(b: &mut Batch, side: f32, root: Vec3, len: f32) {
    for i in 0..5 {
        let t = i as f32 / 4.;
        let p = root * Vec3::new(side, 1., 1.) + Vec3::Y * len * 0.12 * t;
        let tip = Vec3::new(side, 0.6 * t - 0.38, 0.36 + 0.2 * t) * len;
        let start = b.start();
        let w = len * 0.0062;
        tube_along(
            b,
            &[p, p + tip * 0.5 + Vec3::Y * len * 0.08, p + tip],
            &[(w, w), (w * 0.65, w * 0.65), (w * 0.12, w * 0.12)],
            3,
            false,
            false,
            |_, _, u| Vec3::splat(0.42 + u * 0.38),
        );
        b.weight(start, |q| (q - p).length_squared() * (0.53 / len));
    }
}

/// Horizontal sections of a large cat's skull in millimetres. Each row
/// gives elevation, half-width and depth across the bridge, orbit, cheek
/// and temples. Whisker pads and the chin continue into the jaw.
pub(super) fn skull(head: &mut Batch, lion: bool, coat: Vec3, bib: Vec3, nose: Vec3) {
    const PROFILE: [(f32, f32, [f32; 10]); 17] = [
        (
            -167.,
            77.,
            [310., 310., 309., 307., 304., 300., 291., 274., 239., 177.],
        ),
        (
            -151.,
            112.,
            [378., 379., 379., 376., 370., 360., 341., 299., 248., 165.],
        ),
        (
            -126.,
            146.,
            [398., 399., 396., 390., 381., 357., 319., 276., 226., 156.],
        ),
        (
            -113.,
            156.,
            [397., 399., 399., 392., 384., 355., 316., 276., 221., 155.],
        ),
        (
            -99.,
            168.,
            [404., 413., 413., 406., 394., 363., 327., 281., 221., 156.],
        ),
        (
            -76.,
            184.,
            [408., 421., 416., 408., 389., 352., 325., 283., 216., 153.],
        ),
        (
            -58.,
            194.,
            [419., 421., 415., 401., 375., 349., 327., 277., 221., 151.],
        ),
        (
            -42.,
            202.,
            [438., 434., 419., 388., 355., 340., 322., 276., 215., 148.],
        ),
        (
            -26.,
            204.,
            [432., 427., 414., 378., 345., 333., 316., 271., 215., 146.],
        ),
        (
            -8.,
            201.,
            [407., 403., 392., 360., 337., 329., 316., 268., 205., 142.],
        ),
        (
            22.,
            191.,
            [380., 376., 365., 342., 331., 326., 311., 267., 208., 138.],
        ),
        (
            53.,
            181.,
            [362., 359., 350., 335., 324., 318., 308., 267., 202., 136.],
        ),
        (
            77.,
            179.,
            [354., 352., 348., 341., 336., 329., 313., 267., 204., 135.],
        ),
        (
            98.,
            176.,
            [342., 340., 337., 333., 330., 322., 308., 259., 199., 133.],
        ),
        (
            132.,
            163.,
            [310., 309., 306., 301., 295., 287., 269., 236., 190., 126.],
        ),
        (
            168.,
            139.,
            [257., 257., 256., 253., 247., 238., 223., 198., 164., 113.],
        ),
        (
            194.,
            86.,
            [182., 181., 180., 178., 176., 172., 166., 154., 137., 108.],
        ),
    ];
    const X: [f32; 10] = [0., 0.12, 0.24, 0.36, 0.48, 0.60, 0.74, 0.87, 0.963, 1.];
    const N: usize = 32;
    let ink = srgb(0x261a14);
    let mut rows = [[(Vec3::ZERO, Vec3::ZERO); N]; PROFILE.len()];
    for (i, (y, r, z)) in PROFILE.into_iter().enumerate() {
        for (j, sample) in rows[i].iter_mut().enumerate() {
            let k = j.min(N - j);
            let sign = if j <= N / 2 { 1. } else { -1. };
            let (x, d) = if k < 10 {
                (X[k] * r, z[k])
            } else {
                let a = (k - 9) as f32 * PI / 14.;
                (a.cos() * r, z[9] - a.sin() * r * 0.99)
            };
            let depth = if lion {
                d
            } else {
                d - (d - 285.).max(0.) * 0.055
            };
            // Scalloped upper lip and tapering mouth corners under
            // the whisker pads. Match both edges of the resting seam.
            let y = if (3..=4).contains(&i) && k <= 6 {
                let line = [-104., -107., -111., -114., -112., -108., -105.][k];
                line + if i == 3 { -4. } else { 4. }
            } else {
                y
            };
            // Zygomatic arch, recessed orbit, supraorbital ridge and
            // paired whisker pads. Keep the midline recessed at the lip.
            let frontal = smoothstep(160., 116., x) * smoothstep(170., 275., depth);
            let orbit = Vec2::new(x - 86., (y - 54.) * 1.3).length();
            let pad = Vec2::new(x - 51., (y + 82.) * 1.48).length();
            let bridge = 13. * smoothstep(55., 16., x) * smoothstep(132., 14., y);
            let brow = 11. * smoothstep(52., 11., (y - 93.).abs()) * smoothstep(18., 72., x);
            let cheek = 12. * smoothstep(78., 18., pad);
            let chin = smoothstep(-88., -167., y);
            let z = depth
                + frontal
                    * (brow + cheek + bridge * smoothstep(-76., -18., y)
                        - 14. * smoothstep(50., 13., orbit)
                        - 8. * chin);
            let p = Vec3::new(sign * x * (1. - 0.16 * chin), y, z) * 0.001;
            let mut c = coat * (0.69 + 0.18 * mottle(p * 1.7, 3.));
            if k <= 8 {
                let r = Vec2::new(x - 87., (y - 54.) * 1.35).length();
                let orbit = smoothstep(58., 14., r);
                let brow =
                    smoothstep(29., 6., (y - 79. - 0.09 * x).abs()) * smoothstep(33., 79., x);
                let pad = smoothstep(39., 78., -y) * smoothstep(128., 69., x);
                let cheek = smoothstep(33., -36., y) * smoothstep(83., 154., x);
                c = c.lerp(
                    bib * 0.94,
                    pad.max(cheek * 0.53)
                        .max(brow * if lion { 0.43 } else { 0.83 }),
                );
                let tear = smoothstep(22., 4., (x - 69. - 0.25 * (y - 52.)).abs())
                    * smoothstep(-32., 28., y)
                    * smoothstep(78., 49., y);
                c = c.lerp(ink, (orbit * 0.90).max(tear * 0.91));
                if lion {
                    let socket = smoothstep(65., 21., r) * smoothstep(97., 54., y);
                    c *= 1. - 0.55 * socket;
                    let eye_line = smoothstep(40., 12., (y - 20.).abs())
                        * smoothstep(52., 20., (x - 107.).abs());
                    c = c.lerp(bib, eye_line * 0.45);
                }
                if k == 3 && (10..=11).contains(&i) {
                    c = c.lerp(ink, 0.93);
                }
                if !lion && ((i == 9 && k >= 6) || (i == 8 && k == 6) || (i == 6 && k >= 5)) {
                    c = c.lerp(ink, 0.96);
                }
                if ((i == 7 || i == 8) && k < 3) || (i == 6 && k < 2) {
                    c = if i == 8 { nose * 0.46 } else { nose * 0.84 };
                }
                if (i == 3 && k < 6) || (k == 0 && (4..=5).contains(&i)) {
                    c = ink;
                }
            }
            *sample = (p, c);
        }
    }
    let point = |i: usize, j: usize| {
        let (p, c) = rows[i][j];
        let across = rows[i][(j + 1) % N].0 - rows[i][(j + N - 1) % N].0;
        let up = rows[(i + 1).min(rows.len() - 1)][j].0 - rows[i.saturating_sub(1)][j].0;
        (p, across.cross(up).normalize_or(Vec3::Z), c)
    };
    for i in 1..rows.len() {
        for j in 0..N {
            let k = (j + 1) % N;
            let (a, na, ca) = point(i - 1, j);
            let (b, nb, cb) = point(i - 1, k);
            let (c, nc, cc) = point(i, k);
            let (d, nd, cd) = point(i, j);
            if i == 4 && !(6..N - 6).contains(&j) {
                // Fold the lining behind the lip. The lower fold moves
                // with the chin, revealing the fixed canines as it drops.
                let fold = |mut p: Vec3| {
                    p.z -= 0.054 * smoothstep(0.327, 0.385, p.z);
                    p.x *= 1. - 0.07 * smoothstep(0.327, 0.385, p.z);
                    p
                };
                let (e, f, g, h) = (fold(a), fold(b), fold(c), fold(d));
                let gum = srgb(0x421f20);
                let throat = srgb(0x190d0e);
                let up = Vec3::Y;
                if b != f {
                    push_tri_ccw(head, a, b, f, up, up, up, ca, cb, gum);
                }
                if a != e {
                    push_tri_ccw(head, a, f, e, up, up, up, ca, gum, gum);
                }
                push_tri_ccw(head, e, f, g, na, nb, nc, gum, gum, throat);
                push_tri_ccw(head, e, g, h, na, nc, nd, gum, throat, throat);
                if c != g {
                    push_tri_ccw(head, h, g, c, -up, -up, -up, throat, throat, ink);
                }
                if d != h {
                    push_tri_ccw(head, h, c, d, -up, -up, -up, throat, ink, ink);
                }
            } else {
                push_tri_ccw(head, a, b, c, na, nb, nc, ca, cb, cc);
                push_tri_ccw(head, a, c, d, na, nc, nd, ca, cc, cd);
            }
        }
    }
    for (i, sign) in [(0, -1.), (rows.len() - 1, 1.)] {
        let p = Vec3::new(0., rows[i][0].0.y + 0.011 * sign, PROFILE[i].2[9] * 0.001);
        for j in 0..N {
            let (a, na, ca) = point(i, j);
            let (b, nb, cb) = point(i, (j + 1) % N);
            push_tri_ccw(head, a, b, p, na, nb, Vec3::Y * sign, ca, cb, ca);
        }
    }
    head.weight(0, |p| {
        let lip = -0.107 - 0.005 * smoothstep(0., 0.05, p.x.abs())
            + 0.007 * smoothstep(0.055, 0.118, p.x.abs());
        let lever = (p.z - 0.19).max(0.) * smoothstep(0.142, 0.067, p.x.abs());
        if p.y < lip && lever > 0. {
            4. + 0.32 * lever
        } else {
            0.
        }
    });
    // Teeth stay inside the closed muzzle. The taper curls back
    // towards the tongue and is exposed only when the jaw opens.
    let ivory = srgb(0xe3d5b9);
    let z = if lion { 0.384 } else { 0.377 };
    for side in [-1., 1.] {
        let x = side * 0.052;
        tube_along(
            head,
            &[
                Vec3::new(x, -0.093, z),
                Vec3::new(x, -0.12, z - 0.002),
                Vec3::new(x * 0.94, -0.145, z - 0.014),
            ],
            &[(0.01, 0.011), (0.007, 0.008), (0.001, 0.001)],
            4,
            false,
            false,
            |_, _, t| ivory * (0.32 + 0.44 * t),
        );
    }
}

/// Curved nasal leather. Sample the skull before emitting any triangles,
/// so the two nasal wings sit flush even on the shorter tiger muzzle.
pub(super) fn cat_nose(head: &mut Batch, pigment: Vec3) {
    let previous = head.surface;
    head.surface = Surface::Skin;
    let rows: [[(Vec3, Vec3); 11]; 5] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let s = j as f32 * 0.2 - 1.;
            let u = s.abs();
            let x = s * [0.023, 0.047, 0.056, 0.055, 0.044][i];
            let y = [-0.066, -0.054, -0.041, -0.029, -0.022][i]
                + u * u * [0.011, 0.009, 0.005, 0.002, -0.003][i];
            let skin = head.on_face(Vec3::new(x, y, 0.422), Vec3::Z, 0.064);
            let hole = (i == 2 && (0.49..0.91).contains(&u)) || (i == 1 && (u - 0.8).abs() < 0.04);
            let bump =
                [0.001, 0.007, 0.009, 0.006, 0.001][i] * (1. - u.powi(4)) - 0.003 * u.powi(6);
            let p = skin + Vec3::Z * if hole { 0.0018 } else { bump };
            (
                p,
                if hole {
                    srgb(0x100e0d)
                } else {
                    pigment * (0.44 + 0.48 * u)
                },
            )
        })
    });
    let sample = |i: usize, j: usize| {
        let (p, c) = rows[i][j];
        let u = rows[i][(j + 1).min(10)].0 - rows[i][j.saturating_sub(1)].0;
        let v = rows[(i + 1).min(4)][j].0 - rows[i.saturating_sub(1)][j].0;
        (p, u.cross(v).normalize_or(Vec3::Z), c)
    };
    for i in 1..5 {
        for j in 1..11 {
            let (a, n, ca) = sample(i - 1, j - 1);
            let (b, m, cb) = sample(i - 1, j);
            let (c, o, cc) = sample(i, j);
            let (d, l, cd) = sample(i, j - 1);
            push_tri_ccw(head, a, b, c, n, m, o, ca, cb, cc);
            push_tri_ccw(head, a, c, d, n, o, l, ca, cc, cd);
        }
    }
    head.surface = previous;
}

/// Concave pinna, rolled rim and convex back share a continuous outline.
pub(super) fn round_ear(b: &mut Batch, side: f32, center: Vec3, coat: Vec3, rim: Vec3, spot: Vec3) {
    let start = b.start();
    let rot = Quat::from_rotation_y(0.58 * side) * Quat::from_rotation_z(-0.54 * side);
    let inner = srgb(0x674133);
    let point = |i: usize, j: usize| {
        let (y, x) = (j as f32 * TAU / 12.).sin_cos();
        let radius = [0., 0.68, 0.87, 1., 0.77, 0.][i];
        let z = [-0.003, 0.019, 0.032, 0.020, -0.015, -0.028][i];
        let radial = Vec3::new(x, y, 0.);
        let n = match i {
            0 => Vec3::Z,
            1 => Vec3::Z - radial * 0.64,
            2 => Vec3::Z + radial * 0.14,
            3 => radial,
            4 => radial * 0.46 - Vec3::Z,
            _ => -Vec3::Z,
        };
        let col = match i {
            0 => rim * 0.72,
            1 => inner * (0.72 + 0.19 * y),
            2 => coat * (0.68 + 0.19 * y),
            5 => spot,
            _ => rim,
        };
        let local = Vec3::new(0.060 * x * (1. + 0.12 * y) * radius, 0.074 * y * radius, z);
        (center + rot * local, rot * n.normalize(), col)
    };
    for i in 0..5 {
        for j in 0..12 {
            let next = (j + 1) % 12;
            let (p, n, c) = point(i, j);
            let (q, m, d) = point(i + 1, j);
            let (r, o, e) = point(i + 1, next);
            let (s, l, g) = point(i, next);
            if i != 4 {
                push_tri_ccw(b, p, q, r, n, m, o, c, d, e);
            }
            if i != 0 {
                push_tri_ccw(b, p, r, s, n, o, l, c, e, g);
            }
        }
    }
    b.weight(start, |p| 1. + (p.y - center.y + 0.029).max(0.));
}

// Sections through the actual volume of the mane, from poll to brisket.
// The rim around the ears is tight. The cheeks flare out before tapering
// into the dark fringe. Each section is (height, half-width, front, back).
const RUFF: [[f32; 4]; 12] = [
    [0.228, 0., 0.012, 0.012],
    [0.208, 0.115, 0.112, -0.146],
    [0.161, 0.182, 0.167, -0.264],
    [0.092, 0.231, 0.199, -0.337],
    [0.006, 0.270, 0.222, -0.383],
    [-0.081, 0.295, 0.229, -0.400],
    [-0.182, 0.299, 0.239, -0.402],
    [-0.264, 0.277, 0.236, -0.367],
    [-0.340, 0.241, 0.223, -0.305],
    [-0.412, 0.181, 0.191, -0.207],
    [-0.463, 0.105, 0.144, -0.091],
    [-0.490, 0., 0.058, 0.058],
];

fn ruff(a: f32, row: usize) -> Vec3 {
    let [y, width, front, back] = RUFF[row];
    let (x, z) = a.sin_cos();
    let wave = (8. * a + 4. * y).sin() + 0.42 * (13. * a - 6. * y).cos();
    let radius = width * (1. + 0.026 * wave);
    Vec3::new(
        radius * x,
        y + 0.025 * width * wave,
        (front + back + z * (front - back)) * 0.5 + 0.031 * width * wave,
    )
}

fn ruff_color(p: Vec3) -> Vec3 {
    let light = smoothstep(-0.42, 0.23, p.y);
    let rim = smoothstep(-0.16, 0.25, p.z);
    let comb = 0.09 * mottle(p * 2.7, 1.09);
    srgb(0x382117).lerp(
        srgb(0xb57a43),
        0.03 + 0.34 * light * light + 0.19 * rim + comb,
    )
}

pub(super) fn mane(head: &mut Batch, body: &mut Batch, pivot: Vec3) {
    let previous = head.surface;
    const SIDES: usize = 24;
    let patch = |row: usize, col: usize| {
        let a = TAU * (col % SIDES) as f32 / SIDES as f32;
        let p = ruff(a, row);
        let across = ruff(a + 0.08, row) - ruff(a - 0.08, row);
        let down = ruff(a, (row + 1).min(RUFF.len() - 1)) - ruff(a, row.saturating_sub(1));
        let n = down
            .cross(across)
            .normalize_or(if row == 0 { Vec3::Y } else { Vec3::NEG_Y });
        (p, n, ruff_color(p))
    };
    let rings: [[_; SIDES]; RUFF.len()] =
        std::array::from_fn(|r| std::array::from_fn(|j| patch(r, j)));
    for outer in [false, true] {
        let mut emit = |r: usize, j: usize| {
            let (mut p, n, mut color) = rings[r][j % SIDES];
            let drop = smoothstep(-0.14, -0.49, p.y);
            // Mirror at whole columns only. Angle projection folds a
            // triangle's UVs as the collar tapers, leaving broad streaks.
            let row = r as u16;
            let col = j as u16;
            let bend = if outer {
                let grain = mottle(p, 8.4);
                let depth = (0.012 + 0.016 * grain)
                    * smoothstep(0.235, 0.14, p.y)
                    * smoothstep(-0.46, -0.28, p.y);
                p += (n + Vec3::new(0., -0.37, -0.51)) * depth;
                color *= 0.79 + 0.48 * grain;
                head.surface = Surface::Mane(8 + 16 * (col % 6).abs_diff(3), 264 + row * 7);
                0.029 + 0.048 * drop
            } else {
                head.surface = Surface::Mane(16 + 56 * (col % 8).abs_diff(4), 16 + row * 20);
                0.008 + 0.055 * drop
            };
            head.fibre(p, n, color, bend);
        };
        for row in 1..RUFF.len() {
            for j in 0..SIDES {
                if row < RUFF.len() - 1 {
                    emit(row - 1, j);
                    emit(row, j);
                    emit(row, j + 1);
                }
                if row > 1 {
                    emit(row - 1, j);
                    emit(row, j + 1);
                    emit(row - 1, j + 1);
                }
            }
        }
    }
    head.surface = previous;

    // Tapered tips grow from clusters buried in the undercoat.
    // The roots follow the volume while the ends lag behind it.
    for row in 0..11 {
        let count = [16, 24, 30, 34, 37, 38, 38, 36, 34, 29, 20][row];
        for i in 0..count {
            let seed = Vec3::new(i as f32, row as f32, 0.37);
            let j = mottle(seed, 18.);
            let k = mottle(seed, 4.1);
            let a = (i as f32 + row as f32 * 0.618 + 0.76 * j) * TAU / count as f32;
            let (x, z) = a.sin_cos();
            let upper = ruff(a, row);
            let lower = ruff(a, row + 1);
            let p = upper.lerp(lower, 0.12 + 0.78 * k);
            let tangent = (lower - upper).normalize();
            let across = (ruff(a + 0.11, row + 1) - ruff(a - 0.11, row + 1))
                .normalize_or(Vec3::new(z, 0., -x));
            let n = tangent.cross(across).normalize_or(Vec3::Y);
            let crown = smoothstep(0.04, 0.20, p.y);
            let bib = smoothstep(-0.18, -0.44, p.y);
            let swept = Vec3::new(
                x * (0.28 - 0.20 * bib),
                -1. + 1.06 * crown,
                -0.26 - 0.98 * crown + 0.33 * bib + 0.19 * (j - k),
            );
            let stream = swept + tangent * (0.48 - 0.34 * crown);
            let drift = (stream - n * stream.dot(n) * (0.48 + crown * 0.36)
                + n * (0.17 + 0.20 * j - crown * 0.21))
                .normalize_or(Vec3::NEG_Y);
            let side = drift.cross(n).normalize_or(across);
            let width = 0.0023 + 0.0031 * j;
            let len = 0.091 + 0.065 * k + 0.055 * bib - 0.031 * crown;
            let shade = ruff_color(p) * (0.74 + 0.42 * j);
            let root = p - n * (0.008 + 0.009 * j);
            let on_back = z < -0.26 && row > 2;
            let (part, base) = if on_back {
                (&mut *body, root + pivot)
            } else {
                (&mut *head, root)
            };
            let anchor = 0.008 + 0.068 * bib;
            let edge = |i: usize| {
                let u = i as f32 - 1.5;
                base + side * (u * width) + n * (0.0012 * u * u)
            };
            for s in 0..if row < 3 || row == 10 { 2 } else { 3 } {
                let v = mottle(seed, s as f32 * 19.27 + 1.);
                let r = mottle(seed, s as f32 * 3.91 - 3.);
                let length = len * (0.74 + 0.56 * v);
                let tip = base
                    + drift * length
                    + n * (0.026 + 0.029 * r - 0.016 * crown)
                    + side * ((s as f32 - 1.) * width * 2.1 + 0.033 * (v - 0.5));
                let col = shade * (0.77 + v * 0.46);
                // side = drift x normal, hence side x drift faces out.
                part.fibre(edge(s), n, shade, anchor);
                part.fibre(edge(s + 1), n, shade, anchor);
                part.fibre(
                    tip,
                    (n + side * (r - 0.5) * 0.55).normalize(),
                    col,
                    anchor + length,
                );
            }
        }
    }
}

pub(super) fn nose(b: &mut Batch, center: Vec3, w: f32, pigment: Vec3) {
    let old = b.surface;
    b.surface = Surface::Skin;
    let ink = srgb(0x180f0e);
    let rings = [
        Ring::new(center - Vec3::Z * w * 0.46, w * 0.79, w * 0.61),
        Ring::new(center, w, w * 0.58),
        Ring::new(center + Vec3::Z * w * 0.28, w * 0.84, w * 0.43),
    ];
    loft_smooth(b, &rings, 12, 1, false, true, |p, n, _| {
        let rel = (p - center) / w;
        let e = (rel.x.abs() - 0.56).abs() + (rel.y - 0.02).abs() * 0.68;
        ink.lerp(pigment, smoothstep(0.09, 0.35, e) * (0.74 + 0.22 * n.y))
    });
    for side in [-1., 1.] {
        add_ellipsoid(
            b,
            center + Vec3::new(side * 0.52, 0.04, 0.32) * w,
            Vec3::new(0.255, 0.115, 0.09) * w,
            Quat::from_rotation_z(0.26 * side),
            3,
            6,
            |_, _| ink * 0.28,
        );
    }
    b.surface = old;
}

pub(super) fn lip(b: &mut Batch, side: f32, root: Vec3, size: f32) {
    let curve = [
        Vec3::new(0., 0.33, 0.),
        Vec3::ZERO,
        Vec3::new(0.41, -0.11, -0.12),
        Vec3::new(0.85, -0.03, -0.52),
        Vec3::new(1., 0.045, -0.99),
    ];
    let points = curve.map(|p| root + p * Vec3::new(side, 1., 1.) * size);
    let w = 0.035 * size;
    tube_along(
        b,
        &points,
        &[(w, w), (w, w), (w, w), (w, w), (0.2 * w, 0.2 * w)],
        4,
        false,
        false,
        |_, _, _| srgb(0x291b16),
    );
}

pub(super) fn cat(variant: u8) -> RawSpeciesMeshes {
    let (coat, dark) = if variant == 0 {
        (srgb(0xad9278), srgb(0x493a33))
    } else {
        (srgb(0xd38a46), srgb(0x9c5229))
    };
    let bib = srgb(0xf2e5cd);
    let mut body = Batch::default();
    let rings = [
        Ring::new(Vec3::new(0., 0.215, -0.22), 0.029, 0.047),
        Ring::new(Vec3::new(0., 0.208, -0.175), 0.068, 0.081),
        Ring::new(Vec3::new(0., 0.214, -0.125), 0.071, 0.078),
        Ring::new(Vec3::new(0., 0.217, -0.067), 0.056, 0.061),
        Ring::new(Vec3::new(0., 0.205, 0.015), 0.061, 0.073),
        Ring::new(Vec3::new(0., 0.208, 0.102), 0.065, 0.081),
        Ring::new(Vec3::new(0., 0.224, 0.151), 0.058, 0.068),
        Ring::new(Vec3::new(0., 0.253, 0.186), 0.043, 0.048),
    ];
    loft_smooth(&mut body, &rings, 16, 2, true, true, |p, n, t| {
        let band = (p.z * 104. + n.y * 2. + t * 4. + 1.6 * mottle(p * 2., 1.4)).sin();
        let mark = smoothstep(0.31, 0.88, band) * (0.72 + 0.21 * n.y);
        coat.lerp(dark, mark)
            .lerp(bib, smoothstep(0.51, 0.88, -n.y))
            * (0.71 + 0.15 * mottle(p, 1.6))
    });
    let mut head = Batch::new(Surface::Face);
    let skull = [
        Ring::new(Vec3::new(0., -0.008, -0.029), 0.05, 0.049),
        Ring::new(Vec3::new(0., 0.012, 0.008), 0.053, 0.052),
        Ring::new(Vec3::new(0., 0.036, 0.037), 0.056, 0.055),
        Ring::new(Vec3::new(0., 0.039, 0.055), 0.059, 0.054),
        Ring::new(Vec3::new(0., 0.035, 0.077), 0.051, 0.042),
        Ring::new(Vec3::new(0., 0.025, 0.092), 0.034, 0.031),
        Ring::new(Vec3::new(0., 0.02, 0.103), 0.021, 0.017),
    ];
    // Keep a denser grid only around the face. Separate pale orbital
    // rims, the paired forehead markings and the sweep of the cheek bars.
    loft_smooth(&mut head, &skull, 28, 3, true, true, |p, n, _| {
        let x = p.x.abs();
        let y = p.y;
        let front = smoothstep(0.037, 0.077, p.z);
        let orbit = Vec2::new(x - 0.023, (y - 0.044) * 1.38).length();
        let eye = smoothstep(0.018, 0.009, orbit) * front;
        let rim = smoothstep(0.008, 0.001, (orbit - 0.017).abs()) * front;
        let bridge = smoothstep(0.016, 0.004, x) * smoothstep(0.068, 0.025, y) * front;
        let crown = smoothstep(0.054, 0.069, y);
        let ripple = 0.002 * mottle(p * 9., 1.6);
        let fork = (x - 0.01 - (y - 0.07) * 0.38 + ripple).abs();
        let outer = (x - 0.031 + (y - 0.07) * 0.18).abs();
        let brow = crown * smoothstep(0.008, 0.002, fork.min(outer));
        let sweep = y + 0.32 * (0.088 - p.z) + ripple;
        let cheek = smoothstep(0.034, 0.048, x)
            * smoothstep(0.006, 0.042, p.z)
            * smoothstep(
                0.009,
                0.002,
                (sweep - 0.047).abs().min((sweep - 0.026).abs()),
            );
        let chin = smoothstep(0.41, 0.86, -n.y);
        coat.lerp(bib, (rim * 0.58).max(bridge * 0.37).max(chin))
            .lerp(dark * 0.53, eye.max(brow).max(cheek))
            * (0.71 + 0.16 * mottle(p * 3., 6.))
    });
    add_ellipsoid(
        &mut head,
        Vec3::new(0., 0.004, 0.092),
        Vec3::new(0.021, 0.011, 0.019),
        Quat::IDENTITY,
        4,
        8,
        |_, n| bib * (0.8 + 0.13 * n.y),
    );
    mandible(&mut head, 0.043, 0.014, 0.009, 0.27);
    for s in [-1., 1.] {
        sculpt_ear(
            &mut head,
            Vec3::new(s * 0.039, 0.067, 0.044),
            Vec3::new(s * 0.35, 1., 0.13),
            0.049,
            0.031,
            0.003,
            dark,
            srgb(0xb98176),
            None,
        );
        eye(
            &mut head,
            Vec3::new(s * 0.023, 0.044, 0.091),
            0.0098,
            Vec3::new(s * 0.41, 0.11, 0.91).normalize(),
            srgb(0x898c51),
            srgb(0x271d19),
            Pupil::Vertical,
        );
        add_ellipsoid(
            &mut head,
            Vec3::new(s * 0.011, 0.016, 0.099),
            Vec3::new(0.017, 0.013, 0.014),
            Quat::from_rotation_y(s * 0.27),
            5,
            9,
            |_, n| coat.lerp(bib, 0.21 + 0.47 * smoothstep(0.45, -0.36, n.y)) * 0.72,
        );
        lip(&mut head, s, Vec3::new(0., 0.008, 0.11), 0.026);
        // Stagger the whisker follicles in two rows on the actual pad.
        let out = Vec3::new(s * 0.60, 0., 0.80);
        for j in 0..7 {
            let t = (j % 4) as f32 + 0.5 * (j / 4) as f32;
            let at = Vec3::new(
                s * (0.009 + 0.004 * t),
                0.014 + 0.004 * (j / 4) as f32 + 0.001 * t,
                0.11,
            );
            let root = head.on_face(at, out, 0.009);
            add_ellipsoid(
                &mut head,
                root,
                Vec3::splat(0.00079),
                Quat::IDENTITY,
                3,
                4,
                |_, _| dark,
            );
        }
        whiskers(&mut head, s, Vec3::new(0.021, 0.014, 0.105), 0.059);
    }
    nose(
        &mut head,
        Vec3::new(0., 0.027, 0.111),
        0.009,
        srgb(0xa3655a),
    );
    let mut tail = Batch::default();
    let points: [Vec3; 23] = std::array::from_fn(|i| {
        let t = i as f32 / 22.;
        Vec3::new(
            t * t * 0.032,
            0.274 * t - 0.066 * t.powi(8),
            -0.10 * (t * PI).sin() + t * t * 0.027,
        )
    });
    let radii: [_; 23] = std::array::from_fn(|i| {
        let r = 0.017 - 0.008 * i as f32 / 22.;
        (r, r)
    });
    tube_along(&mut tail, &points, &radii, 8, true, true, |_, _, t| {
        if (t * 39.).sin() > 0.2 || t > 0.9 {
            dark
        } else {
            coat
        }
    });
    let leg = |front| {
        make_anatomical_leg(
            0.196,
            if front { 0.028 } else { 0.038 },
            0.019,
            0.014,
            if front { 0.014 } else { 0.042 },
            if front { 0.008 } else { -0.032 },
            FootStyle::Paw,
            coat,
            bib,
            dark,
            front,
        )
    };
    RawSpeciesMeshes {
        body: body.torso(0.013, 40),
        head: head.mesh(),
        jaw: None,
        legs: [leg(true), leg(false)],
        tail: tail.mesh(),
        wings: None,
        rig: RigLayout {
            head_pivot: Vec3::new(0., 0.263, 0.185),
            tail_pivot: Vec3::new(0., 0.24, -0.203),
            leg_pivots: vec![
                Vec3::new(-0.035, 0.196, 0.107),
                Vec3::new(0.035, 0.196, 0.107),
                Vec3::new(-0.034, 0.196, -0.139),
                Vec3::new(0.034, 0.196, -0.139),
            ],
            wing_pivots: None,
            leg_swing: 0.52,
            gait_freq: 7.8,
            shadow_always: false,
        },
    }
}

pub(super) fn bird(variant: u8) -> RawSpeciesMeshes {
    let (back, bib) = if variant == 0 {
        (srgb(0x2e445b), srgb(0xb56734))
    } else {
        (srgb(0x796450), srgb(0xcabb99))
    };
    let ink = srgb(0x201e22);
    let mut body = Batch::new(Surface::Feather);
    let rings = [
        Ring::new(Vec3::new(0., 0.133, -0.115), 0.016, 0.018),
        Ring::new(Vec3::new(0., 0.116, -0.045), 0.051, 0.048),
        Ring::new(Vec3::new(0., 0.113, 0.026), 0.056, 0.060),
        Ring::new(Vec3::new(0., 0.132, 0.076), 0.041, 0.048),
        Ring::new(Vec3::new(0., 0.15, 0.09), 0.022, 0.029),
    ];
    loft_smooth(&mut body, &rings, 14, 3, true, true, |_, n, t| {
        let breast = smoothstep(0.30, 0.59, t) * smoothstep(0.51, 0.07, n.y);
        let belly = smoothstep(-0.42, -0.89, n.y) * smoothstep(0.72, 0.4, t);
        back.lerp(bib, breast).lerp(srgb(0xe5d8bf), belly)
    });
    let mut head = Batch::new(Surface::Feather);
    let skull = [
        Ring::new(Vec3::new(0., 0.001, -0.044), 0.027, 0.029),
        Ring::new(Vec3::new(0., 0.014, -0.018), 0.036, 0.039),
        Ring::new(Vec3::new(0., 0.021, 0.012), 0.041, 0.044),
        Ring::new(Vec3::new(0., 0.021, 0.036), 0.039, 0.04),
        Ring::new(Vec3::new(0., 0.021, 0.054), 0.029, 0.029),
        Ring::new(Vec3::new(0., 0.023, 0.068), 0.015, 0.016),
    ];
    loft_smooth(&mut head, &skull, 16, 2, true, true, |p, n, _| {
        let mask = smoothstep(0.012, 0.003, (p.y - 0.029).abs()) * smoothstep(0.01, 0.043, p.z);
        back.lerp(ink, mask).lerp(bib, smoothstep(0.34, 0.70, -n.y))
            * (0.78 + 0.17 * mottle(p * 4., 4.))
    });
    head.surface = Surface::Skin;
    tube_along(
        &mut head,
        &[
            Vec3::new(0., 0.021, 0.064),
            Vec3::new(0., 0.021, 0.086),
            Vec3::new(0., 0.017, 0.108),
        ],
        &[(0.014, 0.012), (0.009, 0.007), (0.001, 0.001)],
        8,
        false,
        true,
        |_, n, _| if n.y > 0. { ink } else { srgb(0x865432) },
    );
    let lower = head.start();
    tube_along(
        &mut head,
        &[
            Vec3::new(0., 0.011, 0.062),
            Vec3::new(0., 0.012, 0.084),
            Vec3::new(0., 0.016, 0.105),
        ],
        &[(0.012, 0.006), (0.008, 0.004), (0.001, 0.001)],
        6,
        false,
        true,
        |_, n, _| {
            if n.y > 0. {
                srgb(0x49291c)
            } else {
                srgb(0x9a693d)
            }
        },
    );
    head.weight(lower, |p| 4. + (p.z - 0.062).max(0.) * 0.45);
    let mut tail = Batch::new(Surface::Feather);
    for i in -3..=3 {
        add_feather(
            &mut tail,
            Vec3::ZERO,
            Vec3::new(i as f32 * 0.09, 0.06, -1.),
            Vec3::Y * 0.011,
            0.121,
            0.012,
            back,
            ink,
        );
    }
    let legs = [-1., 1.].map(|s| {
        add_realistic_eye(
            &mut head,
            Vec3::new(s * 0.034, 0.029, 0.047),
            0.0073,
            s,
            srgb(0x634226),
            ink,
            false,
        );
        let mut leg = Batch::new(Surface::Skin);
        let foot = Vec3::new(0., -0.084, 0.006);
        tube_along(
            &mut leg,
            &[Vec3::ZERO, Vec3::new(0., -0.035, -0.018), foot],
            &[(0.009, 0.009), (0.004, 0.004), (0.003, 0.003)],
            6,
            true,
            false,
            |_, _, _| srgb(0x966442),
        );
        for z in [-1., 0., 1., 2.] {
            let toe = if z == 2. {
                Vec3::new(0., -0.003, -0.022)
            } else {
                Vec3::new(z * 0.011, -0.003, 0.032)
            };
            tube_along(
                &mut leg,
                &[foot, foot + toe],
                &[(0.003, 0.003), (0.001, 0.001)],
                5,
                false,
                true,
                |_, _, _| srgb(0x754837),
            );
        }
        leg.limb(0.088, 2)
    });
    let wing = |s: f32| {
        let mut w = Batch::new(Surface::Feather);
        let fold = super::super::motion::wing(Species::Bird, s, 0., 0.);
        let inv = fold.inverse();
        // Build from closed dimensions so the tips sit above the tail.
        // The inverse rest pose keeps the spread primary fan articulated.
        add_ellipsoid(
            &mut w,
            inv * Vec3::new(s * 0.005, -0.017, -0.049),
            Vec3::new(0.011, 0.033, 0.069),
            inv * Quat::from_rotation_x(-0.16),
            6,
            11,
            |_, n| back * (0.8 + n.y * 0.11),
        );
        for layer in 0..3 {
            let k = layer as f32;
            for j in 0..8 {
                let t = j as f32 / 7.;
                let x = s * (0.004 + 0.007 * (PI * t).sin() + k * 0.0025);
                let root = Vec3::new(
                    x,
                    -0.045 + 0.05 * t + 0.004 * k,
                    -0.058 + 0.023 * k + 0.026 * t,
                );
                let span = Vec3::new(
                    s * 0.033,
                    -0.015 + 0.016 * t,
                    -0.136 + 0.039 * t + 0.031 * k,
                );
                let bend = Vec3::new(-s * (0.043 - 0.005 * k), -0.003 * (1. - t), 0.002);
                let width = inv * Vec3::new(0., -s * 0.0085, 0.);
                let base = back.lerp(ink, 0.62 - k * 0.23);
                let tip = if j % 4 == 0 || layer == 1 {
                    back * 1.32
                } else {
                    back * 0.85
                };
                vane(
                    &mut w,
                    inv * root,
                    inv * span,
                    inv * bend,
                    width,
                    [base, tip],
                    layer == 0,
                );
            }
        }
        w.mesh()
    };
    RawSpeciesMeshes {
        body: body.torso(0.01, 32),
        head: head.mesh(),
        jaw: None,
        legs,
        tail: tail.mesh(),
        wings: Some([wing(-1.), wing(1.)]),
        rig: RigLayout {
            head_pivot: Vec3::new(0., 0.15, 0.067),
            tail_pivot: Vec3::new(0., 0.13, -0.088),
            leg_pivots: vec![Vec3::new(-0.022, 0.088, 0.), Vec3::new(0.022, 0.088, 0.)],
            wing_pivots: Some([
                Vec3::new(-0.046, 0.14, 0.038),
                Vec3::new(0.046, 0.14, 0.038),
            ]),
            leg_swing: 0.44,
            gait_freq: 12.,
            shadow_always: false,
        },
    }
}
