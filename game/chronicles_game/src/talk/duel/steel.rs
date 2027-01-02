//! The swords themselves, at the hip, in the hand, and on the ground beside
//! whoever has fallen; and the sparks where two of them meet.
//!
//! What a sword looks like is a matter of the age: teeth of flint along a
//! wooden blade, the short broad one of the ancients, and the long one with a
//! cross.
use super::*;
use bevy::render::mesh::Indices;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::render::view::RenderLayers;
use crate::gear::Arm;
use chronicles_mind::era::Age;
use std::f32::consts::TAU;

const SPARKS: usize = 14;

/// One piece after another, laid out along y with the edges toward z.
#[derive(Default)]
struct Forge {
    at: Vec<[f32; 3]>,
    tint: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Forge {
    /// Rings of points `(x, z)`, one above the other, closed at both ends.
    fn loft(&mut self, rings: &[(f32, Vec<Vec2>)], tint: Vec3) {
        let first = self.at.len() as u32;
        let n = rings[0].1.len() as u32;
        for (y, ring) in rings {
            self.at.extend(ring.iter().map(|p| [p.x, *y, p.y]));
            let c = [tint.x, tint.y, tint.z, 1.];
            self.tint.extend(ring.iter().map(|_| c));
        }
        for r in 0..rings.len() as u32 - 1 {
            for k in 0..n {
                let (a, b) = (first + r * n + k, first + r * n + (k + 1) % n);
                self.index.extend([a, a + n, b, b, a + n, b + n]);
            }
        }
        let top = first + (rings.len() as u32 - 1) * n;
        for k in 1..n - 1 {
            self.index.extend([first, first + k, first + k + 1]);
            self.index.extend([top, top + k + 1, top + k]);
        }
    }

    /// Something round, `x` and `z` thick at each height.
    fn turned(&mut self, rings: &[[f32; 3]], tint: Vec3) {
        let rings: Vec<_> = rings
            .iter()
            .map(|&[y, x, z]| {
                let ring = (0..10).map(|k| {
                    let a = TAU * k as f32 / 10.;
                    Vec2::new(x * a.cos(), -z * a.sin())
                });
                (y, ring.collect())
            })
            .collect();
        self.loft(&rings, tint);
    }

    /// A blade between two heights: `wide` and `thick` at 0 to 1 of it.
    fn blade(&mut self, [low, high]: [f32; 2], shape: impl Fn(f32) -> [f32; 2], tint: Vec3) {
        let rings: Vec<_> = (0..=14)
            .map(|i| {
                let t = i as f32 / 14.;
                let [w, d] = shape(t);
                // Flat in the middle, with a bevel to each edge.
                let ring = vec![
                    Vec2::new(d, 0.42 * w),
                    Vec2::new(d, -0.42 * w),
                    Vec2::new(0., -w),
                    Vec2::new(-d, -0.42 * w),
                    Vec2::new(-d, 0.42 * w),
                    Vec2::new(0., w),
                ];
                (low + (high - low) * t, ring)
            })
            .collect();
        self.loft(&rings, tint);
    }

    /// Turns a plain sword into another one of its age: only what is beyond
    /// the hilt, and of the grip its length.
    fn like(mut self, arm: Arm, top: f32) -> Self {
        for p in &mut self.at {
            let [_, y, z] = *p;
            if y > HILT {
                let t = (y - HILT) / (top - HILT);
                let (long, wide) = match arm {
                    Arm::Common => (1., 1.),
                    Arm::Great => (1.20, 1.16),
                    // Heaviest before the point.
                    Arm::Bent => (0.92, 1.05 + 0.75 * (3. * (t - 0.12).max(0.)).min(1.)),
                    Arm::Short => (0.60, 1.12 - 0.25 * t),
                };
                let bent = if arm == Arm::Bent { 0.050 * t * t } else { 0. };
                *p = [p[0], HILT + (y - HILT) * long, z * wide + bent];
            } else if arm == Arm::Great && y < 0.04 {
                // Room for the other hand.
                *p = [p[0], 0.04 + (y - 0.04) * 1.55, z];
            }
        }
        self
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tint)
            .with_inserted_indices(Indices::U32(self.index));
        mesh.duplicate_vertices();
        mesh.compute_flat_normals();
        mesh
    }
}

/// Where the blade begins, above the fist.
const HILT: f32 = 0.085;

/// How long the blade of an age is, from the fist to the point.
pub(super) fn long(age: Age) -> f32 {
    match age {
        Age::Stone => 0.70,
        Age::Classical => 0.68,
        Age::Medieval => 0.86,
    }
}

/// How wide and thick a blade is on the way to its point.
fn shape(age: Age, t: f32) -> [f32; 2] {
    let point = |from: f32| (1. - ((t - from) / (1. - from)).max(0.).powi(2)).max(0.02);
    match age {
        Age::Stone => [0.026 * point(0.93) + 0.004, 0.0095],
        // Narrow above the hilt and broad before the point.
        Age::Classical => [
            (0.024 + 0.006 * (TAU * (t - 0.30)).sin()) * point(0.72),
            0.0046 * (1. - 0.4 * t),
        ],
        Age::Medieval => [(0.026 - 0.010 * t) * point(0.86), 0.0044 * (1. - 0.45 * t)],
    }
}

/// The blade and all else of metal, then what is of wood, leather and stone.
fn sword(age: Age, arm: Arm) -> [Mesh; 2] {
    let (mut metal, mut wood) = (Forge::default(), Forge::default());
    let v = Vec3::new;
    let top = long(age);
    match age {
        Age::Stone => {
            wood.turned(
                &[
                    [-0.115, 0.013, 0.016],
                    [-0.10, 0.018, 0.022],
                    [-0.05, 0.014, 0.018],
                    [0.05, 0.014, 0.018],
                    [0.075, 0.012, 0.024],
                ],
                v(0.17, 0.095, 0.045),
            );
            wood.blade([0.07, top], |t| shape(age, t), v(0.24, 0.14, 0.07));
            // Sinew round the grip.
            for k in 0..6 {
                let y = -0.045 + 0.016 * k as f32;
                let r = [0.0165, 0.0205];
                wood.turned(
                    &[[y, r[0], r[1]], [y + 0.008, r[0], r[1]]],
                    v(0.42, 0.34, 0.22),
                );
            }
            // Flakes of flint, no two alike, set into both edges.
            for k in 0..9_i32 {
                for side in [-1., 1.] {
                    let own = |a: u64| unit(k as u64 * 2 + (side > 0.) as u64, 0xF117, a);
                    let y = 0.13 + 0.060 * k as f32;
                    let high = 0.052 + 0.010 * own(1);
                    let far = 0.040 + 0.010 * own(2);
                    let grey = 0.10 + 0.12 * own(3);
                    let ring = |z: f32, x: f32| {
                        let w = 0.018 * side;
                        let (a, b) = (Vec2::new(x, w), Vec2::new(-x, w));
                        let tip = Vec2::new(0., side * z);
                        if side > 0. {
                            vec![b, a, tip]
                        } else {
                            vec![a, b, tip]
                        }
                    };
                    let rings = [
                        (y, ring(0.024, 0.002)),
                        (y + 0.45 * high, ring(far, 0.0055)),
                        (y + high, ring(0.024, 0.002)),
                    ];
                    wood.loft(&rings, v(grey, grey, grey * 1.08));
                }
            }
        }
        Age::Classical => {
            metal.blade([0.075, top], |t| shape(age, t), v(0.60, 0.60, 0.58));
            let bone = v(0.62, 0.54, 0.40);
            wood.turned(
                &[
                    [-0.112, 0.012, 0.014],
                    [-0.100, 0.024, 0.026],
                    [-0.082, 0.026, 0.028],
                    [-0.066, 0.014, 0.017],
                ],
                v(0.20, 0.10, 0.05),
            );
            // Grooves for the fingers.
            let grip: Vec<_> = (0..=12)
                .map(|k| {
                    let y = -0.066 + 0.0095 * k as f32;
                    let r = 0.0135 + 0.0022 * (k as f32 * 1.57).sin().abs();
                    [y, r, r + 0.004]
                })
                .collect();
            wood.turned(&grip, bone);
            wood.turned(
                &[
                    [0.048, 0.016, 0.036],
                    [0.062, 0.020, 0.044],
                    [0.076, 0.014, 0.040],
                ],
                v(0.20, 0.10, 0.05),
            );
        }
        Age::Medieval => {
            metal.blade([0.070, top], |t| shape(age, t), v(0.64, 0.66, 0.69));
            let iron = v(0.40, 0.40, 0.42);
            // The cross, a little thicker at its ends.
            let bar = |z: f32| if z.abs() > 0.085 { 0.0085 } else { 0.0065 };
            let rings: Vec<_> = [-0.105, -0.095, -0.03, 0., 0.03, 0.095, 0.105]
                .into_iter()
                .map(|z| {
                    let r = bar(z);
                    (
                        z,
                        vec![
                            Vec2::new(-r, -r),
                            Vec2::new(-r, r),
                            Vec2::new(r, r),
                            Vec2::new(r, -r),
                        ],
                    )
                })
                .collect();
            let from = metal.at.len();
            metal.loft(&rings, iron);
            for p in &mut metal.at[from..] {
                // Laid down from upright to along the edges.
                *p = [p[0], 0.062 + p[2], -p[1]];
            }
            // A wheel to hold the balance.
            let from = metal.at.len();
            metal.turned(
                &[
                    [-0.014, 0.012, 0.012],
                    [-0.009, 0.025, 0.025],
                    [0.009, 0.025, 0.025],
                    [0.014, 0.012, 0.012],
                ],
                iron * 0.95,
            );
            for p in &mut metal.at[from..] {
                *p = [p[1], -0.092 - p[0], p[2]];
            }
            let grip: Vec<_> = (0..=14)
                .map(|k| {
                    let y = -0.068 + 0.0088 * k as f32;
                    let r = 0.0125 + 0.0012 * f32::from(k % 2 == 0);
                    [y, r, r + 0.004]
                })
                .collect();
            wood.turned(&grip, v(0.13, 0.055, 0.035));
        }
    }
    [metal, wood].map(|f| f.like(arm, top).mesh())
}

/// What it is carried in, open at the top.
fn sheath(age: Age, arm: Arm) -> Mesh {
    let mut f = Forge::default();
    let v = Vec3::new;
    let top = long(age);
    let hide = match age {
        Age::Stone => v(0.30, 0.20, 0.12),
        Age::Classical => v(0.26, 0.07, 0.045),
        Age::Medieval => v(0.105, 0.062, 0.042),
    };
    let more = if age == Age::Stone { 0.018 } else { 0.006 };
    let around = move |t: f32| {
        let [w, d] = shape(age, t.min(0.80));
        [w + more, d + 0.0045]
    };
    f.blade([0.084, top + 0.02], around, hide);
    let trim = if age == Age::Stone {
        v(0.42, 0.34, 0.22)
    } else {
        v(0.42, 0.31, 0.14)
    };
    for (low, high) in [(0.082, 0.112), (0.235, 0.255), (top - 0.045, top + 0.026)] {
        let of = |y: f32| (y - 0.084) / (top + 0.02 - 0.084);
        let band = move |t: f32| {
            let [w, d] = around(of(low + (high - low) * t).max(0.));
            [w + 0.0022, d + 0.0022]
        };
        f.blade([low, high], band, trim);
    }
    f.like(arm, top).mesh()
}

/// What everything here is made of, for one age.
pub(crate) struct Art {
    age: Age,
    /// By [`Arm`]: the blade and the hilt, and what they are carried in.
    swords: Vec<([Handle<Mesh>; 2], Handle<Mesh>)>,
    metal: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    spark: (Handle<Mesh>, Handle<StandardMaterial>),
}

/// The sword of somebody.
pub(crate) struct Worn {
    arm: Arm,
    sword: Entity,
    sheath: Entity,
    /// Where it was let go, how it comes to lie, and since when.
    falls: Option<(Transform, Transform, f32)>,
}

#[derive(Component, Clone)]
pub(crate) struct Piece;

#[derive(Component)]
pub(crate) struct Spark(usize);

/// Everybody who has a sword has it with them.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn carry(
    mut commands: Commands,
    duel: Res<Duel>,
    folk: Option<Res<folk::Folk>>,
    ailing: Res<ailing::Ailing>,
    control: Option<Res<direct::Control>>,
    (player, session): (Res<market::Player>, Option<Res<SimulationSession>>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut pieces: Query<(&mut Transform, &mut Visibility), (With<Piece>, Without<Spark>)>,
    mut sparks: Query<(&Spark, &mut Transform, &mut Visibility), Without<Piece>>,
    time: Res<Time>,
    mut art: Local<Option<Art>>,
    mut worn: Local<BTreeMap<usize, Worn>>,
) {
    let (Some(folk), Some(control)) = (folk, control) else {
        return;
    };
    let me = player.index;
    let mine = session.is_some_and(|s| super::owns(&folk, &s.0, me, me));
    let board = &folk.society.board;
    if board.outlaws.is_empty()
        && folk.society.army.is_empty()
        && folk.company.is_empty()
        && duel.fencers.is_empty()
        && worn.is_empty()
        && !mine
    {
        return;
    }
    let known = |i: usize| folk.gear.sword(&direct::actor(i));
    // Nobody leaves a captive their sword.
    let bound = |i: usize| {
        let person = folk.society.get(folk.mind(i));
        person.is_some_and(|p| p.bondage.is_some())
    };
    let armed = |i: usize| {
        if i == me {
            mine || duel.stage != Stage::Peace
                || duel.fencers.contains_key(&i)
        } else {
            // The volunteer carries a service blade while assigned. Never add
            // it to the inventory, where changing roles could mint swords.
            i < roster::len()
                && (folk.follower(i).is_some_and(chronicles_sim::company::Role::armed) || known(i).map_or_else(
                    || {
                        folk.society.outlaw(folk.mind(i))
                            || folk.society.serves(folk.mind(i)).is_some()
                    },
                    |s| s.is_some(),
                ))
        }
    };
    let has = |i: usize| armed(i) && !bound(i);
    let makes = |i: usize| known(i).flatten().unwrap_or_default();
    let age = skin::age();
    if art.as_ref().is_none_or(|a| a.age != age) {
        for (_, w) in std::mem::take(&mut *worn) {
            commands.entity(w.sword).despawn();
            commands.entity(w.sheath).despawn();
        }
        *art = Some(Art {
            age,
            swords: Arm::ALL
                .iter()
                .map(|&arm| {
                    let blade = sword(age, arm).map(|m| meshes.add(m));
                    (blade, meshes.add(sheath(age, arm)))
                })
                .collect(),
            metal: materials.add(StandardMaterial {
                metallic: 0.95,
                perceptual_roughness: 0.24,
                ..default()
            }),
            wood: materials.add(StandardMaterial {
                perceptual_roughness: 0.68,
                reflectance: 0.35,
                ..default()
            }),
            spark: (
                meshes.add(Cuboid::new(0.007, 0.007, 0.06)),
                materials.add(StandardMaterial {
                    base_color: Color::BLACK,
                    emissive: LinearRgba::rgb(60., 26., 6.),
                    ..default()
                }),
            ),
        });
    }
    let Some(art) = art.as_ref() else { return };
    let gone: Vec<usize> = worn
        .keys()
        .copied()
        .filter(|&i| !has(i) || worn[&i].arm != makes(i))
        .collect();
    for w in gone.into_iter().filter_map(|i| worn.remove(&i)) {
        commands.entity(w.sword).despawn();
        commands.entity(w.sheath).despawn();
    }
    let dt = time.delta_secs().min(0.1);
    for (resident, pose) in &poses {
        let Some(i) = roster::index_of(&resident.0).filter(|&i| has(i)) else {
            continue;
        };
        let arm = makes(i);
        let (blade, sheath) = &art.swords[arm as usize];
        let w = worn.entry(i).or_insert_with(|| {
            let layers = RenderLayers::layer(0).with(1);
            let root = (Piece, Visibility::Hidden);
            let sword = commands
                .spawn((root.clone(), Transform::default(), Name::new("Sword")))
                .with_children(|s| {
                    // An age without metal has none of it on the sword.
                    let parts = [&art.metal, &art.wood].into_iter().zip(blade);
                    for (m, mesh) in parts.skip(usize::from(age == Age::Stone)) {
                        let look = (Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()));
                        s.spawn((look, layers.clone()));
                    }
                })
                .id();
            let look = (Mesh3d(sheath.clone()), MeshMaterial3d(art.wood.clone()));
            let sheath = commands
                .spawn((root, Transform::default(), Name::new("Scabbard")))
                .with_child((look, layers))
                .id();
            Worn {
                arm,
                sword,
                sheath,
                falls: None,
            }
        });
        let belt = pose.belt();
        let down = ailing.lies(i);
        let out = duel.fencer(i).is_some_and(Fencer::drawn);
        if !down && (w.falls.is_some() && i == me || out) {
            w.falls = None;
        }
        // Somebody carried away for good has nothing with them.
        let buried = pose.direction.buried;
        let place = if let Some((from, to, t)) = &mut w.falls {
            *t += dt;
            let fallen = (*t * *t * 5.).min(1.);
            let turns = (*t * 3.).min(1.);
            Transform {
                translation: from
                    .translation
                    .lerp(to.translation, (*t * 2.2).min(1.))
                    .with_y(from.translation.y.lerp(to.translation.y, fallen)),
                rotation: from.rotation.slerp(to.rotation, turns),
                scale: from.scale,
            }
        } else if out {
            pose.sword()
        } else {
            belt
        };
        if down && w.falls.is_none() && w.sword != Entity::PLACEHOLDER {
            // It had been in the hand if there was a fight a moment ago.
            if let Ok((was, _)) = pieces.get(w.sword)
                && was.translation.distance(belt.translation) > 0.12
                && was.translation.distance(pose.at()) < 3.
            {
                let along = (was.rotation * Vec3::Y).with_y(0.).normalize_or(Vec3::X);
                let side = along.cross(Vec3::Y);
                let at = was.translation + along * 0.25;
                let level = |p: Vec3| p.with_y(control.floor(p.x, p.z, false) + 0.014);
                let (hilt, tip) = (level(at), level(at + along * long(age)));
                let up = (tip - hilt).normalize_or(along);
                let flat = side.reject_from(up).normalize_or(side);
                let turn = Mat3::from_cols(up.cross(flat), up, flat);
                let to = Transform::from_translation(hilt)
                    .with_rotation(Quat::from_mat3(&turn))
                    .with_scale(was.scale);
                w.falls = Some((*was, to, 0.));
            }
        }
        for (e, at) in [(w.sword, place), (w.sheath, belt)] {
            if let Ok((mut t, mut seen)) = pieces.get_mut(e) {
                t.set_if_neq(at);
                seen.set_if_neq(if buried {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
        }
    }

    // Sparks fly on from where the blades met, and fall.
    let Some(c) = duel.clash else {
        for (_, _, mut seen) in &mut sparks {
            seen.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    if sparks.is_empty() {
        for k in 0..SPARKS {
            commands.spawn((
                Spark(k),
                Mesh3d(art.spark.0.clone()),
                MeshMaterial3d(art.spark.1.clone()),
                Transform::default(),
                Visibility::Hidden,
                bevy::pbr::NotShadowCaster,
                RenderLayers::layer(0).with(1),
                Name::new("Spark"),
            ));
        }
    }
    let own = c.at.x.to_bits() as u64 ^ u64::from(c.at.z.to_bits()) << 20;
    for (s, mut t, mut seen) in &mut sparks {
        let draw = |k: u64| unit(own, s.0 as u64, k);
        let lives = 0.16 + 0.34 * draw(1);
        let few = s.0 as f32 >= SPARKS as f32 * c.hard;
        if c.age > lives || few {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        }
        let a = TAU * draw(2);
        let quick = 1.4 + 3.2 * draw(3);
        let throw = Vec3::new(a.cos(), 0.2 + 1.1 * draw(4), a.sin()) * quick;
        let way = throw - Vec3::Y * 9.8 * c.age;
        let at = c.at + throw * c.age - Vec3::Y * 4.9 * c.age * c.age;
        let left = 1. - c.age / lives;
        *t = Transform::from_translation(at)
            .looking_to(way.normalize_or(Vec3::Y), Vec3::X)
            .with_scale(Vec3::new(left, left, 0.4 + 0.25 * quick * left));
        seen.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_age_has_a_sword_that_is_whole() {
        for age in [Age::Stone, Age::Classical, Age::Medieval] {
            for arm in Arm::ALL {
            let [metal, wood] = sword(age, arm);
            assert_eq!(age == Age::Stone, metal.count_vertices() == 0);
            for m in [metal, wood, sheath(age, arm)] {
                let Some(at) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
                    panic!("{age:?}");
                };
                let at = at.as_float3().unwrap();
                if at.is_empty() {
                    continue;
                }
                let n = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap();
                for (p, n) in at.iter().zip(n.as_float3().unwrap()) {
                    let (p, n) = (Vec3::from(*p), Vec3::from(*n));
                    assert!(p.is_finite() && n.is_finite(), "{age:?} {p} {n}");
                    assert!((-0.22..1.08).contains(&p.y), "{age:?} {p}");
                    assert!(p.x.abs() < 0.06 && p.z.abs() < 0.17, "{age:?} {p}");
                }
                assert!(at.len() < 6000, "{age:?}: {}", at.len());
            }
            }
        }
    }
}
