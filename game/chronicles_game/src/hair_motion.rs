//! Local-space guide chains. One guide drives the full width of each lock,
//! including its fine fibres. Only the Lock entity's vertex buffers change.
//!
//! A lock is cut to hang from an upright head. When the head is bowed or
//! thrown back, down is elsewhere in its space, and so are the neck and the
//! shoulders: the shape a lock swings about is hung anew from its root, and
//! lies against what it meets on the way.
use super::*;
#[path = "hair_motion/shape.rs"]
mod shape;
#[cfg(test)]
#[path = "hair_motion/tests.rs"]
mod tests;
use bevy::render::mesh::VertexAttributeValues;
use chronicles_motion::{bone, marks::Marks, rig::Skeleton};
use face::hair::{STEPS, Strip};
pub(super) use shape::{Dress, locks, scalp, usual};

const SEGMENTS: usize = 5;
const N: usize = SEGMENTS + 1;
const STRIDE: usize = STEPS / SEGMENTS;
const DT: f32 = 1. / 120.;
const LIMBS: usize = 7;

/// What long hair lies against beside the head.
#[derive(Clone, Copy, Default, PartialEq)]
struct Limb {
    from: Vec3,
    to: Vec3,
    radius: f32,
}

impl Limb {
    /// The neck, the shoulders, the chest and the back of a body at rest,
    /// each with the joints its two ends go with.
    fn of(skeleton: &Skeleton, marks: &Marks) -> [(Self, [usize; 2]); LIMBS] {
        let rest = &skeleton.bind;
        let girth = if skeleton.broad { 1.12 } else { 1. };
        let base = rest[bone::NECK];
        let limb = |from: Vec3, to: Vec3, radius: f32, bones| (Self { from, to, radius }, bones);
        let shoulder = |side: usize| {
            let arm = bone::of(side, bone::ARM);
            let from = base + Vec3::new(0.02 * bone::sign(side), -0.030, -0.005);
            let bones = [bone::CHEST, bone::of(side, bone::CLAVICLE)];
            limb(from, rest[arm], 0.048 * girth, bones)
        };
        // Down the front and the back, as deep as this person is there.
        let trunk = |x: f32, back: usize| {
            const R: f32 = 0.074;
            let at = |y: f32| {
                let skin = marks.slice(y)[back] * 0.98;
                Vec3::new(x, y, skin - R * skin.signum())
            };
            limb(at(1.352), at(1.13), R, [bone::CHEST, bone::RIBS])
        };
        [
            limb(
                base,
                rest[bone::HEAD],
                0.050 * girth,
                [bone::NECK, bone::NAPE],
            ),
            shoulder(0),
            shoulder(1),
            trunk(-0.066, 0),
            trunk(0.066, 0),
            trunk(-0.066, 1),
            trunk(0.066, 1),
        ]
    }

    /// How far `p` is from the skin, and which way is out.
    fn out(&self, p: Vec3) -> (f32, Vec3) {
        let along = self.to - self.from;
        let t = (p - self.from).dot(along) / along.length_squared().max(1e-6);
        let d = p - (self.from + along * t.clamp(0., 1.));
        (d.length() - self.radius, d.normalize_or(Vec3::NEG_Z))
    }
}

/// The ground under a head that lies near it.
#[derive(Clone, Copy, PartialEq)]
struct Floor {
    up: Vec3,
    /// How high the middle of the head's own space is above it.
    high: f32,
}

impl Floor {
    /// How thick a lock is that lies there.
    const LOCK: f32 = 0.008;

    fn above(&self, p: Vec3) -> f32 {
        p.dot(self.up) + self.high - Self::LOCK
    }

    /// Goes on from `from` by `step`, and along the ground, away from the
    /// head, where that would lead into it.
    fn lay(&self, from: Vec3, step: Vec3, skull: Vec3) -> Vec3 {
        let sinks = -step.dot(self.up);
        let high = self.above(from).max(0.);
        if sinks <= high {
            return from + step;
        }
        let long = step.length();
        let flat = |v: Vec3| v - self.up * v.dot(self.up);
        let away = flat(step) + flat(from - skull).normalize_or_zero() * 0.4 * long;
        let along = away
            .try_normalize()
            .unwrap_or(self.up.any_orthonormal_vector());
        let down = high.min(long);
        from - self.up * down + along * (long * long - down * down).max(0.).sqrt()
    }
}

struct Guide {
    strip: Strip,
    rest: [Vec3; N],
    /// The shape it hangs in now: at rest, unless the head is bowed.
    hung: [Vec3; N],
    /// How deep each point lies in each limb at rest: styled hair may touch.
    depth: [[f32; LIMBS]; N],
    /// The limbs this lock is long enough to reach.
    near: [bool; LIMBS],
    /// The skin next to each point, once it has been hung: which way is out
    /// and how much room there is.
    skin: [Option<(Vec3, f32)>; N],
    at: [Vec3; N],
    velocity: [Vec3; N],
    length: [f32; N],
    freedom: [f32; N],
    contact: [(Vec3, f32); N],
    reach: f32,
}

#[derive(Component)]
pub(in super::super) struct Hair {
    guides: Vec<Guide>,
    vertices: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    head: Option<(Vec3, Quat)>,
    speed: Vec3,
    skull: Vec3,
    height: f32,
    accumulated: f32,
    pending: f32,
    /// Whether it is theirs in this picture, in a crowd.
    turn: bool,
    /// How the head was held when the locks were hung last.
    held: Option<(Vec3, [Limb; LIMBS], Option<Floor>)>,
    /// How it is worn, and what that is made of once it has changed.
    worn: shape::Worn,
    ways: Option<Box<shape::Ways>>,
    /// The strand that somebody has in their fingers.
    strand: shape::Strand,
    /// Where hands find it, when that is news.
    places: Option<chronicles_motion::marks::Locks>,
    /// Lies in another shape, and not yet drawn so.
    recut: bool,
    /// Moved, and not yet drawn so.
    stale: bool,
}

#[derive(Clone, Copy)]
struct Forces {
    wind: Vec3,
    inertia: Vec3,
    spin: Vec3,
    skull: Vec3,
    time: f32,
}

impl Guide {
    fn bind(strip: Strip, vertices: &[[f32; 3]], skull: Vec3, height: f32) -> Self {
        Self::along(strip, Self::path(&strip, vertices), skull, height)
    }

    /// The points a strip hangs about. Those of a plait go on past its
    /// ribbon, to the tips.
    fn path(strip: &Strip, vertices: &[[f32; 3]]) -> [Vec3; N] {
        std::array::from_fn(|i| {
            if strip.lock() {
                return shape::middle(vertices, strip, i * STRIDE);
            }
            let x = i as f32 / SEGMENTS as f32 / strip.span[1] * strip.rows as f32;
            let j = (x as usize).min(strip.rows - 1);
            let (a, b) = (
                shape::middle(vertices, strip, j),
                shape::middle(vertices, strip, j + 1),
            );
            a + (b - a) * (x - j as f32)
        })
    }

    fn along(strip: Strip, rest: [Vec3; N], skull: Vec3, height: f32) -> Self {
        let length: [f32; N] = std::array::from_fn(|i| rest[i].distance(rest[i.saturating_sub(1)]));
        let reach = ((length.iter().sum::<f32>() - 0.13) * 0.32).clamp(0.012, 0.11) * strip.free;
        // Stiffness at each attachment is fixed for the life of the cut.
        // The solver uses it in three loops for each 120 Hz substep.
        let freedom = std::array::from_fn(|i| {
            if strip.free == 0. {
                return 0.;
            }
            let t = i as f32 / SEGMENTS as f32;
            face::ramp((t - 1. + strip.free) / strip.free)
        });
        // These contact planes depend only on the points the lock hangs
        // about. Cache each outward normal and clearance in head space.
        let contact = rest.map(|point| touch(point, skull, height));
        Self {
            strip,
            freedom,
            contact,
            rest,
            hung: rest,
            depth: [[f32::MAX; LIMBS]; N],
            near: [true; LIMBS],
            skin: [None; N],
            at: rest,
            velocity: [Vec3::ZERO; N],
            length,
            reach,
        }
    }

    /// Takes on another shape at rest. What swings goes on swinging.
    fn recut(&mut self, free: f32, vertices: &[[f32; 3]], skull: Vec3, height: f32) {
        let strip = Strip { free, ..self.strip };
        let mut new = Self::bind(strip, vertices, skull, height);
        if free > 0. && self.strip.free > 0. {
            (new.at, new.velocity) = (self.at, self.velocity);
            new.at[0] = new.rest[0];
        }
        *self = new;
    }

    /// Hangs the lock from its root with `turn` between down as it was cut
    /// and down as it is.
    fn hang(
        &mut self,
        turn: Vec3,
        (skull, height): (Vec3, f32),
        limbs: &[Limb; LIMBS],
        floor: Option<Floor>,
    ) {
        if self.strip.free == 0. {
            return;
        }
        let soft = (self.reach / 0.064).min(1.);
        for i in 1..N {
            let free = self.freedom[i];
            let cut = self.rest[i] - self.rest[i - 1];
            let hung = Quat::from_scaled_axis(turn * (0.94 * free * soft)) * cut;
            let mut p = self.hung[i - 1] + hung;
            self.skin[i] = None;
            if free > 0. {
                let kept = around(self.rest[i], skull, height).0.min(1.02);
                for _ in 0..3 {
                    let (radial, out) = around(p, skull, height);
                    if radial < kept {
                        p += out * (kept - radial) * 0.095;
                    }
                    for k in (0..LIMBS).filter(|k| self.near[*k]) {
                        let (far, out) = limbs[k].out(p);
                        let room = self.depth[i][k].min(0.004);
                        if far < room {
                            p += out * (room - far);
                        }
                    }
                    let from = self.hung[i - 1];
                    let step = (p - from).normalize_or(Vec3::NEG_Y) * self.length[i];
                    p = floor.map_or(from + step, |f| f.lay(from, step, skull));
                }
                let near = (0..LIMBS).filter(|k| self.near[*k]).map(|k| {
                    let (far, out) = limbs[k].out(p);
                    (out, (far - self.depth[i][k].min(0.004)).max(0.))
                });
                let ground = floor.map(|f| (f.up, f.above(p).max(0.)));
                self.skin[i] = near.chain(ground).min_by(|a, b| a.1.total_cmp(&b.1));
            }
            self.hung[i] = p;
            self.contact[i] = touch(p, skull, height);
        }
    }

    fn reset(&mut self) {
        self.at = self.hung;
        self.velocity.fill(Vec3::ZERO);
    }

    fn step(&mut self, f: Forces) {
        if self.strip.free == 0. {
            return;
        }
        let old = self.at;
        let flutter = (self.strip.phase + f.time * 6.2).sin();
        let gust = f.wind * (1. + flutter * 0.15);
        let softness = (self.reach / 0.064).min(1.);
        // The hung shape already includes gravity. Only free ends react
        // strongly to air resistance and to the skull changing direction.
        for i in 1..N {
            let t = i as f32 / SEGMENTS as f32;
            let free = self.freedom[i];
            if free == 0. {
                continue;
            }
            let arm = self.hung[i] - f.skull;
            let stiffness = 400. - softness * 257. + (1. - t) * 190.;
            let force = gust * (1.6 + softness * 1.7) + f.inertia - f.spin.cross(arm) * 12.;
            let pull = (self.hung[i] - self.at[i]) * stiffness;
            let acceleration =
                force * free + pull - self.velocity[i] * (14. + 6. * (1. - softness));
            self.at[i] += self.velocity[i] * DT + acceleration * DT * DT;
        }
        // Pin roots, then project segment lengths and a head/neck proxy.
        // Never force a styled rest point outward just because it lies
        // inside the proxy (notably behind ears and under the gathered bun).
        for _ in 0..2 {
            for i in 1..N {
                let free = self.freedom[i];
                if free == 0. {
                    continue;
                }
                let previous = self.at[i - 1];
                let offset = self.at[i] - previous;
                let corrected = previous + offset.normalize_or_zero() * self.length[i];
                let rest = self.hung[i];
                let mut delta = (corrected - rest).clamp_length_max(self.reach * free);
                let (normal, clearance) = self.contact[i];
                delta -= normal * (delta.dot(normal) + clearance).min(0.);
                if let Some((out, room)) = self.skin[i] {
                    delta -= out * (delta.dot(out) + room).min(0.);
                } else if rest.y < 1.455 && rest.z < -0.07 {
                    // Tangential slide along the back at shoulder height.
                    delta.z = delta.z.min((-0.084 - rest.z).max(0.));
                }
                self.at[i] = rest + delta;
            }
        }
        for (i, &before) in old.iter().enumerate().skip(1) {
            self.velocity[i] = ((self.at[i] - before) / DT).clamp_length_max(2.6);
        }
    }

    fn frames(&self) -> [Quat; N] {
        std::array::from_fn(|i| {
            let lo = i.saturating_sub(1);
            let hi = (i + 1).min(SEGMENTS);
            let from = self.rest[hi] - self.rest[lo];
            let to = self.at[hi] - self.at[lo];
            match (from.try_normalize(), to.try_normalize()) {
                (Some(a), Some(b)) if i > 0 => Quat::from_rotation_arc(a, b),
                _ => Quat::IDENTITY,
            }
        })
    }

    /// How every row of the lock is turned and moved from its place at rest.
    fn rows(&self) -> [(Quat, Vec3); STEPS + 1] {
        if self.strip.free == 0. {
            return [(Quat::IDENTITY, Vec3::ZERO); STEPS + 1];
        }
        let frames = self.frames();
        std::array::from_fn(|j| self.row(&frames, j as f32 / STEPS as f32))
    }

    /// The same for what lies `t` of the way along it.
    fn row(&self, frames: &[Quat; N], t: f32) -> (Quat, Vec3) {
        let x = t * SEGMENTS as f32;
        let i = (x as usize).min(SEGMENTS - 1);
        let t = x - i as f32;
        let rotation = frames[i].lerp(frames[i + 1], t);
        let shift =
            self.at[i].lerp(self.at[i + 1], t) - rotation * self.rest[i].lerp(self.rest[i + 1], t);
        (rotation, shift)
    }

    fn deform(&self, hair: &Hair, xyz: &mut [[f32; 3]], normals: &mut [[f32; 3]]) {
        let Strip {
            columns,
            rows,
            span: [from, to],
            ..
        } = self.strip;
        let frames = self.frames();
        for j in 0..=rows {
            let (rotation, shift) = if self.strip.free == 0. {
                (Quat::IDENTITY, Vec3::ZERO)
            } else {
                self.row(&frames, from + (to - from) * j as f32 / rows as f32)
            };
            let first = self.strip.start + j * columns;
            for k in first..first + columns {
                xyz[k] = (rotation * Vec3::from(hair.vertices[k]) + shift).to_array();
                normals[k] = (rotation * Vec3::from(hair.normals[k])).to_array();
            }
        }
    }
}

/// How far out from the head `p` is, 1 on its skin, and which way is out.
fn around(p: Vec3, skull: Vec3, height: f32) -> (f32, Vec3) {
    let center = skull - Vec3::Y * (skull.y - p.y).clamp(0., 0.059 * height);
    let radius = Vec3::new(0.084, 0.108 * height, 0.109);
    let radial = (p - center) / radius;
    (radial.length(), (radial / radius).normalize_or_zero())
}

/// The way out from the head at `p`, and how much room there is.
fn touch(p: Vec3, skull: Vec3, height: f32) -> (Vec3, f32) {
    let (radial, out) = around(p, skull, height);
    (out, (radial - 1.).max(0.) * 0.080)
}

impl Hair {
    pub(super) fn bind(m: &mut Paint, p: Profile) -> Self {
        let height = 1. + p.value(5) * 0.075;
        let skull = Vec3::new(0., 1.505 + p.neck() + 0.135 * height, -0.005);
        let mut guides: Vec<Guide> = Vec::with_capacity(m.guides.len());
        for strip in std::mem::take(&mut m.guides) {
            // What is tied to a plait swings exactly as that does.
            guides.push(
                match strip.like.map(|k| (guides[k].rest, guides[k].strip)) {
                    Some((rest, Strip { free, phase, .. })) => Guide::along(
                        Strip {
                            free,
                            phase,
                            ..strip
                        },
                        rest,
                        skull,
                        height,
                    ),
                    None => Guide::bind(strip, &m.xyz, skull, height),
                },
            );
        }
        let mut hair = Self {
            guides,
            vertices: m.xyz.clone(),
            normals: m.normals.clone(),
            head: None,
            speed: Vec3::ZERO,
            height,
            skull,
            accumulated: 0.,
            pending: 0.,
            turn: false,
            held: None,
            worn: shape::Worn::default(),
            ways: None,
            strand: shape::Strand::default(),
            places: None,
            recut: false,
            stale: false,
        };
        hair.places = Some(hair.find(p));
        hair
    }

    /// Hangs every lock from a head that is held at `rotation` over `body`.
    /// Changes too small to be seen, `close` by or from afar, leave it as it
    /// hangs. `ground` is how high the ground under the head is, as the body
    /// sees it.
    fn hang(&mut self, rotation: Quat, body: &Body, close: bool, ground: impl Fn(Vec3) -> f32) {
        let rest = Limb::of(&body.person.body.skeleton, &body.person.body.marks);
        let at = body.head();
        let skull = at.transform_point(self.skull);
        // Only the head of somebody who lies there is so near the ground.
        let floor = (skull.y < 1.05).then(|| Floor {
            up: rotation.inverse() * Vec3::Y,
            high: at.translation.y - ground(skull),
        });
        let head = at.compute_matrix().inverse();
        let limbs = rest.map(|(limb, [a, b])| Limb {
            from: head.transform_point3(body.joint(a).transform_point(limb.from)),
            to: head.transform_point3(body.joint(b).transform_point(limb.to)),
            radius: limb.radius,
        });
        let down = rotation.inverse() * Vec3::NEG_Y;
        let least = if close { 0.0015 } else { 0.006 };
        let same = self.held.is_some_and(|(d, l, f)| {
            let moved =
                |(a, b): (&Limb, &Limb)| a.from.distance(b.from).max(a.to.distance(b.to)) > least;
            let rests = match (f, floor) {
                (Some(a), Some(b)) => (a.high - b.high).abs() < least,
                (a, b) => a.is_none() && b.is_none(),
            };
            rests && d.distance(down) < 2.7 * least && !l.iter().zip(&limbs).any(moved)
        });
        if same {
            return;
        }
        if self.held.is_none() {
            for guide in &mut self.guides {
                for (p, depth) in guide.rest.iter().zip(&mut guide.depth) {
                    *depth = rest.map(|(limb, _)| limb.out(*p).0);
                }
                // With room for the head to move against the trunk.
                let long = guide.length.iter().sum::<f32>() + 0.12;
                guide.near = guide.depth[0].map(|far| far < long);
            }
        }
        self.held = Some((down, limbs, floor));
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, down).to_scaled_axis();
        for guide in &mut self.guides {
            guide.hang(turn, (self.skull, self.height), &limbs, floor);
        }
    }

    fn update(&mut self, head: Vec3, rotation: Quat, air: Vec3, dt: f32, time: f32) -> bool {
        self.accumulated += dt.min(0.066);
        if self.accumulated < DT {
            return false;
        }
        let (previous, turn) = self
            .head
            .replace((head, rotation))
            .unwrap_or((head, rotation));
        let displacement = head - previous;
        if displacement.length_squared() > 1. || dt > 0.25 {
            self.guides.iter_mut().for_each(Guide::reset);
            self.speed = Vec3::ZERO;
            self.accumulated = 0.;
            return true;
        }
        let elapsed = self.accumulated;
        let inverse = rotation.inverse();
        let speed = (displacement / elapsed).clamp_length_max(4.);
        let filtered = self.speed.lerp(speed, 1. - (-23. * elapsed).exp());
        let acceleration = (filtered - self.speed) / elapsed;
        self.speed = filtered;
        let mut f = Forces {
            wind: inverse * (air - filtered * 1.35),
            inertia: inverse * (-acceleration * 0.57).clamp_length_max(15.),
            spin: ((turn.inverse() * rotation).to_scaled_axis() / elapsed).clamp_length_max(7.),
            skull: self.skull,
            time,
        };
        while self.accumulated >= DT {
            self.accumulated -= DT;
            f.time = time - self.accumulated;
            for guide in &mut self.guides {
                guide.step(f);
            }
        }
        true
    }

    fn write(&mut self, mesh: &mut Mesh) {
        // Position and normal share one set of guide rotations, calculated
        // on the stack without a per-frame buffer of all the strands.
        let (mut xyz, mut normals, mut tangents) = (None, None, None);
        for (attribute, values) in mesh.attributes_mut() {
            match values {
                VertexAttributeValues::Float32x3(v) => {
                    if attribute.id == Mesh::ATTRIBUTE_POSITION.id {
                        xyz = Some(v);
                    } else if attribute.id == Mesh::ATTRIBUTE_NORMAL.id {
                        normals = Some(v);
                    }
                }
                VertexAttributeValues::Float32x4(v)
                    if attribute.id == Mesh::ATTRIBUTE_TANGENT.id =>
                {
                    tangents = Some(v);
                }
                _ => {}
            }
        }
        let recut = std::mem::take(&mut self.recut);
        if let (Some(xyz), Some(normals), Some(tangents)) = (xyz, normals, tangents) {
            for guide in &self.guides {
                if recut || guide.strip.free > 0. {
                    guide.deform(self, xyz, normals);
                }
            }
            self.wind(|v, p, n| {
                xyz[v] = p.to_array();
                normals[v] = n.to_array();
            });
            // A lock that only swings is lit well enough by the tangents it
            // had. One that lies otherwise gets its own.
            let mut light = |s: &Strip| s.across(xyz, normals, |v, t| tangents[v] = t);
            if recut {
                self.guides.iter().for_each(|g| light(&g.strip));
            } else {
                for &i in self.strand.locks.iter().chain(&self.strand.loose) {
                    light(&self.guides[i].strip);
                }
            }
            self.strand.loose.clear();
        }
    }
}

fn air_at(
    pos: Vec2,
    t: f32,
    motor: Option<&direct::Control>,
    weather: Option<&weather::Weather>,
) -> Vec3 {
    let global = motor.map(|m| m.global(pos.x.floor() as i32, pos.y.floor() as i32));
    let local = global.is_none_or(|p| planet::home(p.x, p.y));
    let mut wind = match global {
        Some(p) if !local => breeze::advect(pos, t, climate::circulation(planet::latitude(p.y))),
        _ => breeze::velocity(pos, t),
    };
    if let Some(w) = weather {
        if !local {wind *= w.wind_scale();}
        wind *= 1. + 0.4 * w.cloud() + 0.55 * w.rain();
        if local && w.storm.z > 0. {
            wind = wind * 0.65 + weather::vortex(w.storm, pos) * 0.16;
        }
    }
    let wind = wind.clamp_length_max(8.);
    Vec3::new(
        wind.x,
        wind.length() * 0.14 * (t * 2.7 + pos.x).sin(),
        wind.y,
    )
}

/// The finger that has a strand round it, as the head sees it.
fn finger(body: &Body) -> Option<shape::Finger> {
    let wound = body.person.hair.wound?;
    let head = body.head().compute_matrix().inverse();
    let joints = &body.person.joints().all;
    let at = |k| head.transform_point3(joints[bone::finger(wound.hand, 1, k)].at);
    Some(shape::Finger {
        hand: wound.hand,
        from: at(1),
        to: at(2),
        turns: wound.turns,
        hold: wound.hold,
    })
}

/// Which step of the band or the coil the mesh on the skull has.
#[derive(Component)]
pub(in super::super) struct Fastened(pub u8);

/// Puts the band or the coil on and takes it off again.
pub(in super::super) fn fasten(
    roots: Query<&Pose>,
    mut pieces: Query<(&ChildOf, &Mesh3d, &mut Fastened)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (parent, mesh, mut fastened) in &mut pieces {
        let Ok(pose) = roots.get(parent.parent()) else {
            continue;
        };
        let next = pose.dress.fastened();
        if fastened.0 != next
            && let Some(mesh) = meshes.get_mut(&mesh.0)
        {
            *mesh = scalp(pose.profile, next).finish();
            fastened.0 = next;
        }
    }
}

/// How many heads of a crowd are drawn anew in one picture.
const HEADS: usize = 3;

#[allow(clippy::too_many_arguments)]
pub(in super::super) fn simulate(
    time: Res<Time>,
    view: Res<viewpoint::View>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    editor: Res<studio::Editor>,
    motor: Option<Res<direct::Control>>,
    weather: Option<Res<weather::Weather>>,
    mut roots: Query<(&Transform, &mut Pose, &Visibility, &ResidentVisual)>,
    mut pieces: Query<(
        Entity,
        &ChildOf,
        &Transform,
        &Visibility,
        &Mesh3d,
        &mut Hair,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (motor, weather, portrait) = (motor.as_deref(), weather.as_deref(), view.portrait());
    let (editor, paused, t) = (&*editor, session.0.is_paused(), time.elapsed_secs());
    // All of somebody's hair is copied to the graphics card when it moves,
    // more than a megabyte. In a crowd they take turns: who waited longest.
    let mut turns = [(0_f32, None); HEADS];
    let own = direct::actor(player.index);
    for (e, parent, _, visible, _, mut hair) in &mut pieces {
        hair.turn = false;
        // Nobody holds a turn whose hair does not move, or has it anyway.
        let moves = roots.get(parent.parent()).is_ok_and(|(_, pose, shown, _)| {
            *visible != Visibility::Hidden
                && *shown != Visibility::Hidden
                && pose.lod == 0
                && !pose.outside && !pose.featured
        });
        if !moves {
            continue;
        }
        let least = turns.iter_mut().min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(slot) = least.filter(|s| hair.pending + time.delta_secs() > s.0) {
            *slot = (hair.pending + time.delta_secs(), Some(e));
        }
    }
    for e in turns.into_iter().filter_map(|t| t.1) {
        if let Ok((.., mut hair)) = pieces.get_mut(e) {
            hair.turn = true;
        }
    }
    pieces
        .par_iter_mut()
        .for_each(|(_, parent, part, visible, _, mut hair)| {
            let Ok((root, pose, shown, resident)) = roots.get(parent.parent()) else {
                return;
            };
            if *visible == Visibility::Hidden || *shown == Visibility::Hidden || pose.outside {
                hair.head = None;
                hair.pending = 0.;
                return;
            }
            // Whoever talks while the world stands still moves on their own time.
            let awake = pose.direction.awake;
            if paused && !editor.open && !awake {
                return;
            }
            if pose.lod >= 1 && !pose.featured {
                return;
            }
            // Limit vertex uploads in the world while retaining the same
            // 120 Hz solver. Portrait and conversation shots use every frame.
            hair.pending += if awake {
                pose.passed()
            } else {
                time.delta_secs()
            };
            let close = portrait || pose.featured;
            let period = if close {
                0.
            } else if resident.0 == own {
                1. / 30.
            } else if pose.small() {
                1. / 10.
            } else {
                1. / 18.
            };
            if hair.pending + 0.00001 < period || !close && !hair.turn {
                return;
            }
            let elapsed = std::mem::take(&mut hair.pending);
            let head = root.transform_point(part.transform_point(hair.skull));
            let mut air = air_at(root.translation.xz(), t, motor, weather);
            if awake && !editor.open {
                air *= 0.3;
            }
            if editor.open && editor.gust {
                air += root.rotation * Vec3::new(6. + 1.4 * (t * 3.6).sin(), 0.8, -1.);
            }
            let held = root.rotation * part.rotation;
            hair.wear(pose.profile, pose.dress.worn());
            let ground = |p: Vec3| {
                let p = root.transform_point(p);
                let level = motor.map_or(root.translation.y, |m| {
                    m.ground_near(p.x, p.z, root.translation.y)
                });
                (level - root.translation.y) / root.scale.y
            };
            hair.hang(held, &pose.body, close, ground);
            hair.stale |= hair.update(head, held, air, elapsed, t);
            hair.touch(finger(&pose.body));
        });
    for (_, parent, .., id, mut hair) in &mut pieces {
        if let Some(places) = hair.places.take()
            && let Ok((_, mut pose, ..)) = roots.get_mut(parent.parent())
        {
            pose.body.person.body.marks.locks = places;
        }
        if hair.stale
            && let Some(mesh) = meshes.get_mut(&id.0)
        {
            hair.write(mesh);
            hair.stale = false;
        }
    }
}
