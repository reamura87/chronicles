//! Welded gallery surfaces. The one-metre halo is sampled from the same
//! field as walking, including both sides of every chunk and ramp seam.
use super::*;
use cave::{Cave, Column};
mod dripstone;

#[derive(Component)]
pub(crate) struct Gallery(pub (i32, i32));

/// Beyond the immediate neighbourhood a surface tile can only be seen
/// through the trench. Test its bounding disk against the two rays from
/// the eye through the corners of the opening, allowing room for crowns.
pub(super) struct Portal {
    eye: Vec2,
    axis: Vec2,
    left: Vec2,
    right: Vec2,
}
impl Portal {
    pub(super) fn new(c: &direct::Control, eye: Vec2) -> Option<Self> {
        let v = c.cave?;
        let axis = v.axis.as_vec2();
        let cut = c.local(v.point(cave::LIP, 0.));
        let toward = cut - eye;
        if v.level != 0 || toward.dot(axis) > -0.15 {
            return None;
        }
        let rim = axis.perp() * 7.;
        Some(Self {
            eye,
            axis,
            left: (toward + rim).normalize(),
            right: (toward - rim).normalize(),
        })
    }
    pub(super) fn admits(&self, tile: Vec2) -> bool {
        let d = tile - self.eye;
        let pad = 22.;
        d.dot(self.axis) <= pad && self.left.perp_dot(d) >= -pad && self.right.perp_dot(d) <= pad
    }
    pub(super) fn facing_in(&self, forward: Vec2, slope: f32) -> bool {
        // All rays are directed farther underground, including both edges
        // of the viewport. The near region is still kept in all directions.
        forward.dot(self.axis) > slope * forward.perp_dot(self.axis).abs() + 0.08
    }
}

pub(crate) fn opening(v: Cave, g: IVec2) -> bool {
    let p = (v.uv(g) + v.uv(g + IVec2::ONE)) * 0.5;
    (0.0..cave::LIP).contains(&p.x) && p.y.abs() < 6.
}

pub(super) fn build(
    m: &mut Batch,
    v: Cave,
    global: IVec2,
    local: IVec2,
    patch: &[(f32, Zone, bool)],
) {
    let middle = v.uv(global + IVec2::splat(8));
    if middle.abs().max_element() > 87. {
        return;
    }
    let stone = match planet::site(v.mouth.x, v.mouth.y).zone() {
        Zone::Badlands | Zone::Desert | Zone::Savanna => Vec3::new(0.52, 0.29, 0.185),
        Zone::Alpine | Zone::Polar | Zone::Tundra => Vec3::new(0.37, 0.407, 0.45),
        Zone::Wetland | Zone::Rainforest | Zone::Tropical => Vec3::new(0.32, 0.36, 0.30),
        _ => Vec3::new(0.37, 0.34, 0.305),
    };
    let mut columns = Vec::with_capacity(19 * 19);
    for level in 0..cave::FLOORS {
        let c = v.layer(level);
        if !c.intersects(middle) {
            continue;
        }
        let first = m.vertex_count();
        columns.clear();
        for (k, &(h, _, _)) in patch.iter().enumerate() {
            let g = global + IVec2::new(k as i32 % 19 - 1, k as i32 / 19 - 1);
            columns.push(c.column(g, h));
        }
        let mut indices = [[u32::MAX; 2]; 19 * 19];
        for j in 0..16 {
            for i in 0..16 {
                let d = IVec2::new(i, j);
                let g = global + d;
                let k = ((j + 1) * 19 + i + 1) as usize;
                let ids = [k, k + 19, k + 1, k + 20];
                if ids.iter().all(|&n| columns[n].width < -0.65) {
                    continue;
                }
                let center = (c.uv(g) + c.uv(g + IVec2::ONE)) * 0.5;
                if !c.owns(center) {
                    continue;
                }
                let open = level == 0 && opening(c, g);
                if !open && ids.iter().all(|&n| columns[n].floor == columns[n].roof) {
                    continue;
                }
                let at = |n: usize| {
                    let dir = IVec2::new(n as i32 % 19 - 1, n as i32 / 19 - 1);
                    let p = local + dir;
                    Vec3::new(p.x as f32, patch[n].0, p.y as f32)
                };
                let tint = stone * (1. - 0.07 * f32::from(level));
                let r = land().hash(g.x, g.y, 5737 + u64::from(level));
                if level == 0 && center.x == cave::LIP + 0.5 && center.y.abs() < 6. {
                    let (a, b) = match c.axis.to_array() {
                        [1, 0] => (0, 1),
                        [-1, 0] => (3, 2),
                        [0, 1] => (2, 0),
                        _ => (1, 3),
                    };
                    let (a, b) = (ids[a], ids[b]);
                    let (left, right) = (at(a), at(b));
                    let (lo, hi) = (left.with_y(columns[a].roof), right.with_y(columns[b].roof));
                    m.tri(left, lo, right, tint);
                    m.tri(right, lo, hi, tint);
                    if left.y > highlands::FOOT {
                        // Break up the flat lintel into overlapping ledges.
                        // Keep the lowest stone above the usable clearance.
                        let axis = c.axis.as_vec2();
                        let side = smooth((center.y.abs() - 1.7) / 3.5);
                        let height = (left.y - lo.y).max(0.);
                        for i in 0..3 {
                            let k = i as f32;
                            let seed = land().hash(g.x, g.y, 9850 + i);
                            let foot = left.y - height * (0.75 - 0.32 * k);
                            let root = left.with_y(foot.max(lo.y + 0.22))
                                - Vec3::new(axis.x, 0., axis.y) * (0.27 + 0.39 * seed);
                            upland::Slab {
                                strike: axis.perp(),
                                size: Vec3::new(
                                    1.09 + 0.42 * seed,
                                    0.41 + 0.11 * height + 0.38 * side,
                                    0.74 + seed * 0.68,
                                ),
                                color: tint * (0.7 + 0.14 * k),
                                seed,
                            }
                            .draw(m, root, true);
                        }
                    } else {
                        formation(m, left - Vec3::Y * 0.31, 0.86 + 0.43 * r, 0.58 + r, tint, r);
                    }
                }
                m.begin_patch();
                for roof in [false, true].into_iter().take(if open { 1 } else { 2 }) {
                    let [a, b, d, e] = ids.map(|n| {
                        let index = &mut indices[n][usize::from(roof)];
                        if *index == u32::MAX {
                            *index = m.vertex_count() as u32;
                            corner(m, &columns, n, at(n), roof, tint);
                        }
                        *index
                    });
                    m.indices.extend(if !roof {
                        [a, b, d, d, b, e]
                    } else {
                        [a, d, b, d, e, b]
                    });
                }
                m.end_patch();
                let wall = columns[k];
                let root = at(k);
                let f = land().hash(g.x, g.y, 5791 + u64::from(level));
                let floor = root.with_y(wall.floor);
                if open && center.x > 3. && (4.5..6.).contains(&center.y.abs()) && r > 0.29 {
                    formation(
                        m,
                        root - Vec3::Y * 0.31,
                        0.98 + 0.46 * r,
                        0.49 + 1.29 * f,
                        tint,
                        r,
                    );
                } else if (0.47..1.84).contains(&wall.width) && r < 0.31 {
                    formation(m, floor, 0.58 + 0.65 * f, 0.47 + 2.1 * f, tint, r);
                    if f > 0.62 {
                        formation(
                            m,
                            floor + Vec3::Y * 1.18,
                            0.42 + 0.47 * f,
                            0.86 + 1.46 * f,
                            tint * 0.87,
                            f,
                        );
                    }
                } else if wall.width > 1.8 && r < 0.113 {
                    let scatter = Vec2::from_angle(TAU * f) * 0.19;
                    formation(
                        m,
                        floor + Vec3::new(scatter.x, -0.025, scatter.y),
                        0.12 + 0.26 * f,
                        0.07 + 0.15 * f,
                        tint * 0.74,
                        r,
                    );
                }
                if !open && r > 0.62 && wall.width > 0.4 {
                    dripstone::grow(m, c, g, root, ids.map(|n| columns[n]), r, tint);
                }
            }
        }
        // Stone UVs encode surface class and skylight. Use the actual
        // vertex position so both sides of a chunk edge receive equal light.
        m.uv.resize(m.vertex_count(), [0., 0.]);
        for (p, st) in m.positions[first..].iter().zip(&mut m.uv[first..]) {
            let delta = Vec2::new(p[0], p[2]) - local.as_vec2();
            let axis = c.axis.as_vec2();
            let uv = c.uv(global) + Vec2::new(axis.dot(delta), axis.perp_dot(delta));
            st[1] = c.daylight(uv);
        }
    }
}

fn corner(m: &mut Batch, field: &[Column], k: usize, point: Vec3, roof: bool, tint: Vec3) {
    let h = |i: usize| if roof { field[i].roof } else { field[i].floor };
    let grad = Vec3::new(h(k - 1) - h(k + 1), 2., h(k - 19) - h(k + 19));
    let normal = grad.normalize() * if roof { -1. } else { 1. };
    let col = field[k];
    let side = Vec3::new(
        field[k + 1].width - field[k - 1].width,
        0.,
        field[k + 19].width - field[k - 19].width,
    );
    let closure = 1. - smooth(col.width / 1.68);
    let n = normal
        .lerp(side.normalize_or(normal), closure)
        .normalize_or(normal);
    // Integrate the local horizon above the tangent plane. Opposing
    // contributions cancel on sloping ground. No screen-space history.
    let sign = if roof { -1. } else { 1. };
    let horizon = [(1, 1.), (19, 1.), (18, 0.707), (20, 0.707)]
        .into_iter()
        .map(|(step, weight)| {
            ((h(k - step) + h(k + step) - 2. * h(k)) * sign * weight).clamp(0., 1.4)
        })
        .sum::<f32>();
    let occlusion = (0.49 + 0.51 * smooth(col.width / 4.2)) * (1. - 0.102 * horizon);
    let bounce = if roof { 0.74 } else { 1. };
    m.vertex(point.with_y(h(k)), n, tint * occlusion * bounce);
}

// A fractured shelf, sharing rings along its length.
pub(crate) fn formation(
    m: &mut Batch,
    base: Vec3,
    radius: f32,
    height: f32,
    color: Vec3,
    seed: f32,
) {
    let start = m.begin_patch();
    let lean = Vec2::from_angle(41. * seed) * radius * 0.32;
    let rings = [(-0.85, 0.82), (0.19, 1.), (0.81, 0.69)];
    for (j, (t, size)) in rings.into_iter().enumerate() {
        for i in 0..7 {
            let a = seed * 25. + TAU * i as f32 / 7.;
            let ray = Vec2::from_angle(a);
            let s = (a * 13. + seed * 42.).sin();
            let offset = ray * radius * size * (0.91 + 0.14 * s) + lean * t;
            let y = height * (t + 0.13 * (a * 3. + j as f32).sin());
            let p = base + Vec3::new(offset.x, y, offset.y);
            let n = Vec3::new(ray.x, [-0.35, 0.14, 0.72][j], ray.y).normalize();
            m.vertex(p, n, color * (0.81 + 0.09 * s + 0.07 * j as f32));
        }
    }
    m.vertex(base + Vec3::new(lean.x, height, lean.y), Vec3::Y, color);
    for i in 0..7 {
        let a = start + i;
        let b = start + (i + 1) % 7;
        for [x, y, z] in [
            [a, a + 7, b],
            [b, a + 7, b + 7],
            [a + 7, a + 14, b + 7],
            [b + 7, a + 14, b + 14],
            [a + 14, start + 21, b + 14],
        ] {
            m.indices.extend([x, y, z]);
        }
    }
    m.end_patch();
    // Exhausted seams can consist entirely of host rock. Preserve their
    // stone class even when no later mineral vertex pads the UV stream.
    m.uv.resize(m.vertex_count(), [0., 0.]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_through_the_aperture_keep_their_distant_tiles() {
        let v = cave::nearby(GroundPoint { x: 0, z: 0 }).unwrap();
        let c = direct::Control {
            cave: Some(v),
            origin: planet::origin(v.point(0., 0.)),
            ..default()
        };
        for side in [-4., 0., 4.] {
            let eye = c.local(v.point(26., side));
            let gate = Portal::new(&c, eye).unwrap();
            for edge in [-6., 0., 6.] {
                let ray = (c.local(v.point(cave::LIP, edge)) - eye).normalize();
                assert!(gate.admits(eye + ray * 315.));
                assert!(!gate.facing_in(ray, 0.8));
            }
            assert!(!gate.admits(eye + v.axis.as_vec2() * 150.));
            assert!(gate.facing_in(v.axis.as_vec2(), 0.8));
        }
        assert!(Portal::new(&c, c.local(v.point(2., 0.))).is_none());
    }

    #[test]
    fn adjacent_chunks_share_the_same_normals_and_the_same_rock_seam() {
        let c = cave::nearby(GroundPoint { x: 0, z: 0 }).unwrap();
        let mut patch = Vec::new();
        for z in -1..=17 {
            for x in -1..=17 {
                patch.push((90. + (x + z) as f32 * 0.01, Zone::Alpine, false));
            }
        }
        let start = c.mouth - IVec2::new(16, 8);
        let chunk = |d: IVec2| {
            let mut batch = Batch::default();
            let data = patch
                .iter()
                .map(|&(y, z, r)| (y + d.x as f32 * 0.01, z, r))
                .collect::<Vec<_>>();
            build(&mut batch, c, start + d, d, &data);
            batch.begin_patch();
            assert!(
                batch
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < batch.vertex_count())
            );
            assert_eq!(batch.indices.len() % 3, 0);
            assert_eq!(batch.uv.len(), batch.vertex_count());
            assert!(batch.normals.iter().all(|&n| Vec3::from(n).is_normalized()));
            batch
        };
        let left = chunk(IVec2::ZERO);
        let right = chunk(IVec2::new(16, 0));
        let mut matches = 0;
        for (&p, &n) in left.positions.iter().zip(&left.normals) {
            if p[0] != 16. || p[1] > 82. || p[2].fract() != 0. {
                continue;
            }
            if right.positions.iter().zip(&right.normals).any(|(&q, &r)| {
                Vec3::from(q).distance_squared(Vec3::from(p)) < 1e-8
                    && Vec3::from(r).distance_squared(Vec3::from(n)) < 1e-8
            }) {
                matches += 1;
            }
        }
        assert!(matches > 10, "{matches} common vertices at the overpass");
    }
}
