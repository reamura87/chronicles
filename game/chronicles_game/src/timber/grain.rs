//! Fresh wood: end grain with its rings on the left half of the picture, long
//! grain on the right. Colour, relief and cavities come from the same fibres.
use super::*;
use bevy::render::render_resource::TextureFormat;
use ground_art::field;
use terrain::smooth;

const SIZE: usize = 512;
/// Where the end grain is, and how far its bark reaches.
pub(super) const HEART: [f32; 2] = [0.25, 0.5];
pub(super) const REACH: [f32; 2] = [0.246, 0.492];

/// A place on the end of a log, from its middle (0) to the bark (1).
pub(super) fn end(angle: f32, r: f32) -> [f32; 2] {
    [
        HEART[0] + REACH[0] * r * angle.cos(),
        HEART[1] + REACH[1] * r * angle.sin(),
    ]
}
/// A place on wood split along its fibres, which run with `v`.
pub(super) fn long(u: f32, v: f32) -> [f32; 2] {
    [0.52 + 0.46 * u.clamp(0., 1.), v.clamp(0.01, 0.99)]
}

fn rings(x: f32, y: f32, grain: f32) -> (Vec3, f32, f32) {
    let region = terrain::land();
    let p = Vec2::new(x - 0.5, y - 0.5) / 0.492;
    let turn = p.to_angle() / TAU + 0.5;
    let off = p.length();
    // No trunk grows evenly round.
    let r = off
        + 0.030 * (field(region, turn, off, 5, 3, 9301) - 0.5)
        + 0.010 * (field(region, turn, off, 23, 9, 9302) - 0.5);
    let year = (r + 0.05 * field(region, 0.5, r, 2, 9, 9303)) * 24.;
    let late = year.fract().powi(4) * (0.55 + 0.45 * field(region, 0.3, year / 32., 2, 32, 9304));
    let heart = smooth((0.66 - r) * 9.);
    let fibre = field(region, x, y, 170, 170, 9305);
    let ray = smooth((field(region, turn, off, 210, 5, 9306) - 0.68) * 6.) * smooth(off * 5.);
    // It dries from the outside and opens towards the heart.
    let check = (0..5)
        .map(|k| {
            let at = terrain::land().hash(k, 3, 9307);
            let from = 0.10 + 0.4 * terrain::land().hash(k, 4, 9307);
            let d = (turn - at - 0.012 * (field(region, 0.5, off, 2, 14, 9308) - 0.5) + 0.5)
                .rem_euclid(1.)
                - 0.5;
            let wide = 0.0055 * smooth((off - from) * 4.) * smooth((0.93 - off) * 14.);
            smooth((wide - d.abs() * off * 6.3) * 260.)
        })
        .fold(0., f32::max);
    let stroke = field(
        region,
        x * 0.8 + y * 0.6,
        x * 0.6 - y * 0.8 + 1.,
        9,
        3,
        9309,
    );
    let wood = Vec3::new(0.86, 0.70, 0.49).lerp(Vec3::new(0.72, 0.49, 0.29), heart * 0.85);
    let mut tint = wood * (0.86 + 0.10 * fibre + 0.09 * stroke + 0.06 * grain) * (1. - 0.30 * late);
    tint += Vec3::splat(0.045) * ray;
    let bark = smooth((off - 0.935) * 60.);
    let bast = smooth((off - 0.905) * 60.) * (1. - bark);
    tint = tint.lerp(Vec3::new(0.62, 0.42, 0.24), bast * 0.7);
    tint = tint.lerp(Vec3::new(0.24, 0.17, 0.12) * (0.6 + 0.8 * fibre), bark);
    let pith = 1. - smooth((off - 0.012) * 90.);
    tint *= (1. - 0.45 * pith) * (1. - 0.78 * check);
    let relief =
        0.25 * fibre + 0.30 * late + 0.55 * stroke + 0.2 * ray - 0.9 * check + 0.5 * bark * fibre;
    (tint, relief, (1. - 0.75 * check - 0.2 * bark).max(0.15))
}

fn fibres(x: f32, y: f32, grain: f32) -> (Vec3, f32, f32) {
    let region = terrain::land();
    let bow = 0.05 * (field(region, x, y, 3, 2, 9320) - 0.5);
    let u = x + bow;
    let year = u * 17. + 1.5 * field(region, 0.4, y, 2, 3, 9321);
    let late = year.fract().powi(3);
    let fibre = field(region, u, y, 150, 7, 9322);
    let fine = field(region, u, y, 250, 21, 9323);
    let torn = smooth((field(region, u, y, 62, 5, 9324) - 0.70) * 7.);
    let tint = Vec3::new(0.85, 0.68, 0.46)
        * (0.74 + 0.17 * fibre + 0.10 * fine + 0.05 * grain)
        * (1. - 0.20 * late)
        * (1. - 0.30 * torn);
    (
        tint,
        0.55 * fibre + 0.25 * fine + 0.2 * late - 0.6 * torn,
        1. - 0.45 * torn,
    )
}

pub(super) fn material(images: &mut Assets<Image>) -> StandardMaterial {
    let halves = landscape::parallel(&[0, 1, 2, 3], |&k| {
        let (side, from) = (k % 2, k / 2 * SIZE / 2);
        (0..SIZE * SIZE / 2)
            .map(|i| {
                let (i, j) = (i % SIZE, i / SIZE + from);
                let (x, y) = (i as f32 / SIZE as f32, j as f32 / SIZE as f32);
                let grain = terrain::land().hash(i as i32, j as i32, 9300 + side as u64);
                if side == 0 {
                    rings(x, y, grain)
                } else {
                    fibres(x, y, grain)
                }
            })
            .collect::<Vec<_>>()
    });
    let at = |side: usize, i: usize, j: usize| {
        halves[side + 2 * (j * 2 / SIZE)][j % (SIZE / 2) * SIZE + i]
    };
    let byte = |x: f32| (x.clamp(0., 1.) * 255. + 0.5) as u8;
    let mut maps: [Vec<u8>; 3] = std::array::from_fn(|_| Vec::with_capacity(SIZE * SIZE * 11));
    for j in 0..SIZE {
        for x in 0..2 * SIZE {
            let (side, i) = (x / SIZE, x % SIZE);
            let (tint, _, open) = at(side, i, j);
            let relief = |i: usize, j: usize| at(side, i.min(SIZE - 1), j.min(SIZE - 1)).1;
            let dx = relief(i.saturating_sub(1), j) - relief(i + 1, j);
            let dy = relief(i, j.saturating_sub(1)) - relief(i, j + 1);
            let n = Vec3::new(dx, -dy, 0.62).normalize() * 0.5 + Vec3::splat(0.5);
            let [r, g, b] = tint.to_array().map(byte);
            maps[0].extend([r, g, b, 255]);
            let [r, g, b] = n.to_array().map(byte);
            maps[1].extend([r, g, b, 255]);
            maps[2].extend([byte(open), 206, 0, 255]);
        }
    }
    let [albedo, normal, orm] = maps;
    let mut add = |bytes, format| images.add(ground_art::texture(bytes, format, 2 * SIZE, SIZE));
    let packed = add(orm, TextureFormat::Rgba8Unorm);
    StandardMaterial {
        base_color_texture: Some(add(albedo, TextureFormat::Rgba8UnormSrgb)),
        normal_map_texture: Some(add(normal, TextureFormat::Rgba8Unorm)),
        metallic_roughness_texture: Some(packed.clone()),
        occlusion_texture: Some(packed),
        perceptual_roughness: 1.,
        reflectance: 0.28,
        ..default()
    }
}

/// Wood with a skin of bark, along Z, centred. Its ends show the rings, and
/// a few branches were cut off it.
pub(super) fn log(
    radius: f32,
    length: f32,
    bark: Vec3,
    wood: Vec3,
    seed: u64,
    split: bool,
) -> [Mesh; 2] {
    const SIDES: usize = 20;
    const ROWS: usize = 6;
    let rand = |k: u64| terrain::land().hash((seed % 9973) as i32, k as i32, 9400);
    let ridge: [f32; SIDES] = std::array::from_fn(|j| 0.93 + 0.12 * rand(j as u64));
    let mut skin = landscape::Batch::default();
    let mut ends = Vec::<(Vec3, Vec3, [f32; 2], f32)>::new();
    let spot = |j: usize, z: f32| {
        let a = TAU * (j % SIDES) as f32 / SIDES as f32;
        let bend = 0.05 * radius * (z * 2.3 + 6. * rand(50)).sin();
        let taper = 1. - 0.05 * z / length;
        let around = Vec3::new(a.cos(), a.sin(), 0.);
        (
            around * radius * ridge[j % SIDES] * taper + Vec3::new(bend, bend * 0.6, z),
            around,
        )
    };
    // The bark picture starts again at every second row.
    for part in 0..ROWS / 2 {
        let start = skin.begin_patch();
        for row in 0..=2 {
            let f = (part * 2 + row) as f32 / ROWS as f32;
            for j in 0..=SIDES {
                let (p, n) = spot(j, (0.5 - f) * length);
                let shade = 0.72 + 0.30 * rand(100 + (j % SIDES) as u64);
                skin.bark(p, n, bark * shade, j as f32 / SIDES as f32, row as f32 / 2.);
            }
            if row > 0 {
                skin.bark_strip(start + ((row - 1) * (SIDES + 1)) as u32, SIDES as u32);
            }
        }
    }
    for sign in [-1_f32, 1.] {
        let z = sign * length * 0.5;
        const STEPS: [f32; 5] = [0., 0.3, 0.6, 0.9, 1.];
        let face = |j: usize, k: usize| {
            let f = STEPS[k];
            let a = TAU * (j % SIDES) as f32 / SIDES as f32;
            let (rim, _) = spot(j, z);
            let hub = (spot(0, z).0 + spot(SIDES / 2, z).0) * 0.5;
            let mut p = hub.lerp(rim, f);
            // Two bites of the axe meet in a low ridge.
            let across = (p - hub).dot(Vec3::new(0.8, 0.6, 0.));
            p.z += sign * (0.14 * radius - 0.36 * across.abs()) * smooth((1. - f) * 5.);
            (p, end(a * sign + 6. * rand(60), f))
        };
        for k in 1..STEPS.len() {
            for j in 0..SIDES {
                let q = [
                    face(j, k - 1),
                    face(j, k),
                    face(j + 1, k),
                    face(j + 1, k - 1),
                ];
                for tri in [[0, 1, 2], [0, 2, 3]] {
                    if k == 1 && tri[1] == 2 {
                        continue;
                    }
                    let mut t = tri.map(|i| q[i]);
                    if sign < 0. {
                        t.swap(1, 2);
                    }
                    let n = (t[1].0 - t[0].0)
                        .cross(t[2].0 - t[0].0)
                        .normalize_or(Vec3::Z * sign);
                    ends.extend(t.map(|(p, uv)| (p, n, uv, 1.)));
                }
            }
        }
    }
    // Where branches were cut away: a collar of bark and an oval of wood.
    for k in 0..3_u64 {
        let a = 0.5 + 2.1 * (k as f32 - 1.) + 0.8 * rand(70 + k);
        let z = (0.8 * rand(80 + k) - 0.4) * length;
        let out = Vec3::new(a.sin(), a.cos(), 0.);
        let r = radius * (0.16 + 0.14 * rand(90 + k));
        let lean = (out + Vec3::Z * 0.55).normalize();
        let (u, v) = lean.any_orthonormal_pair();
        let foot = out * radius * 0.82 + Vec3::Z * z;
        let tip = foot + lean * (radius * 0.26 + r * 0.8);
        let start = skin.begin_patch();
        for (at, wide) in [(tip, 1.), (foot, 1.35)] {
            for j in 0..=8 {
                let (s, c) = (TAU * (j % 8) as f32 / 8.).sin_cos();
                let n = u * c + v * s;
                skin.bark(
                    at + n * r * wide,
                    n,
                    bark * 0.8,
                    j as f32 / 8. * 0.4,
                    0.3 * f32::from(wide < 1.1),
                );
            }
        }
        // `any_orthonormal_pair` is right-handed, so the strip from the tip down faces out.
        skin.bark_strip(start, 8);
        for j in 0..8 {
            let on = |j: usize| {
                let a = TAU * (j % 8) as f32 / 8.;
                (tip + (u * a.cos() + v * a.sin()) * r, end(a, 0.9))
            };
            let (p, uv) = on(j);
            let (q, st) = on(j + 1);
            ends.extend([
                (tip, lean, HEART, 0.95),
                (p, lean, uv, 0.95),
                (q, lean, st, 0.95),
            ]);
        }
    }
    if split {
        // A cleft along the top, with pale lips and a dark throat.
        const CUTS: usize = 16;
        let lip = |i: usize, side: f32| {
            let f = i as f32 / CUTS as f32;
            let z = (f - 0.5) * length * 0.94;
            let wide = radius * (0.05 + 0.20 * (1. - f)) * (0.75 + 0.5 * rand(120 + i as u64));
            let stray = radius * 0.16 * (rand(140 + i as u64 / 3) - 0.5);
            let x = stray + side * wide;
            Vec3::new(x, (radius * radius * 1.13 - x * x).max(0.).sqrt(), z)
        };
        for i in 0..CUTS {
            for side in [-1_f32, 1.] {
                let (a, b) = (lip(i, side), lip(i + 1, side));
                let (c, d) = (lip(i, side * 0.25), lip(i + 1, side * 0.25));
                let n = Vec3::new(-side * 0.7, 0.7, 0.).normalize();
                let v = |k: usize| k as f32 / CUTS as f32;
                let q = [
                    (a, 0.2, v(i), 1.),
                    (b, 0.2, v(i + 1), 1.),
                    (d, 0.6, v(i + 1), 0.10),
                    (c, 0.6, v(i), 0.10),
                ];
                let order = if side < 0. {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                };
                ends.extend(order.map(|k| (q[k].0, n, long(q[k].1, q[k].2), q[k].3)));
            }
            let (a, b) = (lip(i, -0.25), lip(i, 0.25));
            let (c, d) = (lip(i + 1, -0.25), lip(i + 1, 0.25));
            for p in [a, c, b, b, c, d] {
                ends.push((p, Vec3::Y, long(0.5, 0.5), 0.06));
            }
        }
    }
    [skin.mesh(), cut(ends, wood)]
}

/// Triangles that show the inside of the wood.
fn cut(points: Vec<(Vec3, Vec3, [f32; 2], f32)>, tint: Vec3) -> Mesh {
    let mut b = landscape::Batch::default();
    let mut uv = Vec::with_capacity(points.len());
    let mut tangents = Vec::with_capacity(points.len());
    for (p, n, st, light) in points {
        b.vertex(p, n, tint * light);
        uv.push(st);
        tangents.push(n.any_orthonormal_vector().extend(1.).to_array());
    }
    b.mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
}

/// Split and hewn plank (`1.45 m × 0.055 m × 0.24 m`, length along local Z).
pub(super) fn plank() -> Mesh {
    let half = Vec3::new(0.12, 0.0275, 0.725);
    let mut all = Vec::new();
    const CUTS: usize = 8;
    let rand = |i: usize, k: i32| terrain::land().hash(i as i32, k, 9500) - 0.5;
    // Its edges are not quite straight and its faces not quite even.
    let at = |i: usize, x: f32, y: f32| {
        let f = i as f32 / CUTS as f32;
        let side = 1 + i32::from(x > 0.);
        Vec3::new(
            x * (half.x + 0.020 * rand(i, side)),
            y * (half.y + 0.008 * rand(i, 4 + side)),
            (2. * f - 1.) * half.z,
        )
    };
    let corners = [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)];
    for i in 0..CUTS {
        for k in 0..4 {
            let ((x, y), (s, t)) = (corners[k], corners[(k + 1) % 4]);
            let (a, b) = (at(i, x, y), at(i, s, t));
            let (c, d) = (at(i + 1, s, t), at(i + 1, x, y));
            let n = (c - a).cross(b - a).normalize_or(Vec3::Y);
            let (u0, u1) = if k % 2 == 0 {
                (0.02, 0.62)
            } else {
                (0.66, 0.80)
            };
            let v = |i: usize| i as f32 / CUTS as f32;
            let q = [
                (a, u0, v(i)),
                (c, u1, v(i + 1)),
                (b, u1, v(i)),
                (d, u0, v(i + 1)),
            ];
            all.extend([0, 1, 2, 0, 3, 1].map(|m| (q[m].0, n, long(q[m].1, q[m].2), 1.)));
        }
    }
    for (i, n) in [(0, Vec3::NEG_Z), (CUTS, Vec3::Z)] {
        let q = corners.map(|(x, y)| (at(i, x, y), n, [0.25 + 0.10 * x, 0.70 + 0.045 * y], 0.92));
        let order = if n.z > 0. {
            [0, 2, 1, 0, 3, 2]
        } else {
            [0, 1, 2, 0, 2, 3]
        };
        all.extend(order.map(|m| q[m]));
    }
    cut(all, Vec3::ONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face of a closed shape looks away from its axis.
    #[test]
    fn logs_and_planks_face_outwards() {
        let [skin, ends] = log(0.2, 1.8, Vec3::splat(0.3), Vec3::ONE, 7, true);
        for mesh in [skin, ends, plank()] {
            let at = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let n = mesh
                .attribute(Mesh::ATTRIBUTE_NORMAL)
                .unwrap()
                .as_float3()
                .unwrap();
            let index: Vec<usize> = mesh
                .indices()
                .map_or((0..at.len()).collect(), |i| i.iter().collect());
            let (mut good, mut all) = (0, 0);
            for t in index.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(at[i]));
                let face = (b - a).cross(c - a);
                if face.length() > 1e-7 {
                    all += 1;
                    good += usize::from(face.dot(Vec3::from(n[t[0]])) > 0.);
                }
            }
            assert!(all > 20 && good * 50 >= all * 49, "{good} of {all}");
        }
    }
}
