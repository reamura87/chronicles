//! Calcite grows along joints. A cell owns all of its drip points, even when
//! the skirts extend over an adjacent tile. Use the same diagonal as walking.
use super::*;

pub(super) fn grow(
    m: &mut Batch,
    cave: Cave,
    key: IVec2,
    origin: Vec3,
    corners: [Column; 4],
    draw: f32,
    stone: Vec3,
) {
    let uv = cave.uv(key);
    let noise = |i: u64| land().hash(key.x, key.y, 8110 + 64 * u64::from(cave.level) + i);
    let center = Vec2::new(0.28 + 0.44 * noise(0), 0.28 + 0.44 * noise(1));
    let col = Column::sample(corners, center);
    if col.roof - col.floor < 1.45 {
        return;
    }
    let fringe = col.width < 2.05;
    // Vary the density along sinuous bands rather than making every square
    // metre equally likely to carry a hanging formation.
    let seam = uv.x * 0.38
        + uv.y * 0.74
        + 1.75 * (uv.x * 0.21 - uv.y * 0.13).sin()
        + f32::from(cave.level);
    let damp = smooth(0.52 + 0.6 * seam.cos() + 0.24 * (0.46 * uv.x + 0.23 * uv.y).sin());
    if draw
        < if fringe {
            0.83 - 0.21 * damp
        } else {
            0.977 - 0.078 * damp
        }
    {
        return;
    }

    let milk = Vec3::new(0.84, 0.78, 0.64);
    let stain = Vec3::new(0.62, 0.39, 0.195);
    let tone = stone.lerp(milk.lerp(stain, 0.68 * noise(2)), 0.48 + 0.39 * damp);
    let line = Vec2::from_angle(1.99 + 0.36 * seam.sin() + 0.28 * noise(3));
    let count = if damp > 0.6 { 4 } else { 2 };
    let first = m.vertex_count();
    for i in 0..count {
        let k = 6 + 6 * i;
        let size = if i == 0 { 1. } else { 0.19 + 0.39 * noise(k) };
        let shift = match i {
            0 => 0.,
            1 => 0.29,
            2 => -0.33,
            _ => 0.51,
        };
        let spot = center + line * shift + line.perp() * ((noise(k + 1) - 0.5) * 0.18);
        if spot.min_element() < 0. || spot.max_element() > 1. {
            continue;
        }
        let h = Column::sample(corners, spot);
        let base = origin + Vec3::new(spot.x, 0., spot.y);
        let span = h.roof - h.floor;
        // An upright or a joined column may only stand in the unwalkable
        // apron. Use the actual field, including the irregular passage edge.
        let axis = cave.axis.as_vec2();
        let site = uv + Vec2::new(spot.dot(axis), spot.dot(axis.perp()));
        let width = cave.width(site);
        let side = width < 1.74 && h.width < 1.84;
        if span < 1.1 || width < 0.53 || !cave.owns(site) {
            continue;
        }
        let joined = side && i == 0 && noise(4) < 0.35 && span > 2.3;
        let seed = noise(k + 4);
        if joined {
            // One continuous neck. Intersecting two capped cones leaves a
            // sharp collar and a discontinuity in the polished highlights.
            spire(
                m,
                base.with_y(h.floor),
                span,
                0.31 + 0.12 * seed,
                tone,
                seed,
                true,
            );
            continue;
        }
        let allowance = if side { span } else { span - 2.68 };
        let drop = ((0.62 + 2.94 * noise(k + 2)) * size)
            .min(allowance)
            .min(span * 0.65);
        let radius = (0.09 + 0.27 * noise(k + 3)) * size.sqrt();
        if drop > 0.18 {
            spire(
                m,
                base.with_y(h.roof),
                -drop,
                radius.min(drop * 0.47),
                tone,
                seed,
                false,
            );
        }
        if side {
            let rise = (size * (0.41 + 1.58 * noise(k + 5))).min((span - drop.max(0.)) * 0.84);
            if rise > 0.16 {
                spire(
                    m,
                    base.with_y(h.floor),
                    rise,
                    (radius * 1.29).min(0.52),
                    tone * 0.88,
                    1. - seed,
                    false,
                );
            }
        }
    }
    // Reserve a negative rock class for waxy, water-polished calcite.
    // The gallery fills in skylight for all classes together afterwards.
    if m.vertex_count() > first {
        m.uv.resize(first, [0., 0.]);
        m.uv.resize(m.vertex_count(), [-1., 0.]);
    }
}

// Broad, rounded floors and slender pendant tips grow toward the same drop.
// The ring below the attachment is buried in the sloping host surface.
fn spire(m: &mut Batch, root: Vec3, height: f32, radius: f32, tint: Vec3, seed: f32, joined: bool) {
    let start = m.begin_patch();
    let down = height < 0.;
    let sign = height.signum();
    let sides = if radius < 0.14 { 6 } else { 10 };
    let bury = radius / height.abs();
    let profile: &[f32] = if joined {
        &[1.38, 1.08, 0.76, 0.58, 0.51, 0.54, 0.69, 0.92, 1.4]
    } else if down {
        &[1.43, 1., 0.68, 0.37, 0.16, 0.047]
    } else {
        &[1.36, 1., 0.79, 0.63, 0.44, 0.19]
    };
    let levels: &[f32] = if joined {
        &[-bury, 0.025, 0.145, 0.29, 0.46, 0.62, 0.79, 0.93, 1. + bury]
    } else {
        &[-bury, 0.04, 0.20, 0.51, 0.81, 0.965]
    };
    let phase = seed * TAU;
    let bend = Vec2::from_angle(phase * 3.1) * if joined { 0.025 } else { radius * 0.16 };
    let faces = |[a, b, c]: [u32; 3]| if down { [a, c, b] } else { [a, b, c] };
    for (j, (&t, &size)) in levels.iter().zip(profile).enumerate() {
        let prev = j.saturating_sub(1);
        let next = (j + 1).min(levels.len() - 1);
        let slope =
            (profile[prev] - profile[next]) * radius / ((levels[next] - levels[prev]) * height);
        for i in 0..sides {
            let angle = phase + TAU * i as f32 / sides as f32;
            let ray = Vec2::from_angle(angle);
            let flute = (4. * angle + phase + t * 0.93).cos();
            let grain = (3. * angle - phase * 0.51 + 2.1 * t).sin();
            let offset =
                ray * radius * size * (1. + 0.135 * flute + 0.087 * grain) + bend * t.max(0.);
            let p = root + Vec3::new(offset.x, height * t, offset.y);
            let n = ray + ray.perp() * 0.28 * (4. * angle + phase + t * 0.93).sin();
            let normal = Vec3::new(n.x, slope, n.y).normalize();
            let rim = if joined { t.min(1. - t) } else { t };
            let shade = (0.52 + 0.48 * smooth(rim * 3.6)) * (0.93 + 0.12 * flute + 0.075 * grain);
            m.vertex(p, normal, tint * shade);
            if j > 0 {
                let last = start + (j as u32 - 1) * sides;
                let (a, b) = (last + i, last + (i + 1) % sides);
                m.indices.extend(faces([a, a + sides, b]));
                m.indices.extend(faces([b, a + sides, b + sides]));
            }
        }
    }
    if joined {
        m.end_patch();
        return;
    }
    let tip = m.vertex_count() as u32;
    m.vertex(
        root + Vec3::new(bend.x, height, bend.y),
        Vec3::Y * sign,
        tint,
    );
    for i in 0..sides {
        m.indices
            .extend(faces([tip - sides + i, tip, tip - sides + (i + 1) % sides]));
    }
    m.end_patch();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calcite_has_unit_normals_and_outward_winding_in_both_directions() {
        for joined in [false, true] {
            for height in [-2., 1.6] {
                let mut m = Batch::default();
                spire(&mut m, Vec3::ZERO, height, 0.32, Vec3::ONE, 0.35, joined);
                assert_eq!(m.vertex_count(), if joined { 90 } else { 61 });
                assert!(m.normals.iter().all(|&n| Vec3::from(n).is_normalized()));
                for tri in m.indices.chunks_exact(3) {
                    let p = |i: usize| Vec3::from(m.positions[tri[i] as usize]);
                    let n = |i: usize| Vec3::from(m.normals[tri[i] as usize]);
                    let normal = (p(1) - p(0)).cross(p(2) - p(0));
                    assert!(normal.dot(n(0) + n(1) + n(2)) > 0.);
                }
            }
        }
    }

    #[test]
    fn gallery_drips_leave_the_walkable_corridor_clear_and_join_at_the_edges() {
        let cave = cave::nearby(GroundPoint { x: 0, z: 0 }).unwrap();
        let mut tall = 0;
        let mut hanging = 0;
        for x in 18..41 {
            for y in -12..=12 {
                let g =
                    cave.mouth + IVec2::new(x, y) * cave.axis.x + IVec2::new(-y, x) * cave.axis.y;
                let corners =
                    [IVec2::ZERO, IVec2::Y, IVec2::X, IVec2::ONE].map(|d| cave.column(g + d, 64.));
                let mut batch = Batch::default();
                grow(&mut batch, cave, g, Vec3::ZERO, corners, 1., Vec3::ONE);
                if batch.vertex_count() == 0 {
                    continue;
                }
                assert_eq!(batch.vertex_count(), batch.uv.len());
                assert!(batch.uv.iter().all(|st| st[0] < 0.));
                assert!(batch.vertex_count() <= 8 * 61);
                if corners.iter().all(|h| h.width > 3.) {
                    hanging += 1;
                    for p in &batch.positions {
                        let h = Column::sample(corners, Vec2::new(p[0], p[2]));
                        assert!(p[1] - h.floor > 2.3);
                    }
                } else if batch
                    .positions
                    .iter()
                    .any(|p| p[1] - Column::sample(corners, Vec2::new(p[0], p[2])).floor < 0.1)
                {
                    tall += 1;
                }
            }
        }
        assert!(hanging > 0 && tall > 0);
    }
}
