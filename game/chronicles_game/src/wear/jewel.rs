//! What is worn round the neck, and the brooch at the shoulder.
use super::*;

/// The skin straight ahead at a place on the chest.
pub(super) fn ahead(s: &Skin, x: f32, y: f32) -> Vec3 {
    let near = |far: f32| {
        s.at.iter()
            .filter(|a| (a.p.x - x).abs() < far && (a.y - y).abs() < far && a.arm < 0.4)
            .map(|a| a.p.z)
            .reduce(f32::max)
    };
    let z = near(0.012).or_else(|| near(0.030)).unwrap_or(0.08);
    Vec3::new(x, y, z)
}

/// A round domed plate that faces forward. `dye` goes from its middle out.
pub(super) fn disc(m: &mut Paint, code: f32, at: Vec3, r: f32, dye: impl Fn(f32) -> Vec3) {
    stud(m, code, at, Vec3::Z, [r, r], dye);
}

/// The same facing any other way, and as high as it is told.
pub(super) fn stud(
    m: &mut Paint,
    code: f32,
    at: Vec3,
    out: Vec3,
    [wide, high]: [f32; 2],
    dye: impl Fn(f32) -> Vec3,
) {
    let across = Vec3::Y.cross(out).normalize_or(Vec3::X);
    let up = out.cross(across);
    sheet(m, [18, 5], code, |u, v| {
        let (s, c) = (TAU * u).sin_cos();
        let far = 1. - v;
        let dome = 0.42 * wide * (1. - far * far);
        let p = at + across * (wide * far * s) + up * (high * far * c) + out * dome;
        (p, dye(far), 1.)
    });
}

/// A stone in its setting.
pub(super) fn stone(m: &mut Paint, at: Vec3, out: Vec3, size: [f32; 2], gem: Vec3) {
    let shine = Fabric::Satin.code(Fabric::Satin, 0.);
    stud(m, shine, at, out, size, |far| {
        if far < 0.68 {
            // A spark of light on it.
            gem * (1. + 1.4 * bell((far - 0.35) / 0.12))
        } else {
            tone(0xf0c866) * if far < 0.80 { 0.42 } else { 1. }
        }
    });
}

/// A bead with its hole along `way`.
fn bead(m: &mut Paint, code: f32, at: Vec3, way: Vec3, [long, wide]: [f32; 2], dye: Vec3) {
    let across = way.any_orthonormal_vector();
    let other = way.cross(across);
    sheet(m, [8, 5], code, |u, v| {
        let (s, c) = (TAU * u).sin_cos();
        let (r, h) = (PI * v).sin_cos();
        let p = at + (across * c + other * s) * (wide * r) + way * (long * -h);
        (p, dye * (0.86 + 0.14 * r), 1.)
    });
}

pub(super) fn sew(s: &Skin, m: &mut Paint, p: Profile) {
    let Some(kind) = p.piece(profile::JEWEL) else {
        return;
    };
    let first = m.xyz.len();
    let own = |key| chronicles_motion::math::unit(p.seed ^ 0x13E7, key);
    let gem = [tone(0xa3142a), tone(0x1d3f9e), tone(0x17704a)][(own(1) * 2.99) as usize];
    let (gold, bone) = (tone(0xe6bd58), tone(0xe8dec6));
    let shine = Fabric::Satin.code(Fabric::Satin, 0.);
    let dull = Fabric::Leather.code(Fabric::Leather, 0.);
    if kind == 7 {
        let at = ahead(s, 0.082, 1.378) + Vec3::Z * 0.026;
        disc(m, shine, at, 0.019, |r| {
            if r < 0.30 {
                gem
            } else {
                gold * if (0.62..0.74).contains(&r) { 0.45 } else { 1. }
            }
        });
        lie(s, m, first);
        return;
    }
    // Some lie close round the neck and others down on the chest.
    let front = match kind {
        3 => 1.412,
        5 => 1.398,
        _ => 1.378,
    };
    const AXIS: f32 = -0.012;
    let edge = s.edge(AXIS, [0.069, front, 1.436], 0.);
    // Over whatever is worn there.
    let over = 0.013
        + if p.piece(profile::OVER).is_some() {
            0.011
        } else {
            0.
        };
    let on = |a: f32| {
        let (r, y) = edge(a);
        let off = 0.006 + over * ramp((1.432 - y) / 0.022);
        let r = r + off;
        Vec3::new(r * a.sin(), y + 0.003, AXIS + r * a.cos())
    };
    // Looked up once for each place round it.
    const PLACES: usize = 96;
    let ring: Vec<Vec3> = (0..PLACES)
        .map(|i| on(TAU * i as f32 / PLACES as f32))
        .collect();
    let at = |a: f32| {
        let t = a.rem_euclid(TAU) / TAU * PLACES as f32;
        let i = t as usize % PLACES;
        ring[i].lerp(ring[(i + 1) % PLACES], t.fract())
    };
    let way = |a: f32| (at(a + 0.05) - at(a - 0.05)).normalize_or(Vec3::X);
    let cord = |m: &mut Paint, r: f32, code: f32, dye: Vec3, twist: f32| {
        sheet(m, [PLACES, 7], code, |u, v| {
            let a = TAU * u;
            let (q, c) = (TAU * v).sin_cos();
            let out = Vec3::new(a.sin(), 0., a.cos());
            let up = way(a).cross(out).normalize_or(Vec3::Y);
            let turn = (a * twist + TAU * v).sin();
            let p = at(a) + (out * c + up * q) * (r * (1. + 0.16 * turn));
            (p, dye * (0.86 + 0.14 * turn), 1.)
        });
    };
    match kind {
        3 => {
            // Twisted gold, open in front, with a knob at both ends.
            const GAP: f32 = 0.20;
            sheet(m, [8, 80], shine, |u, v| {
                let a = GAP + (TAU - 2. * GAP) * v;
                let (q, c) = (TAU * u).sin_cos();
                let out = Vec3::new(a.sin(), 0., a.cos());
                let turn = (a * 46. + TAU * u).sin();
                let p = at(a) + (out * c + Vec3::Y * q) * (0.0052 * (1. + 0.20 * turn));
                (p, gold * (0.84 + 0.16 * turn), 1.)
            });
            for a in [GAP, TAU - GAP] {
                bead(m, shine, at(a), way(a), [0.0090, 0.0086], gold);
            }
        }
        4 => {
            cord(m, 0.0017, dull, tone(0x3a2a1c), 60.);
            let low = at(0.) - Vec3::Y * 0.016 + Vec3::Z * 0.003;
            disc(m, shine, low, 0.0145, |r| if r < 0.55 { gem } else { gold });
        }
        5 | 0 => {
            let pearls = kind == 5;
            let count = if pearls { 56 } else { 40 };
            for i in 0..count {
                let a = TAU * i as f32 / count as f32;
                let (dye, size, code) = if pearls {
                    (tone(0xf0e8de), [0.0043, 0.0045], shine)
                } else {
                    let all = [tone(0xa8542a), bone, tone(0x3c6a6c), tone(0x2c2320)];
                    let own = own(10 + i as u64);
                    (
                        all[(own * 3.99) as usize],
                        [0.0052, 0.0044 + 0.0016 * own],
                        dull,
                    )
                };
                bead(m, code, at(a), way(a), size, dye);
            }
            if pearls {
                let low = at(0.) - Vec3::Y * 0.012 + Vec3::Z * 0.002;
                bead(m, shine, low, Vec3::Y, [0.0090, 0.0062], tone(0xf0e8de));
            }
        }
        6 => {
            const LINKS: usize = 46;
            for i in 0..LINKS {
                let a = TAU * i as f32 / LINKS as f32;
                let (mid, along) = (at(a), way(a));
                let out = Vec3::new(a.sin(), 0., a.cos());
                let up = along.cross(out).normalize_or(Vec3::Y);
                // Each link stands across the one before it.
                let (wide, high) = if i % 2 == 0 { (up, out) } else { (out, up) };
                sheet(m, [10, 5], shine, |u, v| {
                    let ((s, c), (q, r)) = ((TAU * u).sin_cos(), (TAU * v).sin_cos());
                    let ring = along * (0.0098 * c) + wide * (0.0056 * s);
                    let away = (along * c + wide * s).normalize_or(along);
                    (mid + ring + (away * r + high * q) * 0.0016, gold, 1.)
                });
            }
            let low = at(0.) - Vec3::Y * 0.020 + Vec3::Z * 0.003;
            disc(m, shine, low, 0.0185, |r| {
                if r < 0.42 {
                    gem
                } else {
                    gold * if r > 0.86 { 0.7 } else { 1. }
                }
            });
        }
        _ => {
            // Shells, or teeth, that hang from a cord.
            cord(m, 0.0017, dull, tone(0x4a3522), 60.);
            let shells = kind == 1;
            let count = if shells { 13 } else { 11 };
            for i in 0..count {
                let k = 2. * i as f32 / (count - 1) as f32 - 1.;
                let a = 1.02 * k;
                let out = Vec3::new(a.sin(), 0., a.cos());
                let root = at(a);
                if shells {
                    let side = way(a);
                    sheet(m, [12, 5], dull, |u, v| {
                        let t = TAU * u;
                        let rib = 1. + 0.05 * (6. * t).cos();
                        let p = side * (0.0088 * v * t.sin() * rib)
                            + Vec3::Y * (0.0095 * v * t.cos() * rib - 0.0095)
                            + out * (0.0055 * (1. - v * v) + 0.001);
                        let dye = tone(0xe3cdb4).lerp(tone(0xb98e76), (3. * t.cos()).sin().abs());
                        (root + p, dye * (0.80 + 0.2 * v), 1.)
                    });
                } else {
                    let long = 0.034 - 0.010 * k.abs();
                    let tip = root - Vec3::Y * long + out * 0.006;
                    let bow = root.lerp(tip, 0.5) + out * 0.006;
                    hat::stem(
                        m,
                        dull,
                        &[root, bow, tip],
                        9,
                        |t| 0.0046 * (1.02 - t).sqrt(),
                        |t| bone.lerp(tone(0x8a6a48), ramp((0.25 - t) / 0.2)),
                    );
                }
            }
        }
    }
    lie(s, m, first);
}
