//! What makes a temple of a house with columns, a church of a high one and a
//! castle of a strong one: the god, the altar or the throne inside, coloured
//! glass, a pediment, a steeple or battlements.
use super::{
    kit::Kit,
    mesh::Site,
    statue::{Pose, Sculptor},
    surface::Surface::*,
    walls,
};
use bevy::prelude::*;
use chronicles_build::{Holy, HolyKind, Purpose, WallKind};
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const WHITE: Vec3 = Vec3::new(1.02, 0.98, 0.92);
const GOLD: Vec3 = Vec3::new(1.12, 0.82, 0.38);

fn small_flame(k: &mut Kit, at: Vec3, h: f32) {
    let was = std::mem::replace(&mut k.glow, 7.);
    let line = [
        (h * 0.10, 0.),
        (h * 0.20, h * 0.28),
        (h * 0.10, h * 0.68),
        (0.001, h),
    ];
    k.turned(at, &line, 6, 0., Plaster, v(1.5, 0.92, 0.36));
    k.glow = was;
}

/// Everything inside.
pub(super) fn furnish(k: &mut Kit, site: &Site) {
    if !k.fine {
        return;
    }
    k.due(0.93);
    k.sky = 0.55;
    for (i, h) in site.bp.holy().iter().enumerate() {
        k.stand(v(h.at[0], site.f.floor, h.at[1]), h.facing.yaw());
        piece(k, site, h, i as i32);
    }
    k.home();
    k.sky = 1.;
}

fn piece(k: &mut Kit, site: &Site, h: &Holy, i: i32) {
    let wood = site.wood(i + 800);
    let [a, b] = h.kind.half();
    match h.kind {
        HolyKind::Idol => {
            k.block(v(-a, 0., -b), v(a, 0.12, b), Marble, WHITE);
            k.block(
                v(-a + 0.08, 0.12, -b + 0.08),
                v(a - 0.08, 0.40, b - 0.08),
                Ashlar,
                WHITE,
            );
            k.block(
                v(-a + 0.02, 0.40, -b + 0.02),
                v(a - 0.02, 0.47, b - 0.02),
                Marble,
                WHITE,
            );
            let it = Sculptor {
                foot: Vec3::Y * 0.47,
                size: ((site.f.style.wall_height - 0.62) / 1.86).min(1.35),
                stuff: Marble,
                tint: WHITE,
                seed: site.seed,
            };
            let pose = [Pose::Ruler, Pose::Speaker, Pose::Guard];
            it.person(k, pose[(site.seed % 3) as usize]);
        }
        HolyKind::Offering => {
            for x in [-0.40, 0.40] {
                let line = [(0.10, 0.), (0.06, 0.10), (0.05, 0.60), (0.11, 0.76)];
                k.turned(v(x, 0., 0.), &line, 12, 0., Marble, WHITE);
            }
            k.block(v(-a, 0.76, -b), v(a, 0.84, b), Marble, WHITE);
            let bowl = [
                (0.05, 0.),
                (0.06, 0.03),
                (0.17, 0.10),
                (0.15, 0.10),
                (0.02, 0.04),
            ];
            k.turned(v(-0.22, 0.84, 0.), &bowl, 14, 0., Metal, GOLD);
            for j in 0..7 {
                let t = j as f32 * TAU / 6.;
                let r = if j == 6 { 0. } else { 0.075 };
                let red = [v(1.1, 0.34, 0.22), v(1.05, 0.78, 0.30)][j % 2];
                let at = v(
                    -0.22 + r * t.cos(),
                    0.95 + 0.02 * (1. - r * 13.),
                    r * t.sin(),
                );
                k.stone(at, Vec3::splat(0.040), j as u64, Clay, red);
            }
            let jug = [
                (0.05, 0.),
                (0.10, 0.09),
                (0.08, 0.19),
                (0.03, 0.26),
                (0.045, 0.31),
                (0.02, 0.30),
            ];
            k.turned(v(0.24, 0.84, 0.02), &jug, 12, 0., Clay, v(1., 0.62, 0.44));
        }
        HolyKind::Brazier => {
            for j in 0..3 {
                let t = j as f32 * TAU / 3.;
                let d = v(t.sin(), 0., t.cos());
                k.tube(
                    &[
                        (d * 0.21, 0.018),
                        (d * 0.09 + Vec3::Y * 0.45, 0.014),
                        (d * 0.17 + Vec3::Y * 0.84, 0.016),
                    ],
                    6,
                    Metal,
                    GOLD * 0.8,
                );
            }
            let bowl = [
                (0.03, 0.76),
                (0.15, 0.80),
                (0.23, 0.92),
                (0.21, 0.92),
                (0.02, 0.85),
            ];
            k.turned(Vec3::ZERO, &bowl, 14, 0., Metal, GOLD * 0.8);
            for j in 0..5 {
                let t = j as f32 * TAU / 5.;
                small_flame(
                    k,
                    v(t.sin() * 0.09, 0.88, t.cos() * 0.09),
                    0.20 + 0.03 * (j % 3) as f32,
                );
            }
        }
        HolyKind::Altar => {
            k.block(
                v(-a - 0.10, 0., -b - 0.02),
                v(a + 0.10, 0.10, b + 0.16),
                Ashlar,
                Vec3::ONE,
            );
            k.block(
                v(-a + 0.10, 0.10, -b + 0.06),
                v(a - 0.10, 0.98, b - 0.08),
                Ashlar,
                Vec3::ONE,
            );
            k.block(v(-a, 0.98, -b), v(a, 1.06, b), Marble, WHITE);
            // White cloth, down at the front, with a coloured stripe.
            let red = v(1.05, 0.30, 0.26);
            k.sheet(
                [24, 10],
                Vec2::new(1.4, 0.9),
                |x, y| {
                    let u = x - 0.5;
                    let down = (y - 0.55).max(0.) / 0.45;
                    let fold = 0.012 * down * (u * 46.).sin();
                    let z = -b + 0.05 + (2. * b - 0.03) * (y / 0.55).min(1.);
                    v(u * 1.36, 1.068 - 0.42 * down, z + fold + 0.012 * down)
                },
                Cloth,
                |_, y| {
                    if (0.86..0.93).contains(&y) {
                        red
                    } else {
                        v(1.16, 1.12, 1.04)
                    }
                },
            );
            // The cross, two lights and an open book.
            let foot = 1.07;
            let line = [(0.10, 0.), (0.09, 0.03), (0.025, 0.07), (0.018, 0.16)];
            k.turned(v(0., foot, -0.14), &line, 12, 0., Metal, GOLD);
            let c = v(0., foot, -0.14);
            k.beam(
                c + Vec3::Y * 0.10,
                c + Vec3::Y * 0.74,
                0.042,
                0.026,
                Vec3::Z,
                Metal,
                GOLD,
            );
            let arm = c + Vec3::Y * 0.54;
            k.beam(
                arm - Vec3::X * 0.17,
                arm + Vec3::X * 0.17,
                0.026,
                0.042,
                Vec3::Y,
                Metal,
                GOLD,
            );
            for x in [-0.52, 0.52] {
                let at = v(x, foot, -0.10);
                let line = [
                    (0.065, 0.),
                    (0.055, 0.02),
                    (0.018, 0.05),
                    (0.016, 0.20),
                    (0.045, 0.23),
                    (0.02, 0.24),
                ];
                k.turned(at, &line, 10, 0., Metal, GOLD);
                k.rod(
                    at + Vec3::Y * 0.23,
                    at + Vec3::Y * 0.42,
                    [0.017; 2],
                    8,
                    Plaster,
                    v(1.2, 1.12, 0.92),
                );
                small_flame(k, at + Vec3::Y * 0.42, 0.055);
            }
            for s in [-1., 1.] {
                k.beam(
                    v(0.002 * s, foot + 0.030, 0.12),
                    v(0.15 * s, foot + 0.045, 0.12),
                    0.22,
                    0.022,
                    v(-0.1 * s, 1., 0.12).normalize(),
                    Plaster,
                    v(1.12, 1.04, 0.86),
                );
            }
        }
        HolyKind::Pew => {
            for x in [-a + 0.03, a - 0.03] {
                k.beam(
                    v(x, 0., -0.02),
                    v(x, 0.86, -0.02),
                    0.05,
                    0.42,
                    Vec3::Z,
                    Timber,
                    wood * 0.9,
                );
            }
            k.block(v(-a, 0.40, -0.18), v(a, 0.445, 0.20), Timber, wood);
            k.beam(
                v(-a, 0.70, -0.21),
                v(a, 0.70, -0.21),
                0.34,
                0.03,
                v(0., 0.12, 1.).normalize(),
                Timber,
                wood * 1.05,
            );
            k.beam(
                v(-a, 0.89, -0.24),
                v(a, 0.89, -0.24),
                0.07,
                0.05,
                Vec3::Y,
                Timber,
                wood * 0.85,
            );
        }
        HolyKind::Font => {
            let line = [
                (0.30, 0.),
                (0.30, 0.10),
                (0.15, 0.20),
                (0.13, 0.55),
                (0.30, 0.72),
                (0.32, 0.92),
                (0.26, 0.92),
                (0.22, 0.80),
                (0.02, 0.78),
            ];
            k.turned(Vec3::ZERO, &line, 8, 0., Ashlar, Vec3::ONE);
            k.turned(
                v(0., 0.87, 0.),
                &[(0.25, 0.), (0.02, 0.002)],
                12,
                0.,
                Glass,
                v(0.3, 0.46, 0.5),
            );
        }
        HolyKind::Throne => throne(k, site),
        HolyKind::Candles => {
            let line = [
                (0.20, 0.),
                (0.18, 0.04),
                (0.03, 0.10),
                (0.025, 0.95),
                (0.20, 1.0),
                (0.20, 1.03),
                (0.02, 1.03),
            ];
            k.turned(Vec3::ZERO, &line, 12, 0., Metal, Vec3::splat(0.42));
            for j in 0..9 {
                let t = j as f32 * TAU * 0.382;
                let r = 0.055 * (j as f32).sqrt();
                let at = v(r * t.sin(), 1.03, r * t.cos());
                let high = 0.07 + 0.09 * site.roll(i * 9 + j, 802);
                k.rod(
                    at,
                    at + Vec3::Y * high,
                    [0.012; 2],
                    6,
                    Plaster,
                    v(1.2, 1.12, 0.92),
                );
                small_flame(k, at + Vec3::Y * high, 0.045);
            }
        }
    }
}

/// Where its fires burn, above the floor.
pub(super) fn lights(bp: &chronicles_build::Blueprint) -> Vec<(Vec3, bool)> {
    let lit = |h: &Holy| match h.kind {
        HolyKind::Brazier => Some((v(h.at[0], 1.25, h.at[1]), true)),
        HolyKind::Candles => Some((v(h.at[0], 1.45, h.at[1]), false)),
        _ => None,
    };
    bp.holy().iter().filter_map(lit).collect()
}

/// Panes of coloured glass between bars of lead.
pub(super) fn glass(k: &mut Kit, site: &Site) {
    if site.bp.purpose != Purpose::Church || !k.fine || k.bare {
        return;
    }
    let was = std::mem::replace(&mut k.glow, 0.45);
    let bays = site.f.bays.iter().enumerate();
    for (i, b) in bays.filter(|b| b.1.outer && b.1.kind == WallKind::Window) {
        let Some([a, c, low, high]) = walls::hole(site.f.make, b.kind) else {
            continue;
        };
        let colours = [
            v(1.15, 0.22, 0.20),
            v(0.20, 0.36, 1.10),
            v(1.15, 0.86, 0.24),
            v(0.24, 0.80, 0.40),
            v(0.76, 0.30, 0.92),
        ];
        let (nx, ny) = (4, 6);
        let mid = (0.5 * (a + c), 0.5 * (low + high));
        for x in 0..nx {
            for y in 0..ny {
                let u = [x, x + 1].map(|x| a + (c - a) * x as f32 / nx as f32);
                let h = [y, y + 1].map(|y| low + (high - low) * y as f32 / ny as f32);
                let far =
                    ((u[0] + u[1]) * 0.5 - mid.0).abs() * 1.4 + ((h[0] + h[1]) * 0.5 - mid.1).abs();
                // Rings of colour round the middle, and another colour for
                // every window.
                let ring = (far * 5.5) as usize;
                let tint = colours[(ring * 2 + i) % colours.len()];
                let tint = tint * (0.8 + 0.4 * site.roll((x * 7 + y) + i as i32 * 50, 811));
                for side in [1., -1.] {
                    let o = b.o + b.out * (0.012 * side);
                    k.patch(o, b.u, Vec3::Y, u, h, b.out * side, Glass, tint);
                }
            }
        }
        k.glow = 0.;
        let p = |u: f32, h: f32| b.o + b.u * u + Vec3::Y * h;
        for x in 1..nx {
            let u = a + (c - a) * x as f32 / nx as f32;
            k.beam(
                p(u, low),
                p(u, high),
                0.014,
                0.036,
                b.out,
                Metal,
                Vec3::splat(0.28),
            );
        }
        for y in 1..ny {
            let h = low + (high - low) * y as f32 / ny as f32;
            k.beam(
                p(a, h),
                p(c, h),
                0.014,
                0.036,
                b.out,
                Metal,
                Vec3::splat(0.28),
            );
        }
        k.glow = 0.45;
    }
    k.glow = was;
}

/// What stands on its roof or under its gables.
pub(super) fn crown(k: &mut Kit, site: &Site) {
    k.due(0.90);
    match site.bp.purpose {
        Purpose::Temple => pediment(k, site),
        Purpose::Church => steeple(k, site),
        Purpose::Keep if site.f.church => castle(k, site),
        Purpose::Keep => {
            pediment(k, site);
            facade(k, site);
            hangings(k, site);
        }
        _ => {}
    }
}

/// The two colours of the house that lives in it.
fn arms(site: &Site) -> [Vec3; 2] {
    let all = [
        [v(0.95, 0.13, 0.12), GOLD],
        [v(0.12, 0.22, 0.72), v(1.05, 1., 0.92)],
        [v(0.46, 0.12, 0.52), GOLD],
        [v(0.10, 0.42, 0.24), v(1.08, 0.94, 0.55)],
    ];
    all[(site.seed % 4) as usize]
}

/// A long cloth that hangs down from `top`, with its front to z, and a lion's
/// shield worked into it as plain fields of colour.
fn banner(k: &mut Kit, top: Vec3, wide: f32, long: f32, [main, sign]: [Vec3; 2]) {
    let rod = Vec3::X * (wide * 0.5 + 0.08);
    k.rod(top - rod, top + rod, [0.022; 2], 6, Metal, GOLD);
    let n = if k.fine { [14, 22] } else { [4, 6] };
    k.sheet(
        n,
        Vec2::new(long, wide),
        |x, y| {
            let u = x - 0.5;
            // Two points at the end.
            let tail = 0.16 * wide * (1. - (4. * u.abs() - 1.).abs());
            let fold = 0.035 * y * (u * 15. + 2.2 * y).sin();
            top + v(u * wide, -(long * y) - tail * y * y, 0.03 + fold)
        },
        Cloth,
        |x, y| {
            let (u, h) = ((x - 0.5) * wide, (y - 0.40) * long);
            let edge = (0.5 - (x - 0.5).abs()) * wide < 0.05;
            // A tower with three teeth.
            let r = wide * 0.24;
            let body = u.abs() < r * 0.62 && (-r * 0.5..r * 1.2).contains(&h);
            let head = u.abs() < r * 0.95 && (-r..-r * 0.45).contains(&h);
            let teeth = (u / r * 2.6).fract().abs() < 0.55;
            let gate = u.abs() < r * 0.22 && h > r * 0.45;
            if edge || (body && !gate) || (head && (h > -r * 0.72 || teeth)) {
                sign
            } else {
                main
            }
        },
    );
}

/// What makes a palace of a big house: pilasters all the way up its front with
/// gilded heads, and a pediment on them with gods in it and over it.
fn facade(k: &mut Kit, site: &Site) {
    let Some(n) = site.bp.nave() else { return };
    let f = &site.f;
    let [x, z] = n.at(n.long, 0.);
    // The rooms above reach out over the porch.
    let way = Quat::from_rotation_y(n.front.yaw()) * Vec3::Z;
    let corners = f
        .wings
        .iter()
        .flat_map(|w| [w.o, w.o + w.a * w.long + w.b * w.wide]);
    let reach = corners.map(|c| c.dot(way)).fold(f32::MIN, f32::max);
    let front = v(x, 0., z);
    let front = front + way * (reach - front.dot(way)).max(0.);
    k.stand(front.with_y(f.plate), n.front.yaw());
    let out = f.over + 0.12;
    let wide = (n.wide * 0.5 - 0.1).min(4.6);
    let high = wide * 0.40;
    let base = 0.30;
    // The beam it stands on, back into the roof, with a gilded line.
    k.block(v(-wide, -0.30, -0.1), v(wide, base, out), Marble, WHITE);
    k.block(
        v(-wide - 0.12, base - 0.08, -0.4),
        v(wide + 0.12, base, out + 0.12),
        Marble,
        WHITE,
    );
    k.block(v(-wide, 0.02, out), v(wide, 0.07, out + 0.025), Metal, GOLD);
    let [main, _] = arms(site);
    k.sheet(
        [2, 6],
        Vec2::new(2. * wide, high),
        |x, y| v((x * 2. - 1.) * wide * (1. - y), base + high * y, out - 0.16),
        Plaster,
        |_, _| main.lerp(Vec3::splat(0.5), 0.25),
    );
    for s in [-1., 1.] {
        let (a, b) = (v(s * (wide + 0.12), base, 0.), v(0., base + high, 0.));
        let up = (b - a).cross(Vec3::Z).normalize() * -s;
        // Deep enough to end within the roof.
        let mid = Vec3::Z * (out + 0.12 - 1.1);
        k.beam(a + mid, b + mid, 2.2, 0.17, up, Marble, WHITE);
        k.beam(
            a + Vec3::Z * (out + 0.13),
            b + Vec3::Z * (out + 0.13),
            0.04,
            0.05,
            up,
            Metal,
            GOLD,
        );
    }
    for (x, y, size) in [
        (0., base + high + 0.08, 0.62),
        (-wide, base + 0.12, 0.46),
        (wide, base + 0.12, 0.46),
    ] {
        let it = Sculptor {
            foot: v(x, y, out - 0.25),
            size,
            stuff: Marble,
            tint: v(1.10, 0.80, 0.30),
            seed: site.seed ^ (x * 8.) as i64 as u64,
        };
        it.person(k, Pose::of(it.seed));
    }
    if k.fine {
        for i in 0..7 {
            let x = (i as f32 - 3.) * wide / 4.4;
            let size = ((high * (1. - x.abs() / wide) - 0.14) / 1.92).min(0.80);
            if size > 0.16 {
                let it = Sculptor {
                    foot: v(x, base, out - 0.06),
                    size,
                    stuff: Marble,
                    tint: WHITE,
                    seed: site.seed ^ (i as u64 * 91 + 5),
                };
                it.person(k, Pose::of(it.seed));
            }
        }
    }
    // Pilasters, from the porch up to the beam.
    let foot = f.plate - site.bp.rise();
    let low = foot - f.plate + 0.10;
    for i in 0..5 {
        let x = (i as f32 - 2.) * (wide - 0.25) * 0.5;
        let deep = f.half + 0.11;
        k.block(
            v(x - 0.17, low, 0.),
            v(x + 0.17, -0.34, deep),
            Marble,
            WHITE,
        );
        k.block(
            v(x - 0.23, low, 0.),
            v(x + 0.23, low + 0.16, deep + 0.05),
            Marble,
            WHITE,
        );
        k.block(
            v(x - 0.24, -0.52, 0.),
            v(x + 0.24, -0.32, deep + 0.06),
            Metal,
            GOLD,
        );
    }
    k.home();
}

/// Purple between the columns of a palace.
fn hangings(k: &mut Kit, site: &Site) {
    let Some(n) = site.bp.nave() else { return };
    let low = -k.up.0;
    let high = site.f.plate - site.f.floor;
    let colours = arms(site);
    for w in [-0.32, 0.32] {
        let [x, z] = n.at(n.long + 0.16, n.wide * w);
        k.stand(v(x, low + site.f.floor + high - 0.25, z), n.front.yaw());
        banner(k, Vec3::ZERO, 0.95, high * 0.66, colours);
    }
    k.home();
}

fn throne(k: &mut Kit, site: &Site) {
    let [cloth, _] = arms(site);
    let castle = site.f.church;
    let (s, tint) = if castle {
        (Timber, site.wood(870) * 0.8)
    } else {
        (Marble, WHITE)
    };
    let step = |k: &mut Kit, i: f32| {
        k.block(
            v(-0.74 + 0.12 * i, 0.12 * i, -0.49),
            v(0.74 - 0.12 * i, 0.12 * (i + 1.), 0.56 - 0.16 * i),
            if castle { Ashlar } else { Marble },
            Vec3::splat(0.95),
        );
    };
    step(k, 0.);
    step(k, 1.);
    // The carpet runs down the steps and out into the hall.
    k.sheet(
        [8, 30],
        Vec2::new(0.9, 2.9),
        |x, y| {
            let z = 0.15 + 2.45 * y;
            let high = if z < 0.41 {
                0.247
            } else if z < 0.57 {
                0.127
            } else {
                0.008
            };
            v((x - 0.5) * 0.84, high, z)
        },
        Cloth,
        |x, _| if (x - 0.5).abs() > 0.42 { GOLD } else { cloth },
    );
    let foot = 0.24;
    k.block(v(-0.36, foot, -0.40), v(0.36, foot + 0.40, 0.14), s, tint);
    k.block(v(-0.38, foot, -0.46), v(0.38, foot + 1.42, -0.36), s, tint);
    for x in [-0.34, 0.34] {
        k.block(
            v(x - 0.045, foot, -0.38),
            v(x + 0.045, foot + 0.64, 0.16),
            s,
            tint,
        );
        k.stone(v(x, foot + 0.66, 0.13), Vec3::splat(0.055), 3, Metal, GOLD);
        k.rod(
            v(x, foot, -0.41),
            v(x, foot + 1.60, -0.41),
            [0.045, 0.035],
            8,
            s,
            tint,
        );
        k.stone(v(x, foot + 1.66, -0.41), Vec3::splat(0.070), 4, Metal, GOLD);
    }
    // A rounded top with a sun of gold on it.
    for i in 0..9 {
        let a = (i as f32 / 8. - 0.5) * PI;
        let d = v(a.sin(), a.cos(), 0.);
        let c = v(0., foot + 1.42, -0.40);
        k.beam(c, c + d * 0.27, 0.045, 0.03, Vec3::Z, Metal, GOLD);
    }
    k.stone(v(0., foot + 1.42, -0.37), Vec3::splat(0.10), 5, Metal, GOLD);
    let soft = |k: &mut Kit, a: Vec3, b: Vec3| k.block(a, b, Cloth, cloth * 1.05);
    soft(k, v(-0.28, foot + 0.40, -0.35), v(0.28, foot + 0.47, 0.13));
    soft(k, v(-0.27, foot + 0.50, -0.36), v(0.27, foot + 1.32, -0.33));
    for x in [-0.56, 0.56] {
        banner(
            k,
            v(x, site.f.plate - site.f.floor - 0.18, -0.36),
            0.42,
            1.35,
            arms(site),
        );
    }
}

/// Battlements all round, a round tower at each corner, a gate with a
/// portcullis, and the colours of the house.
fn castle(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let Some(n) = site.bp.nave() else { return };
    let grey = Vec3::splat(0.92);
    let ground = -k.up.0;
    let merlons = |k: &mut Kit, a: Vec3, b: Vec3, half: f32| {
        let u = (b - a).normalize_or(Vec3::X);
        let side = u.cross(Vec3::Y).abs() * half;
        let put = |k: &mut Kit, a: Vec3, b: Vec3, y: [f32; 2], tint: Vec3| {
            let (a, b) = (a - side + Vec3::Y * y[0], b + side + Vec3::Y * y[1]);
            k.block(a.min(b), a.max(b), Ashlar, tint);
        };
        put(k, a, b, [-0.05, 0.62], Vec3::ONE);
        let long = a.distance(b);
        let m = (long / 0.95).round().max(1.);
        for i in 0..m as i32 {
            let t = |v: f32| a + u * (long * (i as f32 + v) / m);
            put(k, t(0.18), t(0.78), [0.62, 1.22], grey);
            if k.fine {
                let cap = side * 0.35;
                let (p, q) = (t(0.14) - cap, t(0.82) + cap);
                put(k, p, q, [1.22, 1.29], grey * 0.9);
            }
        }
        // Stones that carry it, all along under its edge.
        if k.fine {
            for i in 0..(long / 0.62) as i32 {
                let c = a + u * (0.62 * (i as f32 + 0.5));
                put(k, c - u * 0.10, c + u * 0.10, [-0.34, -0.05], grey * 0.95);
            }
        }
    };
    let plate = f.plate + 0.16;
    for w in &f.wings {
        let o = w.o.with_y(plate);
        let (a, b) = (w.a * w.long, w.b * w.wide);
        for (p, q) in [
            (o, o + a),
            (o + b, o + a + b),
            (o, o + b),
            (o + a, o + a + b),
        ] {
            let (p, q) = (p.min(q), p.max(q));
            merlons(k, p, q, f.half + 0.16);
        }
    }
    let [off, r] = chronicles_build::Blueprint::TURRET;
    let slate = v(0.34, 0.50, 0.72);
    let sides = if k.fine { 20 } else { 10 };
    for (i, ([x, z], way)) in site.bp.turrets().into_iter().enumerate() {
        let at = v(x + way[0] * off, 0., z + way[1] * off);
        // One of them looks out over all.
        let high = plate + if i as u64 == site.seed % 4 { 3.6 } else { 1.9 };
        let line = [
            (r * 1.14, ground - 0.9),
            (r * 1.12, ground + 0.45),
            (r, ground + 0.95),
            (r, high - 0.45),
            (r * 1.20, high),
            (r * 1.20, high + 0.55),
            (r * 1.02, high + 0.55),
            (r * 1.02, high + 0.10),
            (0.02, high + 0.10),
        ];
        k.turned(at, &line, sides, 0., Ashlar, Vec3::ONE);
        for j in 0..8 {
            let a = (j as f32 + 0.5) * TAU / 8.;
            k.stand(at + v(a.sin(), 0., a.cos()) * (r * 1.11), a);
            k.block(
                v(-0.22, high + 0.55, -0.10),
                v(0.22, high + 1.05, 0.10),
                Ashlar,
                grey,
            );
        }
        // Slits to shoot from, on the sides that look out.
        for turn in [0., 0.8, -0.8] {
            let a = way[0].atan2(way[1]) + turn;
            for y in [ground + 2.1, ground + 4.6, high - 1.5] {
                if y > high - 1. {
                    continue;
                }
                k.stand(at + v(a.sin(), 0., a.cos()) * (r - 0.02), a);
                k.block(
                    v(-0.05, y, -0.05),
                    v(0.05, y + 0.85, 0.035),
                    Stone,
                    Vec3::splat(0.05),
                );
                k.block(
                    v(-0.16, y + 0.38, -0.05),
                    v(0.16, y + 0.47, 0.035),
                    Stone,
                    Vec3::splat(0.05),
                );
            }
        }
        k.home();
        let roof = 2.5 * r;
        let cone = [
            (r * 0.98, high + 0.60),
            (r * 1.0, high + 0.66),
            (r * 0.50, high + 0.66 + roof * 0.48),
            (0.02, high + 0.66 + roof),
        ];
        k.turned(at, &cone, sides, 0., Clay, slate);
        let tip = at + Vec3::Y * (high + 0.60 + roof);
        k.rod(
            tip,
            tip + Vec3::Y * 1.5,
            [0.028, 0.02],
            6,
            Timber,
            site.wood(880),
        );
        k.stone(tip + Vec3::Y * 1.52, Vec3::splat(0.05), 1, Metal, GOLD);
        // A pennon in the wind.
        let [main, sign] = arms(site);
        k.sheet(
            [10, 3],
            Vec2::new(0.5, 1.1),
            |x, y| {
                let wave = 0.10 * x * (x * 8. + i as f32).sin();
                let high = 1.38 - 0.42 * y * (1. - x) - 0.21 * x;
                tip + v(0.02 + 1.05 * x, high, wave)
            },
            Cloth,
            |x, _| if x < 0.3 { sign } else { main },
        );
    }
    // The gate.
    let Some(e) = site.bp.exterior_entries().first().copied() else {
        k.home();
        return;
    };
    let ([a, _], y) = (e.edge.neighbors(), ground + f.floor);
    let _ = a;
    let mid = match e.edge.axis {
        chronicles_build::WallAxis::Horizontal => {
            v(f32::from(e.edge.x) + 0.5, y, f32::from(e.edge.z))
        }
        chronicles_build::WallAxis::Vertical => {
            v(f32::from(e.edge.x), y, f32::from(e.edge.z) + 0.5)
        }
    };
    k.stand(mid, n.front.yaw());
    for x in [-1., 1.] {
        k.block(
            v(x * 0.98 - 0.28, -f.floor - 0.5, 0.0),
            v(x * 0.98 + 0.28, 3.3, 0.72),
            Ashlar,
            Vec3::ONE,
        );
        k.block(
            v(x * 0.98 - 0.34, 3.3, 0.0),
            v(x * 0.98 + 0.34, 3.42, 0.80),
            Ashlar,
            grey,
        );
    }
    // A pointed arch between them, and a gallery on it.
    let arch: Vec<_> = (0..=12)
        .map(|i| {
            let t = i as f32 / 6. - 1.;
            (
                v(t * 0.72, 2.20 + 0.86 * (1. - t.abs().powf(1.7)), 0.46),
                0.13,
            )
        })
        .collect();
    k.tube(&arch, 8, Ashlar, grey);
    k.block(v(-1.26, 3.42, 0.0), v(1.26, 3.60, 0.86), Ashlar, Vec3::ONE);
    for i in 0..4 {
        let x = -1.08 + 0.72 * i as f32;
        k.block(
            v(x - 0.21, 3.60, 0.62),
            v(x + 0.21, 4.15, 0.86),
            Ashlar,
            grey,
        );
    }
    // The portcullis, drawn up so that only its teeth are seen.
    for i in 0..7 {
        let x = -0.54 + 0.18 * i as f32;
        k.rod(
            v(x, 2.12, 0.30),
            v(x, 3.05, 0.30),
            [0.012, 0.028],
            5,
            Metal,
            Vec3::splat(0.35),
        );
    }
    for y in [2.34, 2.62] {
        k.beam(
            v(-0.62, y, 0.30),
            v(0.62, y, 0.30),
            0.035,
            0.05,
            Vec3::Y,
            Metal,
            Vec3::splat(0.35),
        );
    }
    let long = (f.plate - y - 2.2).clamp(1.6, 4.2);
    for x in [-2.15, 2.15] {
        banner(
            k,
            v(x, 2.4 + long * 0.7, f.half + 0.12),
            0.85,
            long,
            arms(site),
        );
    }
    k.home();
}

fn pediment(k: &mut Kit, site: &Site) {
    let f = &site.f;
    for w in &f.wings {
        let peak = w.wide * 0.5 * f.pitch;
        for (end, way) in [(0., -1.), (w.long, 1.)] {
            let out = w.a * way;
            let yaw = out.x.atan2(out.z);
            let ridge = w.o + w.a * (end + way * (f.over - 0.06)) + w.b * (w.wide * 0.5);
            k.stand(ridge + Vec3::Y * peak, yaw);
            // A palm leaf of gilded clay on the ridge, and one at each corner.
            leaf(k, 0.46);
            for s in [0., 1.] {
                let at = w.o + w.a * (end + way * (f.over - 0.06)) + w.b * (w.wide * s);
                k.stand(at + Vec3::Y * 0.05, yaw);
                leaf(k, 0.26);
            }
            if !k.fine {
                continue;
            }
            // Gods stand in the triangle, the greatest in the middle.
            let floor = w.o + w.a * (end + way * (f.half + 0.12));
            let n = 5;
            for i in 0..n {
                let t = (i as f32 + 0.5) / n as f32;
                let high = peak * (1. - (2. * t - 1.).abs()) - 0.10;
                let size = (high / 1.92).min(0.62);
                if size < 0.18 {
                    continue;
                }
                k.stand(floor + w.b * (w.wide * t) + Vec3::Y * 0.02, yaw);
                let it = Sculptor {
                    foot: Vec3::ZERO,
                    size,
                    stuff: Marble,
                    tint: WHITE,
                    seed: site.seed ^ (i as u64 * 77 + end as u64),
                };
                it.person(k, Pose::of(it.seed));
            }
        }
    }
    k.home();
}

fn leaf(k: &mut Kit, high: f32) {
    for i in 0..7 {
        let a = (i as f32 - 3.) * 0.36;
        let long = high * (1. - 0.05 * (i as f32 - 3.).powi(2));
        let line = [
            (Vec3::ZERO, high * 0.035),
            (v(a.sin(), a.cos(), 0.) * (long * 0.55), high * 0.075),
            (
                v((a * 1.25).sin(), (a * 1.25).cos(), 0.) * long,
                high * 0.02,
            ),
        ];
        k.tube(&line, 5, Marble, v(1.05, 0.90, 0.66));
    }
}

fn steeple(k: &mut Kit, site: &Site) {
    let Some(n) = site.bp.nave() else { return };
    let f = &site.f;
    let [x, z] = n.at(n.long - 1.25, 0.);
    k.stand(v(x, f.plate, z), n.front.yaw());
    let half = (n.wide * 0.5 - 0.35).clamp(0.9, 1.10);
    let roof = n.wide * 0.5 * f.pitch;
    let (bell, top) = (roof + 0.7, roof + 2.9);
    let wood = site.wood(840);
    k.block(
        v(-half, -0.2, -half),
        v(half, bell, half),
        Ashlar,
        Vec3::ONE,
    );
    k.block(
        v(-half - 0.09, bell, -half - 0.09),
        v(half + 0.09, bell + 0.14, half + 0.09),
        Ashlar,
        Vec3::splat(0.92),
    );
    // Open on four sides, so that one sees and hears the bell.
    for (sx, sz) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        let c = v(sx, 0., sz) * (half - 0.20);
        let (a, b) = (c - v(0.20, 0., 0.20), c + v(0.20, 0., 0.20));
        k.block(a.with_y(bell + 0.14), b.with_y(top), Ashlar, Vec3::ONE);
    }
    for i in 0..4 {
        let turn = Quat::from_rotation_y(i as f32 * PI * 0.5);
        let w = half - 0.40;
        let arch: Vec<_> = (0..=8)
            .map(|j| {
                let a = (j as f32 / 8. - 0.5) * PI;
                (
                    turn * v(a.sin() * w, top - w + a.cos() * w, half - 0.12),
                    0.10,
                )
            })
            .collect();
        k.tube(&arch, 6, Ashlar, Vec3::splat(0.94));
        let (a, b) = (
            turn * v(-w, bell + 0.62, half - 0.10),
            turn * v(w, bell + 0.62, half - 0.10),
        );
        k.beam(a, b, 0.09, 0.09, Vec3::Y, Timber, wood);
    }
    k.beam(
        v(-half + 0.1, top - 0.42, 0.),
        v(half - 0.1, top - 0.42, 0.),
        0.14,
        0.14,
        Vec3::Y,
        Timber,
        wood,
    );
    let line = [
        (0.34, 0.),
        (0.30, 0.05),
        (0.22, 0.20),
        (0.19, 0.42),
        (0.11, 0.52),
        (0.02, 0.55),
    ];
    k.turned(
        v(0., top - 1.04, 0.),
        &line,
        16,
        0.,
        Metal,
        v(1., 0.72, 0.38),
    );
    k.block(
        v(-half - 0.10, top, -half - 0.10),
        v(half + 0.10, top + 0.16, half + 0.10),
        Ashlar,
        Vec3::splat(0.92),
    );
    // The spire: square below, and from there up eight sides.
    let spire = 4.6 + 1.4 * site.roll(5, 841);
    let (n8, rows) = (8, 14);
    let slate = v(0.34, 0.62, 0.88);
    k.sheet(
        [n8 * 4, rows],
        Vec2::new(6., spire),
        |a, b| {
            let u = a * TAU;
            let step = TAU / n8 as f32;
            let off = (u + step * 0.5).rem_euclid(step) - step * 0.5;
            let eight = (step * 0.5).cos() / off.cos();
            let corner = (u.sin().abs().max(u.cos().abs())).recip().min(1.32);
            let foot = (1. - b / 0.16).max(0.);
            let r = (half + 0.05) * (eight + (corner - eight) * foot);
            let r = r * (1. - b).powf(1.08) * (0.86 + 0.14 * foot) + 0.02;
            v(u.sin() * r, top + 0.14 + spire * b, u.cos() * r)
        },
        Clay,
        |_, b| slate * (0.88 + 0.16 * ((b * 60.).fract())),
    );
    let c = Vec3::Y * (top + spire + 0.10);
    k.stone(c + Vec3::Y * 0.08, Vec3::splat(0.10), 1, Metal, GOLD);
    k.beam(c, c + Vec3::Y * 1.05, 0.06, 0.05, Vec3::Z, Metal, GOLD);
    let arm = c + Vec3::Y * 0.74;
    k.beam(
        arm - Vec3::X * 0.28,
        arm + Vec3::X * 0.28,
        0.05,
        0.06,
        Vec3::Y,
        Metal,
        GOLD,
    );
    k.home();
}
