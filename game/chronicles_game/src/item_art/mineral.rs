//! Small signed-distance solids, shared by the pack and the mining prompt.
use super::*;
use chronicles_core::harvest::minerals::Mineral;

pub(super) fn specimen(ore: Mineral, p: Vec3) -> Hit {
    use Mineral::*;
    let tint = crate::cave::tint(ore);
    let base = |at: Vec3, r: Vec3, seed: f32| {
        let q = p - at;
        let d = faceted(q, egg(q, r), seed, r.max_element() * 0.87, 10);
        (d * 0.83, stone(q, Vec3::new(0.236, 0.202, 0.187)))
    };
    match ore {
        Quartz => {
            let mut solid = base(Vec3::new(0., -0.37, 0.), Vec3::new(0.58, 0.24, 0.41), 3.3);
            for (x, z, lean, r, h) in [
                (-0.26, -0.03, 0.48, 0.142, 0.82),
                (0.03, -0.03, -0.14, 0.2, 1.08),
                (0.21, 0.09, -0.62, 0.128, 0.75),
                (-0.09, 0.22, 0.21, 0.126, 0.64),
            ] {
                let q = Quat::from_rotation_z(-lean) * (p - Vec3::new(x, -0.4, z));
                let hex = (q.x.abs() * 0.866 + 0.5 * q.z.abs()).max(q.z.abs());
                let d = (hex - r).max(-q.y).max((q.y + hex * 1.23 - h) * 0.62);
                let blend = (q.y / h).clamp(0., 1.);
                let color = Vec3::new(0.25, 0.145, 0.56).lerp(Vec3::new(0.74, 0.94, 1.), blend);
                solid = near(solid, (d, Stuff::Plain { color, shine: 0.91 }));
            }
            solid
        }
        Gold => {
            let mut solid = base(
                Vec3::new(-0.05, -0.1, -0.12),
                Vec3::new(0.64, 0.44, 0.39),
                1.9,
            );
            for (x, y, z, r) in [
                (-0.38, 0.02, 0.13, 0.24),
                (-0.15, 0.22, 0.09, 0.28),
                (0.04, 0.08, 0.27, 0.23),
                (0.32, 0.16, 0.04, 0.24),
                (0.39, -0.13, 0.23, 0.18),
                (-0.31, -0.19, 0.33, 0.112),
            ] {
                let q = p - Vec3::new(x, y, z);
                let jagged = q * Vec3::new(0.88, 1.24, 1.1);
                let d = faceted(jagged, jagged.length() - r, x * 8., r * 0.78, 9) * 0.77;
                solid = near(solid, (d, stuff(1., 0.565, 0.046, 0.93)));
            }
            solid
        }
        Coal => {
            let mut solid = (10., stone(p, tint));
            for k in 0..4 {
                let i = k as f32;
                let q = Quat::from_rotation_y(0.37 * i)
                    * Quat::from_rotation_z(-0.18)
                    * (p - Vec3::new(0.06 * (2. * i).sin(), 0.205 * i - 0.31, 0.));
                let d = cuboid(q, Vec3::new(0.49 - 0.036 * i, 0.123, 0.345), 0.041)
                    .max(q.x.abs() * 0.78 + q.z.abs() * 0.58 - 0.46 + i * 0.021);
                let d = d.max(q.x.abs() * 0.73 + q.y * 0.32 - q.z * 0.47 - 0.368 + 0.022 * i);
                solid = near(solid, (d, stuff(0.037, 0.048, 0.069, 0.54)));
            }
            solid
        }
        Silver => {
            let mut solid = base(
                Vec3::new(-0.1, -0.21, 0.),
                Vec3::new(0.55, 0.36, 0.46),
                0.77,
            );
            for (x, y, z, r, angle) in [
                (-0.25, 0.12, 0.06, 0.286, 0.19),
                (0.23, 0.22, -0.04, 0.254, -0.41),
                (0.25, -0.14, 0.16, 0.24, 0.22),
                (-0.02, 0.02, 0.3, 0.16, 0.52),
            ] {
                let q = Quat::from_rotation_z(angle)
                    * Quat::from_rotation_y(angle + 0.52)
                    * (p - Vec3::new(x, y, z));
                let d = cuboid(q, Vec3::splat(r), 0.027);
                solid = near(solid, (d, iron(q, 0.84)));
            }
            solid
        }
        Copper | Iron => {
            let copper = ore == Copper;
            let shift = if copper { 0.32 } else { -0.22 };
            let q = Quat::from_rotation_z(shift) * p;
            let r = if copper {
                Vec3::new(0.49, 0.67, 0.445)
            } else {
                Vec3::new(0.7, 0.455, 0.51)
            };
            let d = faceted(q, egg(q, r), shift, 0.486, 12)
                .max(q.z * 0.74 - q.x * 0.57 + q.y * 0.35 - 0.365);
            let chip = if copper {
                Vec3::new(-0.26, -0.24, 0.23)
            } else {
                Vec3::new(0.37, 0.14, 0.22)
            };
            let lump = faceted(q - chip, (q - chip).length() - 0.287, 2.17, 0.246, 8);
            let cut = faceted(q + chip, (q + chip).length() - 0.315, 0.37, 0.277, 7);
            let seam = 0.019 * (q.x * 24. + q.z * 19.).sin() * (q.y * 14. - q.z * 9.).cos();
            (
                (d.min(lump).min(cut) + seam) * 0.63,
                Stuff::Vein { at: q, copper },
            )
        }
    }
}
