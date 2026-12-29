//! Large wildlife. Coordinates are local metres, with the two sides of a
//! limb pair sharing a mesh. Both species use the existing pelt material.
use super::*;

/// Nasal leather wraps back into the muzzle at both edges. The nostrils
/// are recessed into the same surface so the rim catches grazing light.
fn nasal_pad(head: &mut Batch, center: Vec3, width: f32, ink: Vec3) {
    let old = head.surface;
    head.surface = Surface::Skin;
    let samples: [[(Vec3, Vec3); 21]; 11] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let u = (j as f32 - 10.) * 0.1;
            let v = (i as f32 - 5.) * 0.2;
            let wing = u.abs();
            let distance =
                Vec2::new((wing - 0.49) * 6.3, (v - 0.12 - 0.98 * (wing - 0.49)) * 3.4).length();
            let hollow = smoothstep(1.07, 0.61, distance);
            let rim = smoothstep(0.47, 0., (distance - 1.29).abs());
            // Tuck the perimeter under the curved bridge, including the
            // corners where the muzzle narrows behind the nasal wings.
            let edge = 1. - 0.32 * wing.powi(6) - 0.34 * v.powi(6);
            let x = (u * 1.37).sin() * (1. - 0.19 * v * v + 0.06 * v) * edge;
            let y = (0.57 * v + 0.11 * wing * wing - 0.06 * v * wing) * edge;
            let z = 0.67 - 0.64 * wing.powi(3) - 0.61 * v.powi(4) - 0.163 * hollow + 0.025 * rim
                - 0.09 * smoothstep(0.18, 0., wing) * (1. - v);
            let c = ink * (0.91 + 0.35 * rim + 0.12 * v - 0.82 * hollow);
            (center + Vec3::new(x, y, z) * width, c)
        })
    });
    let vertex = |i: usize, j: usize| {
        let (p, c) = samples[i][j];
        let dx = samples[i][(j + 1).min(20)].0 - samples[i][j.saturating_sub(1)].0;
        let dy = samples[(i + 1).min(10)][j].0 - samples[i.saturating_sub(1)][j].0;
        let n = dx.cross(dy).normalize_or(Vec3::Z);
        let recess = smoothstep(0.44, 0.14, c.y / ink.y);
        (p, n.lerp(Vec3::NEG_Y, recess * 0.9).normalize_or(n), c)
    };
    for i in 1..11 {
        for j in 1..21 {
            let (a, na, ca) = vertex(i - 1, j - 1);
            let (b, nb, cb) = vertex(i - 1, j);
            let (c, nc, cc) = vertex(i, j);
            let (d, nd, cd) = vertex(i, j - 1);
            push_tri_ccw(head, a, b, c, na, nb, nc, ca, cb, cc);
            push_tri_ccw(head, a, c, d, na, nc, nd, ca, cc, cd);
        }
    }
    head.surface = old;
}

/// A separate chin and lower lip inside the head mesh. Only the vertices
/// forward of the hinge drop with a call. A dark inner fold connects the
/// palate to the mouth floor even at maximum gape.
fn lower_jaw(head: &mut Batch, lip: Vec3, slope: f32, coat: Vec3) {
    let oral = srgb(0x251114);
    let line = srgb(0x180f0e);
    let profile = [
        (-0.212, 0.004, 0.104, 0.063),
        (-0.117, -0.005, 0.096, 0.042),
        (-0.052, -0.014, 0.088, 0.035),
        (-0.015, -0.013, 0.073, 0.030),
        (0.004, -0.008, 0.039, 0.019),
    ];
    let rings =
        profile.map(|(z, y, rx, ry)| Ring::new(lip + Vec3::new(0., y - slope * z, z), rx, ry));
    let start = head.start();
    loft_smooth(head, &rings, 14, 2, false, true, |p, n, _| {
        let y = p.y - lip.y + (p.z - lip.z) * slope;
        coat.lerp(line, smoothstep(-0.026, -0.009, y))
            .lerp(oral, smoothstep(0., 0.012, y))
            * (0.77 + n.y * 0.16)
    });
    let lever = |p: Vec3| (p.z - lip.z + 0.219).max(0.) * 0.24;
    head.weight(start, |p| 4. + lever(p));
    let start = head.start();
    let fold = [
        (-0.172, 0.075),
        (-0.097, 0.067),
        (-0.048, 0.052),
        (-0.024, 0.018),
    ]
    .map(|(z, rx)| Ring::new(lip + Vec3::new(0., 0.006 - slope * z, z), rx, 0.025));
    loft_smooth(head, &fold, 10, 1, false, true, |_, _, _| oral);
    head.weight(start, |p| {
        let y = p.y - lip.y + slope * (p.z - lip.z);
        4. + lever(p) * smoothstep(0.024, -0.01, y)
    });
}

pub(super) fn banteng(variant: u8) -> RawSpeciesMeshes {
    let bull = variant == 0;
    let coat = if bull { srgb(0x41332b) } else { srgb(0x9c5128) };
    let cream = srgb(0xe8ddc2);
    let ink = srgb(0x211b19);
    let mut body = Batch::default();
    let ridge = if bull { 0.125 } else { 0.053 };
    let rings = [
        Ring::new(Vec3::new(0., 1.03, -0.94), 0.167, 0.24),
        Ring::shaped(Vec3::new(0., 1.02, -0.74), 0.317, 0.391, 0.16, 0.037, 0.036),
        Ring::new(Vec3::new(0., 1.012, -0.49), 0.329, 0.37),
        Ring::new(Vec3::new(0., 0.975, -0.13), 0.342, 0.39),
        Ring::new(Vec3::new(0., 0.984, 0.18), 0.354, 0.432),
        Ring::shaped(Vec3::new(0., 1.05, 0.49), 0.33, 0.428, 0.15, ridge, 0.01),
        Ring::shaped(
            Vec3::new(0., 1.081, 0.67),
            0.287,
            0.388,
            0.14,
            ridge * 0.54,
            0.,
        ),
        Ring::new(Vec3::new(0., 1.136, 0.886), 0.213, 0.257),
        Ring::new(Vec3::new(0., 1.191, 1.014), 0.164, 0.19),
    ];
    loft_smooth(&mut body, &rings, 20, 2, true, true, |p, n, t| {
        let rump = smoothstep(0.14, 0., t) * smoothstep(1.34, 1.16, p.y);
        let stripe = smoothstep(0.90, 0.996, n.y) * if bull { 0.26 } else { 0.75 };
        coat.lerp(ink, stripe).lerp(cream, rump) * (0.73 + 0.13 * mottle(p, 1.) + 0.12 * n.y)
    });
    // The dewlap is part of the chest, with a thin, flexible lower edge.
    let throat = body.start();
    loft_smooth(
        &mut body,
        &[
            Ring::new(Vec3::new(0., 0.87, 0.63), 0.071, 0.115),
            Ring::new(
                Vec3::new(0., 0.883, 0.80),
                0.044,
                if bull { 0.217 } else { 0.142 },
            ),
            Ring::new(Vec3::new(0., 0.949, 0.953), 0.031, 0.118),
            Ring::new(Vec3::new(0., 1.06, 1.035), 0.025, 0.071),
        ],
        8,
        2,
        false,
        true,
        |_, n, _| coat * (0.65 + 0.18 * n.y),
    );
    body.weight(throat, |p| 0.05 * smoothstep(0.95, 0.7, p.y));

    let mut head = Batch::new(Surface::Face);
    let skull = [
        Ring::new(Vec3::new(0., -0.02, -0.134), 0.154, 0.173),
        Ring::new(Vec3::new(0., 0.004, 0.011), 0.188, 0.225),
        Ring::new(Vec3::new(0., 0.012, 0.13), 0.172, 0.213),
        Ring::new(Vec3::new(0., -0.049, 0.242), 0.143, 0.158),
        Ring::new(Vec3::new(0., -0.121, 0.355), 0.106, 0.096),
        Ring::new(Vec3::new(0., -0.154, 0.424), 0.111, 0.074),
    ];
    loft_smooth(&mut head, &skull, 18, 2, true, true, |p, n, t| {
        let brow = Vec3::new(p.x.abs() - 0.132, p.y - 0.128, p.z - 0.181).length();
        let rim = smoothstep(0.78, 0.97, t);
        coat.lerp(ink, smoothstep(0.11, 0.21, p.y) * 0.58)
            .lerp(cream, rim.max(smoothstep(0.068, 0.022, brow)))
            * (0.84 + 0.1 * n.y)
    });
    lower_jaw(&mut head, Vec3::new(0., -0.227, 0.421), 0.29, cream * 0.62);
    nasal_pad(&mut head, Vec3::new(0., -0.151, 0.408), 0.121, ink);
    for side in [-1., 1.] {
        add_realistic_eye(
            &mut head,
            Vec3::new(side * 0.155, 0.057, 0.186),
            0.029,
            side,
            srgb(0x804627),
            ink,
            true,
        );
        sculpt_ear(
            &mut head,
            Vec3::new(side * 0.146, 0.076, 0.018),
            Vec3::new(side * 0.99, -0.18, -0.17),
            0.219,
            0.082,
            0.021,
            coat,
            srgb(0xa47866),
            None,
        );
        let root = Vec3::new(side * 0.113, 0.174, 0.056);
        let size = if bull { 1. } else { 0.61 };
        let points = [
            (0., 0., 0.),
            (0.089, 0.023, -0.032),
            (0.204, 0.062, -0.083),
            (0.286, 0.159, -0.121),
            (0.306, 0.273, -0.127),
            (0.264, 0.384, -0.082),
            (0.186, 0.459, -0.021),
        ]
        .map(|(x, y, z)| root + Vec3::new(side * x, y, z) * size);
        let radii =
            [0.076, 0.065, 0.052, 0.041, 0.029, 0.016, 0.002].map(|r| (r * size, r * size * 0.91));
        head.surface = Surface::Skin;
        tube_along(&mut head, &points, &radii, 10, false, true, |_, n, u| {
            srgb(0xab9471).lerp(ink, smoothstep(0.22, 0.89, u)) * (0.78 + 0.13 * n.y)
        });
        head.surface = Surface::Face;
    }
    let mut tail = Batch::default();
    let switch = [
        Vec3::ZERO,
        Vec3::new(0., -0.16, -0.125),
        Vec3::new(0., -0.43, -0.142),
        Vec3::new(0., -0.67, -0.12),
        Vec3::new(0., -0.80, -0.132),
        Vec3::new(0., -0.914, -0.16),
    ];
    let radii = [0.047, 0.029, 0.018, 0.024, 0.054, 0.012].map(|r| (r, r));
    tube_along(&mut tail, &switch, &radii, 8, true, true, |_, _, u| {
        coat.lerp(ink, u)
    });
    for i in 0..16 {
        let (x, z) = (i as f32 * TAU / 16.).sin_cos();
        let n = Vec3::new(x, 0., z);
        bristles(
            &mut tail,
            switch[4] + n * 0.04,
            Vec3::new(x * 0.012, -0.17, z * 0.013),
            n,
            0.008,
            ink,
            i as f32 * 0.41,
        );
    }
    let fore = make_anatomical_leg(
        1.,
        0.158,
        0.088,
        0.061,
        0.071,
        0.014,
        FootStyle::ClovenHoof,
        coat,
        cream,
        ink,
        true,
    );
    let hind = make_anatomical_leg(
        1.,
        0.178,
        0.104,
        0.061,
        0.138,
        -0.126,
        FootStyle::ClovenHoof,
        coat,
        cream,
        ink,
        false,
    );
    RawSpeciesMeshes {
        body: body.torso(0.018, 44),
        head: head.mesh(),
        tail: tail.mesh(),
        jaw: None,
        legs: [fore, hind],
        wings: None,
        rig: RigLayout {
            head_pivot: Vec3::new(0., 1.216, 0.993),
            tail_pivot: Vec3::new(0., 1.19, -0.883),
            leg_pivots: vec![
                Vec3::new(-0.168, 1., 0.54),
                Vec3::new(0.168, 1., 0.54),
                Vec3::new(-0.167, 1., -0.654),
                Vec3::new(0.167, 1., -0.654),
            ],
            wing_pivots: None,
            leg_swing: 0.4,
            gait_freq: 4.,
            shadow_always: true,
        },
    }
}

/// Heel and sole bear weight along the ground. The hind print is longer.
/// Five separate toes each carry a short, forward-curving claw.
pub(super) fn bear_foot(b: &mut Batch, foot: Vec3, r: f32, coat: Vec3, ink: Vec3, fore: bool) {
    let heel = if fore { 1.45 } else { 1.98 };
    add_ellipsoid(
        b,
        foot + Vec3::new(0., 0.71, -0.29) * r,
        Vec3::new(1.39, 0.71, heel) * r,
        Quat::IDENTITY,
        6,
        10,
        |_, n| if n.y < -0.45 { ink } else { coat * 0.71 },
    );
    for i in -2..=2 {
        let x = i as f32;
        let toe = foot + Vec3::new(0.535 * x, 0.408, 1.18 - 0.085 * x * x) * r;
        add_ellipsoid(
            b,
            toe,
            Vec3::new(0.346, 0.408, 0.69) * r,
            Quat::from_rotation_y(x * 0.117),
            4,
            6,
            |_, n| coat * (0.44 + 0.17 * n.y),
        );
        let points = [
            toe + Vec3::Z * r * 0.47,
            toe + Vec3::new(0.06 * x, 0.02, 0.84) * r,
            toe + Vec3::new(0.09 * x, -0.22, if fore { 1.15 } else { 0.97 }) * r,
        ];
        let radii = [0.119, 0.077, 0.012].map(|v| (r * v, r * v));
        tube_along(b, &points, &radii, 5, false, false, |_, _, t| {
            ink.lerp(srgb(0xa28b68), t * 0.53)
        });
    }
}

pub(super) fn bear(variant: u8) -> RawSpeciesMeshes {
    let coat = if variant == 0 {
        srgb(0x61432f)
    } else {
        srgb(0x382720)
    };
    let straw = srgb(0xb18a5d);
    let ink = srgb(0x231914);
    let mut body = Batch::default();
    let rings = [
        Ring::new(Vec3::new(0., 0.765, -0.805), 0.151, 0.182),
        Ring::new(Vec3::new(0., 0.766, -0.682), 0.310, 0.332),
        Ring::new(Vec3::new(0., 0.766, -0.484), 0.358, 0.359),
        Ring::new(Vec3::new(0., 0.742, -0.203), 0.374, 0.36),
        Ring::new(Vec3::new(0., 0.735, 0.063), 0.365, 0.371),
        Ring::shaped(Vec3::new(0., 0.788, 0.317), 0.353, 0.415, 0.06, 0.082, 0.),
        Ring::shaped(Vec3::new(0., 0.822, 0.464), 0.321, 0.372, 0.05, 0.055, 0.),
        Ring::new(Vec3::new(0., 0.871, 0.628), 0.256, 0.260),
        Ring::new(Vec3::new(0., 0.890, 0.791), 0.182, 0.184),
    ];
    loft_smooth(&mut body, &rings, 20, 3, true, true, |p, n, t| {
        let saddle = smoothstep(0.12, 0.95, n.y) * smoothstep(0.22, 0.68, t);
        coat.lerp(straw, 0.33 * saddle) * (0.69 + 0.31 * mottle(p * 2.2, 17.) + 0.16 * n.y)
    });
    let mut head = Batch::new(Surface::Face);
    let skull = [
        Ring::new(Vec3::new(0., 0., -0.159), 0.186, 0.179),
        Ring::new(Vec3::new(0., 0.017, -0.043), 0.238, 0.222),
        Ring::new(Vec3::new(0., 0.021, 0.083), 0.239, 0.224),
        Ring::new(Vec3::new(0., 0.003, 0.194), 0.183, 0.185),
        Ring::new(Vec3::new(0., -0.016, 0.259), 0.141, 0.121),
        Ring::new(Vec3::new(0., -0.049, 0.358), 0.11, 0.077),
        Ring::new(Vec3::new(0., -0.059, 0.423), 0.093, 0.062),
    ];
    loft_smooth(&mut head, &skull, 20, 2, true, true, |p, n, t| {
        let orbit = Vec3::new(p.x.abs() - 0.132, p.y - 0.061, p.z - 0.238).length();
        let muzzle = smoothstep(0.53, 0.88, t);
        let lip = smoothstep(0.024, 0.005, (p.y + 0.119).abs()) * muzzle;
        coat.lerp(straw, muzzle * 0.73)
            .lerp(ink, lip.max(smoothstep(0.082, 0.023, orbit)))
            * (0.72 + 0.11 * n.y + 0.22 * mottle(p, 2.))
    });
    lower_jaw(
        &mut head,
        Vec3::new(0., -0.123, 0.413),
        0.,
        coat.lerp(straw, 0.47),
    );
    nasal_pad(&mut head, Vec3::new(0., -0.041, 0.406), 0.10, ink);
    for side in [-1., 1.] {
        animals::round_ear(
            &mut head,
            side,
            Vec3::new(side * 0.156, 0.204, 0.047),
            coat,
            coat.lerp(straw, 0.16),
            ink,
        );
        eye(
            &mut head,
            Vec3::new(side * 0.131, 0.055, 0.233),
            0.023,
            Vec3::new(side * 0.61, 0.04, 0.79).normalize(),
            srgb(0x51341e),
            ink,
            Pupil::Round,
        );
        for i in 0..19 {
            let t = i as f32 / 18.;
            let j = (i as f32 * 0.618_034).fract();
            let p = Vec3::new(0.205 * side, 0.121 - 0.224 * t, 0.06 + 0.113 * j);
            let n = Vec3::new(side, 0.3 - 0.58 * t, 0.29).normalize();
            let start = head.on_face(p, n, 0.092);
            let flow = Vec3::new(side * (0.023 - 0.025 * t), -0.031 - 0.044 * j, -0.062);
            bristles(
                &mut head,
                start - n * 0.007,
                flow,
                n,
                0.003,
                coat * (0.57 + 0.33 * j),
                mottle(p, 17.),
            );
        }
    }
    let mut tail = Batch::default();
    add_ellipsoid(
        &mut tail,
        Vec3::new(0., -0.023, -0.044),
        Vec3::new(0.065, 0.068, 0.089),
        Quat::IDENTITY,
        5,
        8,
        |_, n| coat * (0.74 + 0.12 * n.y),
    );
    let leg = |front| {
        make_anatomical_leg(
            0.754,
            if front { 0.158 } else { 0.178 },
            0.125,
            0.084,
            if front { 0.063 } else { 0.101 },
            if front { 0.015 } else { -0.073 },
            FootStyle::Plantigrade,
            coat,
            coat * 0.57,
            ink,
            front,
        )
    };
    RawSpeciesMeshes {
        body: body.torso(0.066, 236),
        head: head.mesh(),
        tail: tail.mesh(),
        jaw: None,
        legs: [leg(true), leg(false)],
        wings: None,
        rig: RigLayout {
            head_pivot: Vec3::new(0., 0.906, 0.711),
            tail_pivot: Vec3::new(0., 0.807, -0.751),
            leg_pivots: vec![
                Vec3::new(-0.159, 0.754, 0.375),
                Vec3::new(0.159, 0.754, 0.375),
                Vec3::new(-0.177, 0.754, -0.497),
                Vec3::new(0.177, 0.754, -0.497),
            ],
            wing_pivots: None,
            leg_swing: 0.4,
            gait_freq: 4.1,
            shadow_always: true,
        },
    }
}
