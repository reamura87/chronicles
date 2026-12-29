//! Close-up details share the landscape draw call, terrain seed and materials.
use super::*;

// Map a rounded, eroded dome onto one disk in the crag swatch. Adjacent
// rings share vertices, including the longitude seam and the crown.
pub(super) fn rock(m: &mut Batch, base: Vec3, axes: Vec3, stone: Vec3, phase: f32, zone: Zone) {
    let scale = axes.max_element();
    if axes.x.max(axes.z) >= 0.135 {
        m.stones.push(water_view::Stone { base, axes, phase });
    }
    let (sides, rings) = if m.thin {
        if scale > 0.19 { (10, 4) } else { (6, 3) }
    } else if scale > 0.42 {
        (24usize, 10usize)
    } else if scale > 0.19 {
        (16, 7)
    } else if scale > 0.09 {
        (11, 5)
    } else {
        (8, 3)
    };
    let wet = 1. - smooth((base.y - land().stage(base.z) + 0.04) * 3.4);
    let arid = matches!(
        zone,
        Zone::Desert | Zone::Badlands | Zone::Polar | Zone::Savanna | Zone::Tundra
    );
    let seed = phase + 0.47 * base.x + 0.37 * base.z;
    let (sin, cos) = seed.sin_cos();
    let skew = Vec3::new(0.21 * cos, 0., 0.16 * sin);
    let start = m.begin_patch();
    m.uv.resize(start as usize, ground_art::NEUTRAL);
    let center = sides * rings;
    let at = |i: usize, k: usize| {
        if k == rings {
            center
        } else {
            k * sides + i % sides
        }
    };
    let mut surface = Vec::with_capacity(center + 1);
    // A broad, slanted top and a buried skirt. Use lower relief on stones
    // near water, retaining the silhouette of broken rock on dry slopes.
    let rough = 1. - 0.53 * wet;
    let radius = (scale * 2.04).clamp(0.46, 1.73);
    let offset = Vec2::splat(2.) + Vec2::new(cos, sin) * (1.78 - radius);
    for k in 0..=rings {
        let f = k as f32 / rings as f32;
        let (y, r) = (-0.66 + f * (TAU * 0.25 + 0.66)).sin_cos();
        for i in 0..if k == rings { 1 } else { sides } {
            let a = TAU * i as f32 / sides as f32 + phase;
            let (z, x) = a.sin_cos();
            let folds =
                (3. * a + seed + 0.87 * y).sin() * 0.113 + (5. * a - seed * 0.7 - y).cos() * 0.055;
            let chip = (8. * a + 4. * y + seed).sin() * (11. * y + 3. * a).cos();
            let rr = if k == rings {
                0.
            } else {
                r.powf(0.84) * (1. + rough * (folds + 0.036 * chip))
            };
            let lift = y.signum() * y.abs().powf(0.86)
                + rr * (0.17 * (a + seed).sin() + 0.057 * folds + 0.041 * chip * rough);
            let local = Vec3::new(rr * x, lift, rr * z) + skew * y;
            let p = base + axes * local;
            let st = offset + Vec2::new(x, z) * (1. - f) * radius;
            surface.push((
                p,
                ground_art::uv(Finish::Crag, 0, 0, Vec3::new(st.x, 0., st.y)),
            ));
        }
    }
    // Area-weighted normals soften the silhouette without smoothing away
    // the shallow fissures and mineral bands of the generated normal map.
    let mut normals = vec![Vec3::ZERO; surface.len()];
    let mut face = |a: usize, b: usize, c: usize| {
        let n = (surface[b].0 - surface[a].0).cross(surface[c].0 - surface[a].0);
        for v in [a, b, c] {
            normals[v] += n;
            m.indices.push(start + v as u32);
        }
    };
    for k in 0..rings {
        for i in 0..sides {
            let (a, b, c) = (at(i, k), at(i, k + 1), at(i + 1, k));
            face(a, b, c);
            if k + 1 < rings {
                face(c, b, at(i + 1, k + 1));
            }
        }
    }
    for ((p, uv), sum) in surface.into_iter().zip(normals) {
        let n = sum.try_normalize().unwrap_or(Vec3::Y);
        let q = p - base;
        let fine = land().noise(p.x - p.y * 0.37, p.z + p.y, 0.081, 681);
        let mottling = land().noise(p.x + p.y * 0.71, p.z, 0.32, 682);
        let seam = (q.y * 22. + q.x * 4.1 + q.z * 3.3 + fine + seed).sin();
        let shade = 0.53 + 0.49 * smooth(q.y / axes.y + 0.34);
        let mut color = stone * (0.62 + 0.42 * mottling + 0.27 * fine + 0.079 * seam);
        if !arid {
            let cover = smooth((0.59 * n.y + mottling + 0.33 * fine + 0.14 * wet - 1.09) * 4.6);
            let moss =
                Vec3::new(0.083, 0.162, 0.037).lerp(Vec3::new(0.28, 0.313, 0.077), fine * fine);
            color = color.lerp(moss, cover * 0.92);
        }
        let damp = wet * (1. - smooth((p.y - land().stage(p.z) + 0.013) * 13.));
        m.vertex(p, n, color * shade * (1. - 0.38 * damp));
        m.uv.push(uv);
    }
    m.end_patch();
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Grass {
    Short,
    Meadow,
    Reed,
    Sedge,
    Lavender,
}

// Bend grass along a quadratic arc. The two sides have different normals,
// giving a fine highlight along the fold as the ribbon turns.
pub(super) fn tuft(
    m: &mut Batch,
    p: Vec3,
    height: f32,
    tint: Vec3,
    seed: f32,
    kind: Grass,
    earth: &terrain::Earth,
) {
    let gain = biome::wind_gain(p.xz());
    let (count, steps, width, foot) = match kind {
        Grass::Short => (6_u64, 3, 0.013, 0.072),
        Grass::Sedge => (13, 10, 0.014, 0.051),
        Grass::Reed => (11, 12, 0.018, 0.079),
        Grass::Meadow => (9, 10, 0.010, 0.054),
        Grass::Lavender => (8, 7, 0.008, 0.039),
    };
    // Where a blade is narrower than a pixel, one stands for two.
    let (count, steps, width) = match kind {
        _ if !m.thin => (count, steps, width),
        Grass::Short => (count / 2, 1, width * 2.),
        _ => (count.div_ceil(2), 3, width * 2.),
    };
    let rand = |salt: u64| {
        land().hash(
            (p.x * 100.).round() as i32,
            (p.z * 100.).round() as i32,
            7200 + salt,
        )
    };
    let lean = Vec3::new(
        0.17 + 0.16 * seed,
        0.,
        0.12 * (p.x * 0.68 + p.z * 0.43).sin(),
    );
    let size = (height * 3.).clamp(0.51, 1.1);
    m.uv.resize(m.positions.len(), ground_art::NEUTRAL);
    m.begin_patch();
    for i in 0..count {
        let key = i * 8;
        let angle = seed * TAU + 2.39996 * i as f32 + 0.59 * rand(key);
        let (sn, cs) = angle.sin_cos();
        let d = Vec3::new(cs, 0., sn);
        let side = d.cross(Vec3::Y);
        let arch = rand(key + 1);
        let mut root = p + d * foot * arch;
        root.y = earth.height(root.x, root.z) - 0.012;
        let h = height * (0.64 + 0.48 * rand(key + 2));
        let spread = 0.21 + arch * 0.78;
        let bend = (rand(key + 3) - 0.5) * 0.36;
        let tip =
            root + (d * spread + lean + side * bend + Vec3::Y * (1. - arch * arch * 0.76)) * h;
        let mid = root + (d * (0.09 + 0.16 * arch) + Vec3::Y * (0.69 + 0.21 * arch)) * h;
        let turn = rand(key + 4) * 1.42 - 0.71;
        let w = width * (0.62 + 0.67 * rand(key + 5)) * size;
        let c = tint * (0.72 + 0.48 * rand(key + 6));
        let dry = rand(key + 7);
        let light = c.lerp(
            Vec3::new(0.43, 0.37, 0.108),
            0.43 * smooth((dry - 0.68) * 3.2),
        );
        // Flex is the bending lever in metres. Both edges of each section
        // get identical weights, irrespective of slope or blade direction.
        let lever = (gain * h * (0.76 + 0.24 * dry)).min(0.98);
        let offset = m.positions.len() as u32;
        for k in 0..steps {
            let u = k as f32 / steps as f32;
            let t = if kind == Grass::Short {
                u
            } else {
                u + 0.031 * (TAU * u).sin()
            };
            let center = root.lerp(mid, t).lerp(mid.lerp(tip, t), t);
            let cross = side + d * (turn * (1.9 * t - 0.42));
            let taper = if kind == Grass::Short {
                1. - 0.90 * t * t
            } else {
                (1. - t * t).powf(0.81)
            };
            let half = cross * w * (0.81 + 0.59 * t) * taper;
            let n = (Vec3::Y * (0.63 + t) + d * (0.87 - t * 0.47)).normalize();
            let pigment = c.lerp(light, t) * (0.24 + 0.86 * t);
            for s in [-1., 1.] {
                m.vertex(
                    center + half * s,
                    (n + cross * s * 0.24).normalize(),
                    pigment * (1. + s * 0.11),
                );
                m.uv.push(ground_art::blade_uv(s, t));
                m.colors.last_mut().unwrap()[3] = 1. - lever * t * t * (1.5 - 0.5 * t);
            }
            let a = offset + 2 * k;
            m.indices.extend([a, a + 2, a + 1]);
            if k + 1 < steps {
                m.indices.extend([a + 1, a + 2, a + 3]);
            }
        }
        m.vertex(tip, (Vec3::Y + d * 0.17).normalize(), light * 1.31);
        m.uv.push(ground_art::blade_uv(0., 1.));
        m.colors.last_mut().unwrap()[3] = 1. - lever;
    }
    m.end_patch();
    if matches!(kind, Grass::Reed | Grass::Meadow | Grass::Lavender) {
        let stems = if kind == Grass::Reed {
            1 + (rand(310) * 2.) as usize
        } else {
            2
        };
        for i in 0..stems {
            let a = seed * TAU + 2.4 * i as f32;
            let d = Vec3::new(a.cos(), 0., a.sin());
            let stalk = (lean * 0.51
                + d * (0.07 + 0.28 * rand(300 + i as u64))
                + Vec3::Y * (0.91 + 0.35 * rand(304 + i as u64)))
                * height;
            let start = m.positions.len();
            let top = stem(m, p, stalk, tint);
            seed_head(m, top, stalk.normalize(), kind, seed + i as f32);
            bend_stalk(m, start, p, stalk.y);
        }
    }
}

// Leaf margins sweep past a raised midrib and curl down towards the tip.
pub(super) fn rosette(
    m: &mut Batch,
    p: Vec3,
    height: f32,
    width: f32,
    color: Vec3,
    seed: f32,
    count: u32,
) {
    m.begin_patch();
    m.uv.resize(m.positions.len(), ground_art::NEUTRAL);
    for i in 0..count {
        let a = seed * TAU + 2.39996 * i as f32;
        let d = Vec3::new(a.cos(), 0., a.sin());
        let side = d.cross(Vec3::Y);
        let rank = i as f32 / count as f32;
        let length = height * (0.57 + 0.51 * seed + 0.19 * (3.7 * a).sin());
        let end = p + (d * (1. - 0.71 * rank) + Vec3::Y * (0.24 + 0.88 * rank)) * length;
        let mid = p.lerp(end, 0.49) + length * (Vec3::Y * 0.41 + side * 0.17 * a.sin());
        let first = m.positions.len() as u32;
        // Far away three rows and no midrib keep the outline.
        let (rows, columns) = if m.thin { (2, 2) } else { (5, 3) };
        for j in 0..=rows {
            let t = j as f32 / rows as f32;
            let center = p.lerp(mid, t).lerp(mid.lerp(end, t), t);
            let w = width * (0.035 + 4. * t * (1. - t)) * (0.88 + 0.23 * a.sin());
            let normal = (Vec3::Y + d * (0.94 - rank - 0.93 * t)).normalize();
            for k in 0..columns {
                let s = 2. * k as f32 / (columns - 1) as f32 - 1.;
                let edge = center + w * (side * s - Vec3::Y * s.abs() * (0.32 + 0.17 * a.cos()));
                let c = color * (0.25 + 0.81 * t + 0.085 * rank) * (1.09 - 0.26 * s.abs());
                m.vertex(edge, (normal + side * s * 0.36).normalize(), c * 1.29);
                m.uv.push(ground_art::rosette_uv(s, t));
                m.colors.last_mut().unwrap()[3] = 1. - (length * 0.79).min(0.94) * t * t;
                if j < rows && k + 1 < columns {
                    let v = first + j * columns + k;
                    let up = v + columns;
                    m.indices.extend([v, up, v + 1, v + 1, up, up + 1]);
                }
            }
        }
    }
    m.end_patch();
}

fn bend_stalk(m: &mut Batch, start: usize, root: Vec3, height: f32) {
    // Fill the atlas coordinates on both LODs, including seed heads and
    // the disc of a flower. Petals already carry their own radial UVs.
    m.uv.resize(start.max(m.uv.len()), ground_art::NEUTRAL);
    for &[x, y, z] in &m.positions[m.uv.len()..] {
        let s = ((x - root.x) * 23. + (z - root.z) * 17.).sin();
        let t = (y - root.y) / height;
        m.uv.push(ground_art::blade_uv(s, (t * 0.74).clamp(0., 1.)));
    }
    let lever = (0.69 * height * biome::wind_gain(root.xz())).min(0.92);
    for (p, c) in m.positions[start..].iter().zip(&mut m.colors[start..]) {
        let f = ((p[1] - root.y) / height).clamp(0., 1.);
        c[3] = 1. - lever * f * f;
    }
}

fn stem(m: &mut Batch, p: Vec3, stalk: Vec3, color: Vec3) -> Vec3 {
    let mid = p + stalk * Vec3::new(0.21, 0.55, 0.21);
    let top = p + stalk;
    if m.thin {
        let side = stalk.any_orthonormal_vector() * 0.009;
        for q in [p - side, p + side, top] {
            m.vertex(q, Vec3::Y, color * 0.57);
        }
        return top;
    }
    let first = m.begin_patch();
    for j in 0..=4 {
        let f = j as f32 * 0.25;
        let center = p.lerp(mid, f).lerp(mid.lerp(top, f), f);
        for i in 0..4 {
            let (s, c) = (i as f32 * TAU / 4.).sin_cos();
            let d = Vec3::new(c, 0., s);
            m.vertex(
                center + d * (0.007 - 0.003 * f),
                (d + Vec3::Y).normalize(),
                color * (0.29 + 0.57 * f),
            );
            if j < 4 {
                let a = first + 4 * j + i;
                let b = first + 4 * j + (i + 1) % 4;
                m.indices.extend([a, a + 4, b, b, a + 4, b + 4]);
            }
        }
    }
    m.end_patch();
    top
}

fn seed_head(m: &mut Batch, p: Vec3, axis: Vec3, kind: Grass, seed: f32) {
    let u = axis.any_orthonormal_vector();
    let v = u.cross(axis);
    if m.thin {
        // Two crossed spindles, as wide as what they stand for.
        let (from, long, wide, pigment) = match kind {
            Grass::Reed => (-0.012, 0.157, 0.022, Vec3::new(0.142, 0.061, 0.023)),
            Grass::Lavender => (0., 0.15, 0.022, Vec3::new(0.41, 0.21, 0.65)),
            _ => (0., 0.24, 0.02, Vec3::new(0.82, 0.71, 0.43)),
        };
        let a = p + axis * from;
        for side in [u, v] {
            let mid = a + axis * long * 0.45;
            for q in [
                a,
                mid - side * wide,
                a + axis * long,
                a,
                a + axis * long,
                mid + side * wide,
            ] {
                m.vertex(q, (Vec3::Y + side * 0.4).normalize(), pigment * 0.9);
            }
        }
        return;
    }
    if kind == Grass::Reed {
        // A velvet brown spike with rounded ends, attached to its own stem.
        let first = m.begin_patch();
        for (j, (y, r)) in [
            (-0.012, 0.005),
            (0., 0.017),
            (0.018, 0.022),
            (0.127, 0.019),
            (0.14, 0.012),
            (0.145, 0.002),
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..9 {
                let (s, c) = (i as f32 * TAU / 9.).sin_cos();
                let n = u * c + v * s;
                let pigment = Vec3::new(0.142, 0.061, 0.023)
                    * (0.73 + 0.43 * y + 0.17 * (seed + 11. * c).sin());
                m.vertex(
                    p + axis * y + n * r,
                    (n + axis * (7. * y - 0.21)).normalize(),
                    pigment,
                );
                if j < 5 {
                    let a = first + 9 * j as u32 + i;
                    let b = first + 9 * j as u32 + (i + 1) % 9;
                    m.indices.extend([a, a + 9, b, b, a + 9, b + 9]);
                }
            }
        }
        m.end_patch();
        return;
    }
    let pigment = if kind == Grass::Lavender {
        Vec3::new(0.41, 0.21, 0.65)
    } else {
        Vec3::new(0.67, 0.49, 0.16)
    };
    // The panicle fans out from successive nodes on a continuous rachis.
    let plume = kind == Grass::Meadow;
    let count = if plume { 24 } else { 15 };
    let pigment = if plume {
        pigment.lerp(Vec3::new(0.92, 0.85, 0.62), 0.61)
    } else {
        pigment
    };
    let length = if plume { 0.215 } else { 0.133 };
    let spine = |t: f32| p + axis * length * t + u * length * 0.33 * t * t;
    for i in 0..count {
        let t = i as f32 / count as f32;
        let (s, c) = (seed * TAU + i as f32 * 2.4).sin_cos();
        let d = u * c + v * s;
        let a = spine(t);
        let b = spine(t + 1. / count as f32);
        let side = d.cross(axis);
        let end = spine(t + 0.21) + d * (0.048 - 0.035 * t) * (0.91 + 0.21 * s);
        let mid = a.lerp(end, 0.52) + d * 0.007;
        let wing = side * if plume { 0.0048 } else { 0.008 };
        let n = (Vec3::Y + d * 0.75).normalize();
        let tint = pigment * (0.62 + 0.52 * t + 0.1 * c);
        for point in [
            a - u * 0.002,
            a + u * 0.002,
            b,
            a,
            mid - wing,
            end,
            end,
            mid + wing,
            a,
        ] {
            m.vertex(point, n, tint);
        }
        if plume {
            let awn = end + (end - a) * 0.69;
            for point in [mid - wing * 0.41, mid + wing * 0.41, awn] {
                m.vertex(point, n, tint * 1.21);
            }
        }
    }
}

pub(super) fn flower_head(m: &mut Batch, p: Vec3, tint: Vec3, petal: Vec3, seed: f32) {
    let (s, c) = (seed * TAU).sin_cos();
    let up = Vec3::new(c * 0.34, 1., s * 0.34).normalize();
    let start = m.positions.len();
    let st = stem(m, p, up * (0.21 + 0.14 * seed), tint);
    m.uv.resize(start, ground_art::NEUTRAL);
    for &[x, y, z] in &m.positions[start..] {
        let offset = Vec3::new(x, y, z) - p;
        let f = (offset.y / (st.y - p.y)).clamp(0., 1.);
        m.uv.push(ground_art::blade_uv(((offset.x - offset.z) * 47.).sin(), f));
    }
    let u = up.any_orthonormal_vector();
    let v = u.cross(up);
    let count = 7 + (seed * 5.) as usize;
    for i in 0..count {
        let (s, c) = (seed + i as f32 * TAU / count as f32).sin_cos();
        let d = u * c + v * s;
        let side = d.cross(up);
        let length = 0.061 + 0.014 * seed + 0.006 * s;
        if m.thin {
            for (f, w) in [(0., 0.), (0.9, -0.024), (0.9, 0.024)] {
                m.vertex(
                    st + d * length * f + up * 0.012 * f + side * w,
                    up,
                    petal * 0.95,
                );
                m.uv.push(ground_art::rosette_uv(w / 0.024, f));
            }
            continue;
        }
        let a = m.begin_patch();
        for (j, (f, w)) in [
            (0., 0.004),
            (0.47, 0.021),
            (0.81, 0.024),
            (0.96, 0.016),
            (1., 0.005),
        ]
        .into_iter()
        .enumerate()
        {
            let center = st
                + d * length * f
                + up * (0.033 * f - 0.024 * f * f + 0.012 * c * f)
                + side * 0.006 * s * f * f;
            for sign in [-1_f32, 0., 1.] {
                let fold = sign.abs() * w;
                m.vertex(
                    center + side * sign * w * (0.81 + 0.15 * s) + up * fold * (0.31 + 0.1 * c),
                    (up - side * sign * 0.38 + d * (f - 0.44) * 0.62).normalize(),
                    petal.lerp(Vec3::new(0.91, 0.39, 0.041), 0.62 * (1. - f).powi(3))
                        * (0.71 + 0.44 * f - 0.11 * sign.abs()),
                );
                m.uv.push(ground_art::rosette_uv(sign, f));
            }
            if j < 4 {
                for k in 0..2 {
                    let b = a + 3 * j as u32 + k;
                    m.indices.extend([b, b + 1, b + 3, b + 1, b + 4, b + 3]);
                }
            }
        }
        m.end_patch();
    }
    m.crown(st, 0.019, 0.014, Vec3::new(0.86, 0.32, 0.039), seed * TAU);
    bend_stalk(m, start, p, st.y - p.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_geometry(m: &Batch) {
        assert_eq!(m.positions.len(), m.normals.len());
        assert_eq!(m.positions.len(), m.colors.len());
        assert!(
            m.normals
                .iter()
                .all(|n| (Vec3::from(*n).length_squared() - 1.).abs() < 0.001)
        );
        assert_eq!(m.indices.len() % 3, 0);
        for f in m.indices.chunks_exact(3) {
            let [a, b, c] = [f[0], f[1], f[2]].map(|i| Vec3::from(m.positions[i as usize]));
            assert!((b - a).cross(c - a).length_squared() > 1e-18);
        }
    }

    #[test]
    fn stone_rings_share_edges_and_keep_a_single_crown() {
        for scale in [0.054, 0.12, 0.25, 0.63] {
            let make = |phase| {
                let mut m = Batch::default();
                rock(
                    &mut m,
                    Vec3::new(-6., 0., 19.),
                    Vec3::new(1., 0.74, 0.83) * scale,
                    Vec3::splat(0.24),
                    phase,
                    Zone::Temperate,
                );
                m
            };
            let m = make(1.3);
            check_geometry(&m);
            assert_eq!(m.positions, make(1.3).positions);
            assert_ne!(m.positions, make(2.9).positions);
            assert!(m.positions.len() * 3 < m.indices.len());
            assert_eq!(m.uv.len(), m.positions.len());
            let [left, top] = ground_art::uv(Finish::Crag, 0, 0, Vec3::ZERO);
            let [right, bottom] = ground_art::uv(Finish::Crag, 0, 0, Vec3::splat(4.));
            assert!(
                m.uv.iter()
                    .all(|&[u, v]| { (left..=right).contains(&u) && (top..=bottom).contains(&v) })
            );
            let mut edges = BTreeMap::new();
            for f in m.indices.chunks_exact(3) {
                for i in 0..3 {
                    let mut edge = [f[i], f[(i + 1) % 3]];
                    edge.sort_unstable();
                    *edges.entry(edge).or_insert(0) += 1;
                }
            }
            // Only the skirt buried below the ground is open.
            for ([i, j], count) in edges {
                if count == 1 {
                    assert!(m.positions[i as usize][1] < 0. && m.positions[j as usize][1] < 0.);
                } else {
                    assert_eq!(count, 2);
                }
            }
        }
    }

    #[test]
    fn grass_flex_is_zero_at_roots_and_continuous_across_blade_width() {
        let mut m = Batch::default();
        tuft(
            &mut m,
            Vec3::ZERO,
            0.42,
            Vec3::ONE,
            0.46,
            Grass::Short,
            &default(),
        );
        assert_eq!(m.colors.len(), 6 * 7);
        assert_eq!(m.indices.len(), 6 * 5 * 3);
        check_geometry(&m);
        for blade in m.colors.chunks_exact(7) {
            assert_eq!(blade[0][3], 1.);
            for section in blade.chunks_exact(2) {
                assert_eq!(section[0][3], section[1][3]);
            }
            assert!(blade.windows(2).all(|v| v[0][3] >= v[1][3]));
            assert!(blade[6][3] < 0.9);
        }
        let start = m.colors.len();
        rock(
            &mut m,
            Vec3::ZERO,
            Vec3::splat(0.34),
            Vec3::ONE,
            2.,
            Zone::Wetland,
        );
        assert!(m.colors[start..].iter().all(|c| c[3] == 1.));
    }

    #[test]
    fn herb_patches_and_plain_triangles_can_share_one_mesh() {
        let mut m = Batch::default();
        let plain = |m: &mut Batch| m.tri(Vec3::ZERO, Vec3::Z, Vec3::X, Vec3::ONE);
        for kind in [
            Grass::Short,
            Grass::Meadow,
            Grass::Reed,
            Grass::Sedge,
            Grass::Lavender,
        ] {
            plain(&mut m);
            tuft(
                &mut m,
                Vec3::ZERO,
                0.46,
                Vec3::splat(0.28),
                0.53,
                kind,
                &default(),
            );
        }
        flower_head(&mut m, Vec3::ZERO, Vec3::ONE, Vec3::ONE, 0.3);
        rosette(&mut m, Vec3::ZERO, 0.31, 0.045, Vec3::ONE, 0.31, 7);
        plain(&mut m);
        let last = m.positions.len() - 1;
        let mut used = std::collections::BTreeSet::new();
        let mesh = m.mesh();
        let indices = mesh.indices().unwrap();
        assert_eq!(indices.len() % 3, 0);
        used.extend(indices.iter());
        assert_eq!(used.len(), last + 1);
        assert_eq!(used.last(), Some(&last));
    }
}
