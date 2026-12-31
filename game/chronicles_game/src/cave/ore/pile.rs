//! One exposed lens per harvest receipt. Its long axis follows the passage
//! wall. Successive blows remove the crown, middle and foot in that order.
use super::*;
use std::f32::consts::TAU;

pub(super) struct Bed {
    center: Vec2,
    front: Vec2,
    corner: Vec2,
    field: [Column; 25],
    clearance: f32,
}
impl Bed {
    pub(super) fn new(c: &direct::Control, v: Cave, id: NodeId) -> Self {
        let uv = v.position(id.position());
        let diff = |d: Vec2| v.width(uv + d) - v.width(uv - d);
        let axis = v.axis.as_vec2();
        let front =
            (axis * diff(Vec2::X * 0.55) + axis.perp() * diff(Vec2::Y * 0.55)).normalize_or(axis);
        let center = c.local(id.position());
        // Every fragment centre is within 1.4 m of the seam. Cache the
        // surrounding floor triangles once, even across a chunk boundary.
        let corner = center.round().as_ivec2() - IVec2::splat(2);
        let field = std::array::from_fn(|i| {
            let p = corner + IVec2::new(i as i32 % 5, i as i32 / 5);
            v.column(c.global(p.x, p.y), c.vertex(p.x, p.y))
        });
        let mut bed = Self {
            center,
            front,
            corner: corner.as_vec2(),
            field,
            clearance: 0.,
        };
        let h = bed.sample(center);
        bed.clearance = h.roof - h.floor;
        bed
    }

    fn sample(&self, p: Vec2) -> Column {
        let local = p - self.corner;
        debug_assert!(local.min_element() >= 0. && local.max_element() < 4.);
        let index = local.x as usize + 5 * local.y as usize;
        let corners = [0, 5, 1, 6].map(|offset| self.field[index + offset]);
        Column::sample(corners, local.fract())
    }

    fn at(&self, along: f32, front: f32, rise: f32) -> Vec3 {
        let p = self.center + self.front.perp() * along + self.front * front;
        Vec3::new(p.x, self.sample(p).floor + rise, p.y)
    }

    pub(super) fn draw(
        &self,
        m: &mut landscape::Batch,
        id: NodeId,
        kind: Mineral,
        damage: u8,
        depth: f32,
        zone: biome::Zone,
    ) {
        let noise = |s: u64| land().hash(id.x, id.z, s);
        let rock = Vec3::new(0.255, 0.218, 0.196);
        // Dark scars in the host rock persist after the ore is exhausted.
        for i in 0..7 {
            let x = (i as f32 - 3.) * 0.34;
            let rough = noise(30 + i);
            let base = self.at(x, 0.22 * (rough - 0.5), 0.025);
            landscape::formation(
                m,
                base,
                0.21 + 0.09 * rough,
                0.09 + 0.07 * noise(40 + i),
                rock * 0.68,
                rough,
            );
        }
        if damage >= 3 {
            return;
        }
        let quartz = kind == Mineral::Quartz;
        let height = if quartz { 0.53 } else { 0.34 };
        landscape::formation(m, self.at(0., -0.13, 0.10), 0.66, height, rock, noise(20));
        for (i, x) in [-0.72, 0.72].into_iter().enumerate() {
            landscape::formation(
                m,
                self.at(x, -0.05, 0.07),
                0.42,
                0.24 + 0.11 * noise(55 + i as u64),
                rock * 0.93,
                noise(66 + i as u64),
            );
        }
        if quartz {
            druse(
                m,
                self.at(0., 0., 0.18),
                id,
                depth,
                zone,
                self.clearance,
                damage,
            );
            return;
        }

        // Interlocking courses share the same key and mineral. Neither the
        // shape nor the shading of surviving fragments changes on impact.
        for (tier, (count, spread, y)) in [(14, 0.97, 0.21), (9, 0.63, 0.49), (5, 0.32, 0.75)]
            .into_iter()
            .enumerate()
            .take(3 - damage as usize)
        {
            for j in 0..count {
                let k = 1000 + tier as u64 * 200 + j * 10;
                let a =
                    TAU * ((j as f32 + 0.25 * noise(k)) / count as f32 + noise(85 + tier as u64));
                let (sin, cos) = a.sin_cos();
                let out = spread * (0.85 + noise(k + 1) * 0.23);
                let x = cos * out;
                let z = sin * out * 0.61 + 0.08;
                let r = 0.21 + 0.093 * noise(k + 2);
                let h = (y - 0.09 * x.abs() + 0.074 * noise(k + 3)).min(self.clearance * 0.67);
                let h = if kind == Mineral::Coal { h * 0.73 } else { h };
                let center = self.at(x, z, h);
                let scale = if kind == Mineral::Coal {
                    Vec3::new(1.34, 0.56, 0.98)
                } else {
                    Vec3::new(1.09, 0.82, 0.93)
                };
                let tilt = 0.59 * (noise(k + 4) - 0.5);
                let turn = Quat::from_rotation_y(a + noise(k + 5)) * Quat::from_rotation_z(tilt);
                fragment(m, center, scale * r, turn, kind, noise(k + 6));
            }
        }
        // Smaller fragments at the foot of the same seam.
        for i in 0..11 {
            let k = 2000 + 5 * i;
            let r = 0.043 + 0.075 * noise(k);
            let p = self.at(
                (noise(k + 1) - 0.5) * 2.26,
                0.52 + 0.28 * noise(k + 2),
                r * 0.23,
            );
            fragment(
                m,
                p,
                Vec3::new(1.2, 0.75, 0.86) * r,
                Quat::from_rotation_y(TAU * noise(k + 3)),
                kind,
                noise(k + 4),
            );
        }
    }
}

// Broken cleavage planes with an offset top, a rough lower edge and
// different reflectance for metal, anthracite and oxidised copper.
fn fragment(
    m: &mut landscape::Batch,
    center: Vec3,
    size: Vec3,
    turn: Quat,
    ore: Mineral,
    seed: f32,
) {
    let class = match ore {
        Mineral::Gold | Mineral::Silver => 2.,
        Mineral::Coal => 3.,
        Mineral::Copper => 5.,
        _ => 4.,
    };
    let rgb = tint(ore);
    let phase = seed * TAU;
    let point = |v: Vec3| center + turn * (size * v);
    let ring = |i: usize| {
        let angle = TAU * (i % 5) as f32 / 5.;
        let ray = Vec2::from_angle(angle) * (0.94 + 0.13 * (angle * 3. + phase).cos());
        let high = 0.49 + 0.17 * (angle + phase).sin();
        [
            point(Vec3::new(
                ray.x,
                -0.58 - 0.16 * (angle * 2. + phase).cos(),
                ray.y,
            )),
            point(Vec3::new(0.83 * ray.x + 0.08, high, ray.y * 0.86 - 0.06)),
        ]
    };
    let top = point(Vec3::new(0.17, 0.98, -0.14));
    let bottom = point(Vec3::new(-0.11, -0.98, 0.09));
    let mut left = ring(0);
    for i in 0..5 {
        let right = ring(i + 1);
        let [a, c] = left;
        let [b, d] = right;
        let face = rgb * (0.77 + 0.16 * (phase + 3. * i as f32).cos() + 0.21 * seed);
        for [p, q, t] in [[a, c, b], [b, c, d], [c, top, d], [a, b, bottom]] {
            let n = (q - p).cross(t - p).normalize_or(Vec3::Y);
            for pos in [p, q, t] {
                let exposure = (0.53 + (pos.y - center.y) * 0.42 / size.y).clamp(0., 1.);
                m.mineral_vertex(pos, n, face, class, exposure);
            }
        }
        left = right;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn each_strike_peels_one_layer_of_the_same_mineral() {
        let v = nearby(GroundPoint { x: 0, z: 0 }).unwrap().layer(2);
        let (id, _) = v.seams().next().unwrap();
        let c = direct::Control {
            cave: Some(v),
            origin: planet::origin(id.position()),
            ..default()
        };
        let bed = Bed::new(&c, v, id);
        for along in [-1.13, -0.35, 0., 0.44, 1.13] {
            for front in [-0.58, 0., 0.8] {
                let p = bed.at(along, front, 0.);
                assert!((p.y - c.cavern(v, p.x, p.z).0).abs() < 0.001);
            }
        }
        let zone = planet::site(v.mouth.x, v.mouth.y).zone();
        use Mineral::*;
        for (ore, class) in [
            (Iron, 4),
            (Copper, 5),
            (Silver, 2),
            (Gold, 2),
            (Coal, 3),
            (Quartz, 1),
        ] {
            let draw = |damage| {
                let mut m = landscape::Batch::default();
                bed.draw(&mut m, id, ore, damage, 58., zone);
                let mesh = m.mesh();
                let Some(VertexAttributeValues::Float32x3(p)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!()
                };
                assert!(p.iter().all(|&xyz| Vec3::from(xyz).is_finite()));
                let Some(VertexAttributeValues::Float32x3(n)) =
                    mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
                else {
                    panic!()
                };
                assert!(n.iter().all(|&xyz| Vec3::from(xyz).is_normalized()));
                let Some(VertexAttributeValues::Float32x2(uv)) =
                    mesh.attribute(Mesh::ATTRIBUTE_UV_0)
                else {
                    panic!("missing rock class")
                };
                assert_eq!(p.len(), uv.len());
                p.iter()
                    .zip(uv)
                    .filter(|(_, st)| st[0] > 0.)
                    .map(|(&xyz, st)| {
                        assert_eq!(st[0] as i32, class);
                        xyz
                    })
                    .collect::<Vec<_>>()
            };
            let [whole, first, second, spent] = [0, 1, 2, 3].map(draw);
            assert!(whole.len() > first.len() && first.len() > second.len() && !second.is_empty());
            assert!(spent.is_empty());
            assert_eq!(whole, draw(0));
            // Survivors retain their shape and do not reshuffle.
            let mut before = whole.iter();
            assert!(first.iter().all(|p| before.any(|q| q == p)));
            let mut before = first.iter();
            assert!(second.iter().all(|p| before.any(|q| q == p)));
        }
    }
}
