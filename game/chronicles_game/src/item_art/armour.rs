//! What can be worn, as a small solid each: one trunk with another surface
//! for every kind of armour, what goes on the head, and the four swords.
use super::*;
use crate::gear::Arm;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Tunic,
    Cloak,
    Mail,
    Quilt,
    Studs,
    Scale,
    Lamellar,
    Linen,
    Hide,
    Bone,
    Bands,
    Cuirass,
    Harness,
    Cap,
    Coif,
    Kettle,
    Helm,
    Crown,
    Sword(Arm),
}

impl Look {
    #[cfg(test)]
    pub const ALL: [Self; 22] = [
        Self::Tunic,
        Self::Cloak,
        Self::Mail,
        Self::Quilt,
        Self::Studs,
        Self::Scale,
        Self::Lamellar,
        Self::Linen,
        Self::Hide,
        Self::Bone,
        Self::Bands,
        Self::Cuirass,
        Self::Harness,
        Self::Cap,
        Self::Coif,
        Self::Kettle,
        Self::Helm,
        Self::Crown,
        Self::Sword(Arm::Common),
        Self::Sword(Arm::Great),
        Self::Sword(Arm::Bent),
        Self::Sword(Arm::Short),
    ];

    fn head(self) -> bool {
        matches!(
            self,
            Self::Cap | Self::Coif | Self::Kettle | Self::Helm | Self::Crown
        )
    }
}

fn smooth(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0., 1.);
    b + (a - b) * h - k * h * (1. - h)
}

/// Shoulders, chest and waist, open at the neck. `flare` widens it below the
/// waist, `sleeve` is how far the arms are covered.
fn trunk(p: Vec3, flare: f32, sleeve: f32) -> f32 {
    let up = ((p.y + 0.16) / 0.50).clamp(0., 1.);
    let down = ((-0.16 - p.y) / 0.50).clamp(0., 1.);
    let wide = 0.34 + 0.10 * up * (2. - up) * 0.9 + flare * down;
    let deep = 0.62 * wide;
    let round = (Vec2::new(p.x / wide, p.z / deep).length() - 1.) * deep * 0.9;
    let slope = p.y - 0.60 + 0.42 * p.x.abs();
    let mut d = round.max(slope * 0.9).max(-0.66 - p.y);
    if sleeve > 0. {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let from = Vec3::new(0.34, 0.33, 0.);
        let to = from + Vec3::new(0.40, -0.42, 0.) * sleeve;
        d = smooth(d, capsule(q, from, to, 0.150, 0.118), 0.06);
    }
    let neck = egg(p - Vec3::new(0., 0.60, 0.05), Vec3::new(0.155, 0.17, 0.20));
    d.max(-neck)
}

/// Rows of leaves, each half a step on from the one above: across and down.
fn leaves(p: Vec3, high: f32, wide: f32) -> (f32, f32) {
    let row = p.y * high;
    let round = p.x.atan2(p.z.abs() + 0.12) * wide;
    let half = 0.5 * row.floor().rem_euclid(2.);
    (
        ((round + half).rem_euclid(1.) - 0.5) * 2.,
        row.rem_euclid(1.),
    )
}

fn cloth(at: Vec3, tint: Vec3) -> Stuff {
    let weave = 0.90 + 0.14 * grain(at * 11.);
    Stuff::Plain {
        color: tint * weave,
        shine: 0.04,
    }
}

fn metal(at: Vec3, age: Age, bright: f32) -> Stuff {
    if age == Age::Classical {
        let g = 0.62 + 0.10 * grain(at * 12.) + 0.42 * bright;
        Stuff::Plain {
            color: Vec3::new(0.80, 0.55, 0.26) * g,
            shine: 0.8,
        }
    } else {
        iron(at, bright)
    }
}

fn body(look: Look, age: Age, p: Vec3) -> Hit {
    let hide = |k: f32| Vec3::new(0.40, 0.255, 0.150) * k;
    let dark = |s: Stuff, k: f32| {
        let (color, shine) = s.look();
        Stuff::Plain {
            color: color * k,
            shine,
        }
    };
    match look {
        Look::Tunic => {
            let d = trunk(p, 0.16, 1.);
            let folds = 0.012 * (p.x * 30. + 3. * p.y).sin() * ((-p.y) / 0.5).clamp(0., 1.);
            let belt = (p.y + 0.17).abs() < 0.045;
            let tint = if age == Age::Stone {
                Vec3::new(0.52, 0.37, 0.23)
            } else {
                Vec3::new(0.30, 0.40, 0.52)
            };
            let made = if belt {
                cloth(p, hide(0.8))
            } else {
                cloth(p, tint)
            };
            ((d + folds - if belt { 0.02 } else { 0. }) * 0.8, made)
        }
        Look::Mail => {
            let d = trunk(p, 0.10, 0.75);
            let (across, down) = leaves(p, 17., 7.);
            let ring = Vec2::new(across * 0.8, (down - 0.5) * 2.).length();
            let hole = (1. - ((ring - 0.72).abs() / 0.34)).clamp(0., 1.);
            (
                (d + 0.012 * (1. - hole)) * 0.72,
                dark(iron(p, 0.25), 0.36 + 0.78 * hole),
            )
        }
        Look::Quilt => {
            let d = trunk(p, 0.13, 1.);
            let seam = (p.x * 30.).sin().abs().powf(0.45);
            let shut = ((p.x.abs() - 0.008) / 0.02).clamp(0., 1.);
            (
                (d - 0.028 * seam) * 0.62,
                dark(
                    cloth(p, Vec3::new(0.72, 0.63, 0.46)),
                    (0.5 + 0.55 * seam) * (0.55 + 0.45 * shut),
                ),
            )
        }
        Look::Studs => {
            let d = trunk(p, 0.05, 0.);
            let (across, down) = leaves(p, 8., 4.2);
            let r = Vec2::new(across, (down - 0.5) * 2.).length();
            let nail = (1. - r / 0.36).clamp(0., 1.);
            let made = if nail > 0.05 {
                metal(p, Age::Classical, 0.5)
            } else {
                cloth(p, Vec3::new(0.38, 0.10, 0.085))
            };
            ((d - 0.028 * nail.sqrt()) * 0.7, made)
        }
        Look::Scale | Look::Lamellar => {
            let scale = look == Look::Scale;
            let d = trunk(p, 0.09, if scale { 0.35 } else { 0. });
            let (across, down) = if scale {
                leaves(p, 9., 5.)
            } else {
                leaves(p, 5.4, 6.4)
            };
            let round = if scale { 0.42 * across * across } else { 0. };
            let t = (down - round).rem_euclid(1.);
            let side = ((1. - across.abs()) / 0.14).clamp(0., 1.);
            let gap = (t / 0.13).clamp(0., 1.).min(0.35 + 0.65 * side);
            let laced = !scale && (down - 0.72).abs() < 0.07;
            let made = if laced {
                cloth(p, Vec3::new(0.55, 0.13, 0.09))
            } else {
                dark(metal(p, age, 0.5 * (1. - t)), 0.30 + 0.78 * gap)
            };
            ((d - 0.030 * (1. - t) * gap) * 0.62, made)
        }
        Look::Linen => {
            let d = trunk(p, 0.03, 0.);
            let flaps = p.y < -0.34;
            let slit = flaps && (p.x.atan2(p.z.abs() + 0.1) * 9.).sin().abs() < 0.22;
            let band = (p.y - 0.06).abs() < 0.035 || (p.y + 0.34).abs() < 0.03;
            let tint = if band {
                Vec3::new(0.62, 0.15, 0.10)
            } else {
                Vec3::new(0.86, 0.82, 0.70)
            };
            (
                (d + if slit { 0.03 } else { 0. }) * 0.7,
                dark(cloth(p, tint), if slit { 0.45 } else { 1. }),
            )
        }
        Look::Hide | Look::Bone => {
            let d = trunk(p, 0.07, 0.) + 0.03 * (grain(p * 4.) - 0.5);
            // The fur that is left at the edges.
            let edge = ((-0.52 - p.y) / 0.10).max((p.y - 0.30) / 0.16);
            let fur = edge.clamp(0., 1.) * (0.4 + 0.6 * noise(p * 26.));
            let skin = (
                (d - 0.035 * fur) * 0.62,
                cloth(p, hide(1. - 0.35 * edge.clamp(0., 1.))),
            );
            if look == Look::Hide {
                return skin;
            }
            let q = Vec3::new(p.x.abs(), p.y + 0.22 * p.x.abs(), p.z);
            let k = ((q.y - 0.02) / 0.115).round().clamp(-2., 2.);
            let at = Vec3::new(0., 0.02 + 0.115 * k, 0.285);
            let ribs = capsule(
                q,
                at + Vec3::X * 0.045,
                at + Vec3::new(0.27, 0., -0.075),
                0.040,
                0.026,
            );
            near(skin, (ribs, stone(p, Vec3::new(0.86, 0.80, 0.66))))
        }
        Look::Bands => {
            let d = trunk(p, 0.02, 0.30);
            let t = (p.y * 7.4).rem_euclid(1.);
            let shut = ((p.x.abs() - 0.006) / 0.016).clamp(0., 1.);
            let gap = (t / 0.12).clamp(0., 1.).min(shut);
            let hook = (p.x.abs() - 0.075).abs() < 0.026 && (t - 0.5).abs() < 0.22 && p.z > 0.;
            let made = if hook {
                metal(p, Age::Classical, 0.6)
            } else {
                dark(iron(p, 0.55 * (1. - t)), 0.28 + 0.78 * gap)
            };
            (
                (d - 0.032 * (1. - t) - if hook { 0.02 } else { 0. }) * 0.6,
                made,
            )
        }
        Look::Cuirass | Look::Harness => {
            let mut d = trunk(p, 0.02, 0.);
            // Drawn out along the middle, or cast as a chest.
            let front = (p.z / 0.2).clamp(0., 1.);
            if age == Age::Classical {
                for (at, r) in [
                    (Vec3::new(0.15, 0.17, 0.235), Vec3::new(0.17, 0.12, 0.07)),
                    (Vec3::new(0.07, -0.08, 0.215), Vec3::new(0.07, 0.07, 0.04)),
                    (Vec3::new(0.07, -0.24, 0.215), Vec3::new(0.07, 0.07, 0.04)),
                ] {
                    let q = Vec3::new(p.x.abs(), p.y, p.z);
                    d = smooth(d, egg(q - at, r), 0.05);
                }
            } else {
                d -= 0.05 * front * (1. - (p.x.abs() / 0.24)).clamp(0., 1.);
            }
            let line = ((p.y + 0.36).abs() - 0.012) / 0.02;
            let made = dark(metal(p, age, 0.42), 0.5 + 0.5 * line.clamp(0., 1.));
            let plate = (d * 0.75, made);
            if look == Look::Cuirass {
                return plate;
            }
            let q = Vec3::new(p.x.abs(), p.y, p.z);
            let t = (q.y * 9.).rem_euclid(1.);
            let shell = egg(q - Vec3::new(0.46, 0.27, 0.), Vec3::new(0.21, 0.21, 0.24));
            let arm = capsule(
                q,
                Vec3::new(0.56, 0.08, 0.),
                Vec3::new(0.68, -0.34, 0.03),
                0.105,
                0.085,
            );
            let cop = egg(
                q - Vec3::new(0.61, -0.10, 0.01),
                Vec3::new(0.125, 0.09, 0.13),
            );
            let made = dark(metal(p, age, 0.35), 0.45 + 0.6 * (t / 0.16).clamp(0., 1.));
            near(
                plate,
                ((shell - 0.02 * (1. - t)).min(arm).min(cop) * 0.7, made),
            )
        }
        _ => {
            // A cloak that hangs from the shoulders, open in front.
            let t = ((0.62 - p.y) / 1.3).clamp(0., 1.);
            let wide = 0.20 + 0.42 * t.powf(0.7);
            let a = p.x.atan2(p.z);
            let folds = 0.035 * t * (a * 9.).sin();
            let r = Vec2::new(p.x, p.z * 1.45).length();
            let shell = (r - wide - folds).abs() - 0.022;
            let open = 0.09 + 0.24 * t - a.abs();
            let d = shell
                .max((p.y - 0.62).max(-0.68 - p.y))
                .max(open * r.max(0.05));
            let pin = egg(
                p - Vec3::new(0., 0.55, 0.20),
                Vec3::new(0.055, 0.055, 0.035),
            );
            let lined = r < wide + folds;
            let tint = Vec3::new(0.46, 0.13, 0.12) * if lined { 0.55 } else { 1. };
            near(
                (d * 0.5, cloth(p, tint)),
                (pin, metal(p, Age::Classical, 0.7)),
            )
        }
    }
}

fn head(look: Look, age: Age, p: Vec3) -> Hit {
    // A bowl over a head that is not there.
    let bowl = |p: Vec3, r: Vec3, low: f32| {
        let d = egg(p, r);
        d.max(-(d + 0.05)).max(low - p.y)
    };
    let r = Vec3::new(0.46, 0.52, 0.52);
    match look {
        Look::Cap => {
            let d = bowl(p + Vec3::Y * 0.10, r * 0.98, -0.12);
            let brim = torus(p + Vec3::Y * 0.22, 0.47, 0.085);
            let fur = 0.03 * noise(p * 24.);
            let tint = Vec3::new(0.43, 0.30, 0.19);
            near(
                (d * 0.7, cloth(p, tint)),
                ((brim - fur) * 0.7, cloth(p, tint * (0.6 + 12. * fur))),
            )
        }
        Look::Coif => {
            let up = bowl(p - Vec3::Y * 0.12, r * 0.98, -0.40);
            let neck = {
                let t = ((-0.10 - p.y) / 0.45).clamp(0., 1.);
                let q = Vec2::new(p.x, p.z).length() - 0.40 - 0.24 * t * t;
                (q.abs() - 0.03).max(p.y + 0.10).max(-0.58 - p.y)
            };
            let face = egg(p - Vec3::new(0., 0.02, 0.46), Vec3::new(0.25, 0.33, 0.42));
            let (across, down) = leaves(p, 15., 7.);
            let ring = Vec2::new(across * 0.8, (down - 0.5) * 2.).length();
            let hole = (1. - ((ring - 0.72).abs() / 0.34)).clamp(0., 1.);
            let (color, shine) = iron(p, 0.25).look();
            let color = color * (0.36 + 0.78 * hole);
            (up.min(neck).max(-face) * 0.6, Stuff::Plain { color, shine })
        }
        Look::Kettle => {
            let d = bowl(p + Vec3::Y * 0.06, r * 0.96, -0.10);
            let out = Vec2::new(p.x, p.z).length();
            let brim = ((p.y + 0.14 + 0.32 * (out - 0.45)).abs() - 0.018)
                .max(out - 0.76)
                .max(0.42 - out);
            let ridge = (p.x.abs() - 0.02).max(egg(p + Vec3::Y * 0.06, r * 1.01));
            (
                d.min(brim).min(ridge) * 0.7,
                metal(p, age, 0.30 + 0.4 * (out - 0.5).max(0.)),
            )
        }
        Look::Helm => {
            let d = bowl(p - Vec3::Y * 0.06, r, -0.52);
            let cheeks = egg(p - Vec3::new(0., -0.22, 0.52), Vec3::new(0.27, 0.36, 0.40));
            let nose = cuboid(
                p - Vec3::new(0., -0.06, 0.50),
                Vec3::new(0.045, 0.22, 0.05),
                0.02,
            );
            let brow = torus(
                Quat::from_rotation_x(0.10) * (p - Vec3::Y * 0.10),
                0.485,
                0.035,
            );
            let shell = d.max(-cheeks).min(nose).min(brow) * 0.7;
            let shell = (shell, metal(p, age, 0.38));
            if age == Age::Classical {
                // A comb of dyed horsehair.
                let q = Vec2::new(p.y - 0.10, p.z);
                let comb = (q.length() - 0.74).max(0.50 - q.length()).max(-0.04 - p.y);
                let comb = comb.max(p.x.abs() - 0.045);
                let hair = Vec3::new(0.62, 0.10, 0.07) * (0.7 + 0.5 * noise(p * 22.));
                return near(shell, (comb * 0.7, cloth(p, hair)));
            }
            shell
        }
        _ => {
            let out = Vec2::new(p.x, p.z).length();
            let a = p.x.atan2(p.z);
            let peak = 0.16 + 0.22 * (0.5 + 0.5 * (a * 8.).cos()).powi(2);
            let d = ((out - 0.52).abs() - 0.03)
                .max(-0.24 - p.y)
                .max((p.y - peak) * 0.6);
            let k = std::f32::consts::TAU / 8.;
            let own = (a / k).round() * k;
            let gem = Vec3::new(own.sin() * 0.55, -0.10, own.cos() * 0.55);
            near(
                (d * 0.55, stuff(0.86, 0.62, 0.20, 0.9)),
                (
                    egg(p - gem, Vec3::splat(0.055)),
                    stuff(0.55, 0.05, 0.09, 0.9),
                ),
            )
        }
    }
}

pub(super) fn scene(look: Look, age: Age, p: Vec3) -> Hit {
    match look {
        Look::Sword(arm) => {
            // The plain one, drawn out, bent or cut short.
            let y = p.y + 0.52;
            let (long, wide) = match arm {
                Arm::Common => (1., 1.),
                Arm::Great => (1.12, 1.25),
                Arm::Bent => (0.90, 1.),
                Arm::Short => (0.62, 1.15),
            };
            let shift = match arm {
                Arm::Short => -0.24,
                Arm::Great => 0.04,
                _ => 0.,
            };
            let y = y + shift;
            let mut q = p.with_y(p.y + shift);
            let mut swell = wide;
            if y > 0. {
                let t = (y / (1.36 * long)).min(1.);
                q.y = y / long - 0.52;
                if arm == Arm::Bent {
                    q.x -= 0.17 * t * t;
                    swell = 1. + 0.75 * (3. * (t - 0.12).max(0.)).min(1.);
                }
            } else if arm == Arm::Great {
                q.y = y / 1.35 - 0.52;
            }
            if y > 0.02 {
                q.x /= swell;
            }
            let (d, made) = sword(q, age);
            (d * 0.72, made)
        }
        _ if look.head() => head(look, age, p),
        _ => body(look, age, p),
    }
}

pub(super) fn view(look: Look) -> (Quat, f32) {
    let q = |x: f32, y: f32, z: f32| {
        Quat::from_rotation_x(x) * Quat::from_rotation_y(y) * Quat::from_rotation_z(z)
    };
    match look {
        Look::Sword(Arm::Great) => (q(0.10, -0.40, -0.72), 0.98),
        Look::Sword(Arm::Short) => (q(0.10, -0.40, -0.72), 0.70),
        Look::Sword(_) => (q(0.10, -0.40, -0.72), 0.92),
        Look::Kettle => (q(0.30, 0.45, 0.), 0.82),
        Look::Helm => (q(0.12, 0.55, 0.), 0.88),
        Look::Crown => (q(0.38, 0.2, 0.), 0.68),
        _ if look.head() => (q(0.18, 0.50, 0.), 0.76),
        _ => (q(0.12, 0.30, 0.), 0.90),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three ages at once: they are drawn one point at a time.
    #[test]
    fn everything_worn_has_a_picture_of_its_own() {
        std::thread::scope(|all| {
            for age in Age::ALL {
                all.spawn(move || {
                    let mut seen: Vec<Vec<u8>> = Vec::new();
                    for look in Look::ALL {
                        let art = paint(ItemKind::Gear(look), age);
                        let solid = art.chunks(4).filter(|p| p[3] > 200).count();
                        let share = solid as f32 / (SIDE * SIDE) as f32;
                        assert!((0.04..0.85).contains(&share), "{look:?} {age:?}: {share}");
                        let edge = (0..SIDE).any(|k| {
                            [k, (SIDE - 1) * SIDE + k, k * SIDE, k * SIDE + SIDE - 1]
                                .into_iter()
                                .any(|p| art[p * 4 + 3] > 200)
                        });
                        assert!(!edge, "{look:?} {age:?} runs out of the picture");
                        assert!(seen.iter().all(|s| *s != art), "{look:?} {age:?}");
                        if let Ok(dir) = std::env::var("CHRONICLES_ITEM_SHEET") {
                            let name = format!("{dir}/gear-{}-{look:?}.rgba", age as u8);
                            std::fs::write(name, &art).unwrap();
                        }
                        seen.push(art);
                    }
                });
            }
        });
    }
}
