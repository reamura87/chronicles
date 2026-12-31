//! Tears: what wells up in somebody's eyes, runs down their cheeks and dries.
//!
//! Water gathers on the lower lids until they cannot hold it any more or a
//! blink presses it out. The drop then goes the way that face gives it: out
//! over the cheek and in again to the jaw. It is slow and halting on dry skin,
//! where it leaves some of itself behind, and quick where another has run
//! before. One that has run dry waits for the next to take it along. At the jaw
//! it hangs for a moment and falls. A hand on the cheek wipes it away, a bowed
//! head lets it fall straight from the eye, and what is left dries within half
//! a minute. Eyes and nose stay red for longer.
//!
//! The water on the skin is drawn by the skin's own shader (`portrait`): it
//! needs no geometry, lies on the cheek whatever the face does, and costs
//! nothing for those who do not weep. What stands in the eyes is part of the
//! eyes (`face/features.rs`).
use super::*;
use chronicles_motion::{
    bone,
    math::{unit, wander},
};
use portrait::{Living, Portrait};

/// Millimetres below the eye line where a way down the cheek begins, and from
/// there from one of its points to the next.
const LID: f32 = -4.;
const STEP: f32 = 14.;
const NODES: usize = 8;
/// Nobody sees a tear from further off than this.
const SEEN: f32 = 9.;

/// The way a tear takes over one cheek of one face.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// How far from the middle of the face it is, in millimetres.
    out: [f32; NODES],
    /// Where that is on the head at rest.
    skin: [Vec3; NODES],
    /// How high the jaw is where it lets go of the skin.
    end: f32,
}

impl Way {
    /// Where the way is at height `y`.
    fn at(&self, y: f32) -> Vec3 {
        let t = ((LID - y) / STEP).clamp(0., (NODES - 1) as f32 - 0.001);
        let i = t as usize;
        self.skin[i].lerp(self.skin[i + 1], t - i as f32)
    }
}

/// The front of somebody's face, to find ways on.
struct Cheeks(Vec<(Vec2, Vec3, Vec3)>);

impl Cheeks {
    fn of(mesh: &Mesh) -> Option<Self> {
        use bevy::render::mesh::VertexAttributeValues::{Float32x2, Float32x3, Float32x4};
        let (Some(Float32x3(at)), Some(Float32x3(n)), Some(Float32x2(plain)), Some(Float32x4(c))) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
            mesh.attribute(Mesh::ATTRIBUTE_UV_1),
            mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        ) else {
            return None;
        };
        let front = (0..plain.len()).filter(|&i| {
            let [x, y] = plain[i];
            c[i][3] > 0.5 && (6. ..66.).contains(&x.abs()) && (-118. ..2.).contains(&y)
        });
        Some(Self(
            front
                .map(|i| (plain[i].into(), at[i].into(), n[i].into()))
                .collect(),
        ))
    }

    /// The skin at a place seen from the front, and which way it faces.
    fn at(&self, p: Vec2) -> (Vec3, Vec3) {
        let mut sum = (Vec3::ZERO, Vec3::ZERO, 0.);
        for &(q, at, n) in &self.0 {
            let d = q.distance_squared(p);
            if d < 200. {
                let w = 1. / (d + 1.5).powi(2);
                sum = (sum.0 + at * w, sum.1 + n * w, sum.2 + w);
            }
        }
        if sum.2 == 0. {
            return (Vec3::ZERO, Vec3::Z);
        }
        (sum.0 / sum.2, sum.1.normalize_or(Vec3::Z))
    }

    /// Lets a tear find its way down on one side: 0 is the right cheek.
    fn way(&self, side: usize, seed: u64) -> Way {
        const FINE: usize = 7;
        let sign = [-1., 1.][side];
        let key = 40 * (1 + side as u64);
        // Most run over from the middle of the lid, some nearer the nose.
        let mut x = 24.5 + 10. * unit(seed, key);
        let mut way = Way {
            out: [0.; NODES],
            skin: [Vec3::ZERO; NODES],
            end: LID - STEP * (NODES - 1) as f32,
        };
        let by = STEP / FINE as f32;
        let mut lean = 0.;
        for i in 0..=(NODES - 1) * FINE {
            let y = LID - by * i as f32;
            x = x.clamp(12., 46.);
            let (at, n) = self.at(Vec2::new(sign * x, y));
            if i % FINE == 0 {
                way.out[i / FINE] = x;
                way.skin[i / FINE] = at;
            }
            if y < -80. && n.y < -0.62 && way.end < y {
                way.end = way.end.max(y);
            }
            // Straight down along the skin, but for its fine relief.
            let steep = (1. - n.y * n.y).max(0.3);
            let own = 0.16 * wander(seed, key + 1, f64::from(y), 0.05);
            // The fold beside the mouth leads it round the corner, not in.
            let mouth = 33. - 0.03 * (y + 66.).powi(2).min(700.);
            let round = 0.20 * (mouth - x).max(0.);
            lean += (sign * n.x * n.y / steep + own + round - lean) * 0.4;
            x += by * lean.clamp(-0.7, 0.7);
        }
        way
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Drop {
    /// Height on the way and speed, in millimetres.
    at: f32,
    speed: f32,
    /// Half its width in millimetres; none at zero.
    size: f32,
    /// Seconds it has hung at the jaw.
    hung: f32,
}

#[derive(Clone, Copy, Debug)]
struct Eye {
    /// What stands on the lower lid: at one it runs over.
    well: f32,
    /// How wet the way is, and how far down.
    wet: f32,
    reach: f32,
    /// The later one first.
    drops: [Drop; 2],
    /// How many have run, for the next one's own size.
    shed: u64,
}

impl Default for Eye {
    fn default() -> Self {
        Self {
            well: 0.,
            wet: 0.,
            reach: LID,
            drops: [Drop::default(); 2],
            shed: 0,
        }
    }
}

/// What goes on round somebody's eyes just now.
#[derive(Clone, Copy, Debug, Default)]
struct Round {
    dt: f32,
    /// How fast they fill.
    flow: f32,
    /// Whether the lids have just closed.
    blink: bool,
    /// How much of its weight draws a drop down the cheek: one with the head
    /// upright, none with the face to the ground.
    fall: f32,
    /// Which cheek has a hand on it.
    hands: [bool; 2],
    /// How high the jaw lets go.
    ends: [f32; 2],
}

/// The tears of one person.
#[derive(Clone, Debug)]
pub(super) struct Tears {
    seed: u64,
    clock: f64,
    eyes: [Eye; 2],
    sore: f32,
    closed: bool,
    ways: Option<[Way; 2]>,
    /// How pale the skin is, and how worn the eyes.
    tone: [f32; 2],
    /// See [`creases`].
    lines: [f32; 4],
    /// The fold of their lids, and whose it is: an edit changes it.
    lids: Vec4,
    /// See [`Living::build`].
    build: Vec4,
    born_skin: [Vec4; 2],
    roots: Vec4,
    born: Option<Profile>,
    /// See `blood`, which writes it.
    pub(super) blood: blood::Rows,
    /// What their skin was last told.
    shown: Living,
}

impl Tears {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            seed,
            clock: 0.,
            eyes: default(),
            sore: 0.,
            closed: false,
            ways: None,
            tone: [0.; 2],
            lines: [0.; 4],
            lids: Vec4::ZERO,
            build: Vec4::ZERO,
            born_skin: [Vec4::ZERO; 2],
            roots: Vec4::ZERO,
            born: None,
            blood: default(),
            shown: default(),
        }
    }

    /// Blood leaves the face by and by, and comes back more slowly. Whether
    /// it is as it is meant to be.
    fn fades(&mut self, goal: [f32; 2], dt: f32) -> bool {
        for (tone, goal) in self.tone.iter_mut().zip(goal) {
            let rate = if goal > *tone { 1.1 } else { 0.35 };
            *tone += (goal - *tone) * (1. - (-rate * dt).exp());
            if (goal - *tone).abs() < 0.008 {
                *tone = goal;
            }
        }
        self.tone == goal
    }

    /// The face has changed: tears must find new ways over it.
    pub(super) fn forget_way(&mut self) {
        self.ways = None;
    }

    /// Whether there is nothing in these eyes nor on these cheeks.
    fn dry(&self) -> bool {
        self.sore == 0.
            && self
                .eyes
                .iter()
                .all(|e| e.well == 0. && e.wet == 0. && e.drops.iter().all(|d| d.size == 0.))
    }

    /// Goes on by `round.dt`. Gives the drops that fell: the cheek, the height
    /// they fell from and their size.
    fn step(&mut self, round: &Round) -> Vec<(usize, f32, f32)> {
        let Round { dt, flow, fall, .. } = *round;
        let mut fallen = Vec::new();
        self.clock += f64::from(dt);
        let hurt = if flow > 0.3 { flow.min(1.) } else { 0. };
        let rate = if hurt > self.sore { 1. / 7. } else { 1. / 45. };
        self.sore += (hurt - self.sore) * (1. - (-rate * dt).exp());
        if hurt == 0. && self.sore < 0.004 {
            self.sore = 0.;
        }
        for side in 0..2 {
            let key = 60 + 8 * side as u64;
            // One eye fills sooner than the other.
            let own = 0.84 + 0.36 * unit(self.seed, key);
            let (seed, clock) = (self.seed, self.clock);
            let e = &mut self.eyes[side];
            // Quick at first: the eyes smart before anything can be seen.
            let quick = 1. + 1.2 * (1. - e.well).max(0.);
            e.well = (e.well + dt * (0.40 * flow * own * quick - 0.24 * e.well)).min(1.25);
            if flow == 0. && e.well < 0.01 {
                e.well = 0.;
            }
            let mut moving = false;
            if round.hands[side] {
                // Wiped away, and what stood in the eye with it.
                e.drops = default();
                e.wet *= (-6. * dt).exp();
                e.well += (e.well.min(0.35) - e.well) * (1. - (-4. * dt).exp());
            } else {
                let full = e.well >= 1. || round.blink && e.well > 0.74;
                let [upper, lower] = &mut e.drops;
                if full && upper.size > 0. && lower.size == 0. {
                    *lower = std::mem::take(upper);
                }
                if full && upper.size == 0. {
                    let shed = e.shed;
                    let draw = |k: u64| unit(seed ^ (shed << 8), key + k);
                    let size = 1.22 + 0.5 * draw(1);
                    e.shed += 1;
                    e.well -= 0.45 + 0.25 * draw(2);
                    if fall < 0.25 {
                        // Straight from the lashes of a bowed head.
                        fallen.push((side, LID, size));
                    } else {
                        *upper = Drop {
                            at: LID,
                            speed: 5.,
                            size,
                            hung: 0.,
                        };
                    }
                }
                let end = round.ends[side];
                for (i, d) in e.drops.iter_mut().enumerate() {
                    if d.size == 0. {
                        continue;
                    }
                    if d.at <= end || fall < 0.15 {
                        // It hangs, gathers a little more and lets go.
                        d.speed = 0.;
                        d.hung += dt;
                        d.size = (d.size + 0.3 * dt).min(2.1);
                        if d.hung > 0.35 + 0.8 * unit(seed ^ e.shed, key + 5) {
                            fallen.push((side, d.at, d.size));
                            *d = default();
                        }
                        continue;
                    }
                    let dry = d.at <= e.reach + 0.5;
                    let ground = if dry { 1. } else { 2.7 };
                    let halting = 0.55 + 0.75 * wander(seed, key + 6 + i as u64, clock, 0.9);
                    let pace = if dry && d.size < 0.82 {
                        0.
                    } else {
                        let own = (d.size / 1.5).powi(2) * halting.max(0.04);
                        (34. * ground * own * fall).min(110.)
                    };
                    d.speed += (pace - d.speed) * (1. - (-7. * dt).exp());
                    let by = d.speed * dt;
                    d.at = (d.at - by).max(end);
                    d.size -= by * if dry { 0.0055 } else { -0.0012 };
                    e.reach = e.reach.min(d.at);
                    if d.speed > 0.6 {
                        moving = true;
                    } else if d.size < 0.82 {
                        // It dries where it stands.
                        d.size -= 0.05 * dt;
                        if d.size < 0.45 {
                            *d = default();
                        }
                    }
                }
                // The next one takes along what it finds on its way.
                let [upper, lower] = &mut e.drops;
                if upper.size > 0. && lower.size > 0. && upper.at < lower.at + 2.2 {
                    lower.size = (upper.size.powi(3) + lower.size.powi(3)).cbrt().min(2.3);
                    lower.at = lower.at.min(upper.at);
                    lower.speed = lower.speed.max(0.7 * upper.speed);
                    *upper = default();
                }
            }
            if moving {
                e.wet += (1. - e.wet) * (1. - (-3.5 * dt).exp());
            } else {
                e.wet = (e.wet - dt / 26.).max(0.);
            }
            if e.wet < 0.02 && !moving {
                (e.wet, e.reach) = (0., LID);
            }
        }
        fallen
    }

    /// What stands in the eyes, and how red they are.
    fn eyes(&self) -> [f32; 2] {
        let well = self.eyes.iter().map(|e| e.well).fold(0., f32::max);
        [well.min(1.), self.sore]
    }

    /// What the skin has to show of it.
    fn living(&self) -> Living {
        let mut l = Living::default();
        l.tone.x = self.sore;
        // In steps nobody sees, so that the skin is not sent anew each frame.
        [l.tone.y, l.tone.z] = self.tone.map(|k| (k * 64.).round() / 64.);
        l.lines = Vec4::from(self.lines);
        l.lids = self.lids;
        l.build = self.build;
        l.born = self.born_skin;
        l.roots = self.roots;
        l.blood = self.blood;
        let Some(ways) = &self.ways else { return l };
        for (side, (e, way)) in self.eyes.iter().zip(ways.iter()).enumerate() {
            let w = &way.out;
            l.way[2 * side] = Vec4::from_slice(&w[..4]);
            l.way[2 * side + 1] = Vec4::from_slice(&w[4..]);
            let [a, b] = e.drops;
            l.drops[side] = Vec4::new(a.at, a.size, b.at, b.size);
            l.wet[side] = Vec4::new(e.wet, e.reach, 0., 0.);
            if e.wet > 0. || a.size > 0. || b.size > 0. {
                l.tone.w = 1.;
            }
        }
        l
    }
}

/// A tear on its way to the ground.
#[derive(Component)]
pub(crate) struct Falling {
    speed: Vec3,
    ground: f32,
}

/// The one shape and the one material of all falling tears.
#[derive(Default)]
pub(crate) struct Bead(Option<(Handle<Mesh>, Handle<StandardMaterial>)>);

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn weep(
    mut commands: Commands,
    time: Option<Res<Time<Real>>>,
    cameras: Query<
        &Transform,
        (
            water_view::mirror::MainCamera,
            Without<Falling>,
            Without<Pose>,
        ),
    >,
    mut roots: Query<(&mut Pose, &Children), Without<Falling>>,
    pieces: Query<(&Part, &Mesh3d, Option<&MeshMaterial3d<Portrait>>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skins: ResMut<Assets<Portrait>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bead: Local<Bead>,
    mut falling: Query<(Entity, &mut Transform, &mut Falling), Without<Camera3d>>,
) {
    let eye = cameras.iter().next().map(|t| t.translation);
    for (mut pose, children) in &mut roots {
        if pose.lod >= 1 && !pose.direction.awake {
            continue;
        }
        let flow = pose.direction.tears;
        let worn = [pose.direction.pale, pose.direction.worn];
        let passed = pose.passed();
        let settled = pose.tears.fades(worn, passed);
        pose.tears.lines = creases(pose.profile.marks(), &pose.face);
        if pose.tears.born != Some(pose.profile) {
            pose.tears.born = Some(pose.profile);
            pose.tears.lids = face::Face::new(pose.profile).lids();
            let p = pose.profile;
            let broad = f32::from(u8::from(p.broad));
            pose.tears.build = Vec4::new(body::definition(p), broad, 0., 0.);
            let [spots, moles, flush, shine, scar, fold] = p.marked();
            pose.tears.born_skin = [
                Vec4::new(spots, moles, flush, shine),
                Vec4::new(scar, fold, 0.13 * p.value(profile::HAIRLINE), p.painted()),
            ];
            pose.tears.roots = figure::roots(p).extend(1.);
        }
        if flow == 0. && settled && pose.tears.dry() && pose.tears.shown == pose.tears.living() {
            continue;
        }
        let skin = children
            .iter()
            .filter_map(|c| pieces.get(c).ok())
            .find(|(part, ..)| matches!(part, Part::Face));
        let Some((_, mesh, Some(skin))) = skin else {
            continue;
        };
        let near = eye.is_none_or(|e| e.distance(pose.eyes()) < SEEN);
        if near && pose.tears.ways.is_none() {
            let cheeks = meshes.get(&mesh.0).and_then(Cheeks::of);
            let seed = pose.tears.seed;
            pose.tears.ways = cheeks.map(|c| [0, 1].map(|side| c.way(side, seed)));
        }
        let head = pose.body.head();
        let down = head.rotation.inverse() * Vec3::NEG_Y;
        let closed = pose.idle.closed >= 10;
        let mut round = Round {
            dt: pose.passed().min(0.1),
            flow,
            blink: closed && !pose.tears.closed,
            fall: (-down.y).clamp(0., 1.),
            ends: [LID - STEP * (NODES - 1) as f32; 2],
            ..default()
        };
        if let Some(ways) = pose.tears.ways {
            for (side, way) in ways.iter().enumerate() {
                round.ends[side] = way.end;
                round.hands[side] = touched(&pose, &head, way);
            }
        }
        pose.tears.closed = closed;
        let fallen = pose.tears.step(&round);
        let place = pose.body.place();
        for (side, y, size) in fallen {
            let Some(ways) = pose.tears.ways.filter(|_| near) else {
                continue;
            };
            let at = place.point(head.transform_point(ways[side].at(y)));
            let (mesh, material) = bead.0.get_or_insert_with(|| {
                (
                    meshes.add(drop_shape()),
                    materials.add(StandardMaterial {
                        base_color: Color::srgba(0.86, 0.93, 1., 0.30),
                        alpha_mode: AlphaMode::Premultiplied,
                        perceptual_roughness: 0.09,
                        reflectance: 0.7,
                        ..default()
                    }),
                )
            });
            commands.spawn((
                Falling {
                    speed: Vec3::ZERO,
                    ground: place.root.y,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(at).with_scale(Vec3::splat(size * 0.001 * place.scale)),
                bevy::pbr::NotShadowCaster,
                RenderLayers::layer(0).with(1),
            ));
        }
        [pose.face.wet, pose.face.sore] = pose.tears.eyes();
        let living = pose.tears.living();
        if living != pose.tears.shown
            && (near || living.blood != pose.tears.shown.blood)
            && let Some(skin) = skins.get_mut(&skin.0)
        {
            skin.extension.live(&living);
            pose.tears.shown = living;
        }
    }
    let dt = time.map_or(0., |t| t.delta_secs()).min(0.05);
    for (entity, mut t, mut f) in &mut falling {
        f.speed.y -= 9.81 * dt;
        t.translation += f.speed * dt;
        // It is drawn out a little as it gathers speed.
        let long = t.scale.x * (1. + 0.12 * -f.speed.y).min(1.7);
        t.scale.y = long;
        if t.translation.y < f.ground {
            commands.entity(entity).despawn();
        }
    }
}

/// How deep the skin is creased: by the years, by raised brows, by a frown and
/// by a smile. A young face smooths out again; an old one keeps its lines.
fn creases(old: f32, e: &face::Expression) -> [f32; 4] {
    let old = old.clamp(0., 1.15);
    let raised = (e.brow.max(0.) + 0.6 * e.inner.max(0.)).min(1.);
    let frown = 0.5 * (-e.brow).max(0.) + 0.8 * (-e.inner).max(0.) + 0.3 * e.sneer + 0.2 * e.press;
    let smile = 0.8 * e.smile.max(0.) + 0.45 * e.squint + 0.35 * e.stretch + 0.4 * e.sneer;
    let of = |stays: f32, now: f32| (stays * old + (0.34 + 0.5 * old) * now.min(1.)).min(1.4);
    // In steps nobody sees, so that the skin is not sent anew each frame.
    [old, of(0.86, raised), of(0.74, frown), of(0.92, smile)].map(|k| (k * 40.).round() / 40.)
}

/// Whether a hand lies on the cheek or the eye this way goes over.
fn touched(pose: &Pose, head: &Transform, way: &Way) -> bool {
    let joints = pose.body.person.joints();
    let cheek = [-6., -26., -48.].map(|y| head.transform_point(way.at(y)));
    [0, 1].into_iter().any(|side| {
        (0..4).any(|finger| {
            (1..3).any(|k| {
                let at = joints.all[bone::finger(side, finger, k)].at;
                cheek.iter().any(|c| c.distance(at) < 0.030)
            })
        })
    })
}

/// A drop of the size of one, round below and drawn out a little above.
fn drop_shape() -> Mesh {
    let mut m = Paint::default();
    face::patch(&mut m, Surface::Skin, 12, 8, |u, v| {
        let (a, b) = (TAU * u, PI * v);
        let y = -b.cos();
        let r = b.sin();
        let y = if y > 0. { y * 1.5 } else { y };
        (Vec3::new(r * a.sin(), y, r * a.cos()), Vec3::ONE)
    });
    m.finish()
}

#[cfg(test)]
#[path = "tears/tests.rs"]
mod tests;
