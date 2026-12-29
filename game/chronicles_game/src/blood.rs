//! Blood: what soaks into cloth and runs over skin, what drips, lies on the
//! ground and goes into the river.
//!
//! `talk::blade` knows who has been stabbed, where, and how fast it flows.
//! Here that becomes something to see. A stain spreads round the wound in the
//! cloth itself (`cloth`), and on bare skin, on hands and round a mouth in the
//! skin's own shader (`portrait`), where it runs as tears do (`rill`). It is
//! thrown as well, on the ground and on whoever holds the knife (`spray`).
//! What the cloth cannot hold drips, and
//! once they lie there a pool grows under them that follows the ground
//! (`pool`). From a pool near water a thread runs down to it, and the water
//! carries a red cloud away.
//!
//! Only blood is shown, and nothing of what lies under the skin. None of it
//! is kept in a save, and where nobody bleeds none of it costs anything.
use super::*;
use chronicles_motion::{
    bone,
    math::{unit, wander},
    together::BLADE,
};
use talk::blade::{Blade, Cut};

#[path = "blood/knife.rs"]
mod knife;
#[path = "blood/liquid.rs"]
pub mod liquid;
#[path = "blood/pool.rs"]
mod pool;
#[path = "blood/rill.rs"]
mod rill;
#[path = "blood/spray.rs"]
mod spray;
use liquid::Blood;
use pool::{Pool, Sheet};
use rill::Rill;
use std::f32::consts::FRAC_PI_2;

/// Cubic metres a second out of a wound that flows as fast as any can.
const RATE: f32 = 0.000_29;
/// Drops and marks there can be at a time, and seconds a mark stays.
const DROPS: usize = 300;
const MARKS: usize = 300;
const STAYS: f32 = 420.;
/// Nobody sees a drop from farther off than this.
const SEEN: f32 = 26.;
/// Clouds in the water, as many as its shader knows.
pub const PUFFS: usize = 24;

/// A cloud of blood in the water.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub at: Vec2,
    pub wide: f32,
    pub much: f32,
    age: f32,
}

/// What a skin shows of it, row by row, for [`portrait::Living::blood`].
pub type Rows = [Vec4; 14];
/// And what a cloth does, for [`cloth::Woven::stain`].
type Stains = [Vec4; 9];

/// What is on one of them.
#[derive(Clone, Debug, Default)]
struct Bled {
    /// How much has come out of each wound, in seconds at its fastest.
    out: Vec<f32>,
    /// How far each stain has run down, in metres.
    run: Vec<f32>,
    mouth: f32,
    /// How it runs from the mouth: from its corner and over the lip while they
    /// stand, and from then on whichever way is down.
    rills: [Rill; 3],
    way: Vec2,
    clock: f64,
    /// What has been thrown at them: on the front of them, and on the arm
    /// that is nearest to it.
    flecks: [f32; 2],
    /// How bloody each hand is.
    hands: [f32; 2],
    /// Under each sole, and where that trod last.
    soles: [f32; 2],
    trod: [Vec3; 2],
    /// Drops that are due.
    due: f32,
    cloth: Option<Handle<cloth::Cloth>>,
    worn: Stains,
}

/// What everything here is made of.
struct Art {
    wet: Handle<Blood>,
    drop: Handle<Mesh>,
    marks: [Handle<Mesh>; 4],
    specks: [Handle<Mesh>; 4],
    sole: Handle<Mesh>,
    knife: knife::Forged,
}

/// A knife that is held, or that lies where it was dropped.
struct Held {
    entity: Entity,
    at: Transform,
    /// Seconds since it was let go, and how fast it falls.
    free: Option<f32>,
    speed: f32,
    bloody: bool,
}

/// All the blood there is outside of people.
#[derive(Resource, Default)]
pub struct Spilt {
    pub murk: Vec<Puff>,
    bled: Vec<Bled>,
    pools: Vec<(Pool, Entity, Handle<Mesh>, usize)>,
    marks: std::collections::VecDeque<(Entity, f32)>,
    drops: usize,
    clock: f32,
    shed: u64,
    origin: IVec2,
    knife: Option<Held>,
    art: Option<Art>,
}

impl Spilt {
    fn plain(&self) -> bool {
        self.murk.is_empty()
            && self.pools.is_empty()
            && self.marks.is_empty()
            && self.knife.is_none()
            && self.drops == 0
            && self
                .bled
                .iter()
                .all(|b| b.out.is_empty() && b.hands == [0.; 2])
    }

    /// Something red goes into the water.
    fn clouds(&mut self, at: Vec2, much: f32) {
        if let Some(p) = self
            .murk
            .iter_mut()
            .find(|p| p.age < 1.5 && p.at.distance(at) < 0.9)
        {
            p.much = (p.much + much).min(1.);
            return;
        }
        if self.murk.len() == PUFFS {
            self.murk.remove(0);
        }
        self.murk.push(Puff {
            at,
            wide: 0.24,
            much: much.min(1.),
            age: 0.,
        });
    }

    /// The clouds as the water's shader takes them.
    pub fn rows(&self) -> [Vec4; PUFFS] {
        let mut rows = [Vec4::ZERO; PUFFS];
        for (row, p) in rows.iter_mut().zip(&self.murk) {
            *row = Vec4::new(p.at.x, p.at.y, p.wide, p.shown());
        }
        rows
    }
}

/// How long a cloud can be seen, in seconds.
const LASTS: f32 = 46.;

impl Puff {
    fn shown(&self) -> f32 {
        let thin = (0.55 / self.wide).min(1.);
        self.much * thin * (1. - self.age / LASTS).clamp(0., 1.) * (self.age / 0.8).min(1.)
    }
}

/// A drop in the air.
#[derive(Component)]
pub struct Drip {
    speed: Vec3,
    size: f32,
    age: f32,
    /// Above this it is in the air for sure, and nobody asks for the ground.
    clear: f32,
}

/// The parts of a knife.
#[derive(Component)]
pub struct Bloodied;

impl Bled {
    /// Goes on by `dt`. Gives how much comes out of each wound, 0 to 1, and
    /// how big a drop is that falls from the chin.
    fn step(
        &mut self,
        cuts: &[Cut],
        seed: u64,
        (alive, lies): (bool, bool),
        dt: f32,
    ) -> (Vec<f32>, Option<f32>) {
        self.out.resize(cuts.len(), 0.);
        self.run.resize(cuts.len(), 0.);
        let mut all = Vec::with_capacity(cuts.len());
        let mut mouth = 0.;
        for (k, c) in cuts.iter().enumerate() {
            let f = c.flow(alive);
            self.out[k] += f * dt;
            let long = 0.50 * (1. - (-self.out[k] / 5.).exp());
            if !lies {
                self.run[k] = self.run[k].max(long);
            }
            all.push(f);
            if c.inward {
                // It takes a while to come up, and comes in gulps.
                let t = c.age - 0.9;
                let gulp = 0.5 + 0.5 * (t * 1.9).sin();
                let ebbs = if alive { 1. } else { (-dt).exp() * 0.25 };
                mouth = f32::max(mouth, (t / 0.8).clamp(0., 1.) * gulp * ebbs);
            }
        }
        self.mouth = (self.mouth + 0.9 * mouth * dt).min(1.);
        self.clock += f64::from(dt);
        let mut falls = None;
        if self.mouth > 0. {
            let much = mouth * self.mouth.sqrt();
            let feeds = if lies {
                [0., 0., much]
            } else {
                [much, 0.55 * much, 0.]
            };
            for (k, end) in RUNS.into_iter().enumerate() {
                let own = seed ^ (0xb1 << k);
                let falling = self.rills[k].step(own, self.clock, feeds[k], end, dt);
                // On the ground it only runs on into the hair.
                falls = falls.or(falling.filter(|_| !lies));
            }
        }
        (all, falls)
    }

    /// The side of the mouth it runs from.
    fn side(&self, seed: u64) -> f32 {
        if unit(seed, 21) < 0.5 { -1. } else { 1. }
    }

    fn stains(&self, at: impl Fn(usize) -> Vec3, seed: u64) -> Stains {
        let mut rows = [Vec4::ZERO; 9];
        // The last three are the ones that still grow.
        let from = self.out.len().saturating_sub(3);
        for (i, k) in (from..self.out.len()).enumerate() {
            let out = self.out[k];
            let wide = 0.010 + 0.135 * (1. - (-out / 4.2).exp()) + 0.0035 * out.min(12.);
            let run = (self.run[k] + wide).max(wide);
            let step = |v: f32| (v * 500.).round() / 500.;
            rows[2 * i] = at(k).extend(step(wide));
            rows[2 * i + 1] = Vec4::new(step(run), 1., unit(seed, 30 + k as u64) * 9., 0.);
        }
        rows
    }
}

/// How far it runs from the corner of the mouth, over the lip, and over the
/// cheek of somebody who lies there, in millimetres.
const RUNS: [f32; 3] = [45., 38., 66.];

/// A splash seen from above: a ragged round with a few arms.
pub(crate) fn splash(seed: u64) -> Mesh {
    let mut out = Sheet::default();
    const N: usize = 26;
    let tint = Vec3::new(0.110, 0.0045, 0.0042);
    let ring: Vec<Vec3> = (0..N)
        .map(|k| {
            let a = TAU * k as f32 / N as f32;
            let arm = unit(seed, k as u64 / 2).powi(5) * f32::from(u8::from(k % 2 == 0));
            let r = 0.72 + 0.20 * unit(seed, 50 + k as u64) + 0.75 * arm;
            Vec3::new(r * a.cos(), 0., r * a.sin())
        })
        .collect();
    let mut faces = Vec::new();
    let mid = out.point(Vec3::Y * 0.07, Vec3::Y, 0.55 * tint);
    for p in &ring {
        let n = (Vec3::Y + 0.30 * p.normalize()).normalize();
        let a = out.point(*p * 0.72 + Vec3::Y * 0.07, n, 0.7 * tint);
        let n = (Vec3::Y + 1.1 * p.normalize()).normalize();
        faces.push([a, out.point(*p, n, tint)]);
    }
    for k in 0..N {
        let ([a, b], [c, d]) = (faces[k], faces[(k + 1) % N]);
        out.face(&[mid, a, c]);
        out.face(&[a, b, d, c]);
    }
    out.mesh()
}

/// What a boot leaves: the ball of the foot and the heel, toward z.
fn tread() -> Mesh {
    let mut out = Sheet::default();
    let tint = Vec3::new(0.105, 0.0048, 0.0045);
    for (z, wide, long) in [(0.055, 0.046, 0.078), (-0.085, 0.034, 0.040)] {
        let ring: Vec<u32> = (0..18)
            .map(|k| {
                let a = TAU * k as f32 / 18.;
                let worn = 0.90 + 0.13 * unit(77, k + (z * 1000.) as u64);
                let at = Vec3::new(wide * a.cos() * worn, 0., z + long * a.sin() * worn);
                out.point(at, Vec3::Y, tint)
            })
            .collect();
        out.face(&ring);
    }
    out.mesh()
}

impl Art {
    fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        liquids: &mut Assets<Blood>,
    ) -> Self {
        Self {
            wet: liquids.add(liquid::wet()),
            drop: meshes.add(
                Sphere::new(1.)
                    .mesh()
                    .ico(2)
                    .expect("few enough")
                    .with_inserted_attribute(
                        Mesh::ATTRIBUTE_COLOR,
                        vec![[0.40, 0.010, 0.008, 1.]; 92],
                    ),
            ),
            marks: [0, 1, 2, 3].map(|k| meshes.add(splash(0xb100d + k))),
            specks: [0, 1, 2, 3].map(|k| meshes.add(spray::specks(0x5bec + k))),
            sole: meshes.add(tread()),
            knife: knife::Forged::new(meshes, materials),
        }
    }
}

/// Everything of a person that blood can be on.
type Piece<'a> = (&'a Part, Option<&'a mut MeshMaterial3d<cloth::Cloth>>);

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn bleed(
    mut commands: Commands,
    mut spilt: ResMut<Spilt>,
    blade: Option<Res<Blade>>,
    control: Option<Res<direct::Control>>,
    session: Res<SimulationSession>,
    time: Res<Time>,
    cast: Res<Cast>,
    cameras: Query<
        &Transform,
        (
            water_view::mirror::MainCamera,
            Without<Drip>,
            Without<Pose>,
            Without<Held3>,
        ),
    >,
    mut roots: Query<(&ResidentVisual, &mut Pose, &Children), Without<Drip>>,
    mut pieces: Query<Piece>,
    mut drops: Query<(Entity, &mut Transform, &mut Drip), Without<Camera3d>>,
    mut held: Query<&mut Transform, (With<Held3>, Without<Drip>, Without<Pose>)>,
    mut bloodied: Query<&mut Visibility, With<Bloodied>>,
    (mut meshes, mut materials, mut liquids, mut cloths): (
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<Blood>>,
        ResMut<Assets<cloth::Cloth>>,
    ),
) {
    let (Some(blade), Some(control)) = (blade, control) else {
        return;
    };
    let quiet = blade.strike.is_none() && (0..roster::len()).all(|i| blade.cuts(i).is_empty());
    if quiet && spilt.plain() {
        return;
    }
    let spilt = &mut *spilt;
    if spilt.origin != control.origin {
        // The whole scene has moved on, far from all of this.
        for (_, e, ..) in spilt.pools.drain(..) {
            commands.entity(e).despawn();
        }
        for (e, _) in spilt.marks.drain(..) {
            commands.entity(e).despawn();
        }
        if let Some(k) = spilt.knife.take() {
            commands.entity(k.entity).despawn();
        }
        spilt.murk.clear();
        spilt.origin = control.origin;
    }
    let engine = &session.0;
    let dt = if engine.is_paused() {
        0.
    } else {
        time.delta_secs().min(0.05)
    };
    let art = spilt
        .art
        .take()
        .unwrap_or_else(|| Art::new(&mut meshes, &mut materials, &mut liquids));
    let eye = cameras.iter().next().map(|t| t.translation);
    let near = |p: Vec3| eye.is_none_or(|e| e.distance(p) < SEEN);
    let ground = |p: Vec2| {
        let floor = control.floor(p.x, p.y, false);
        (floor, control.floor(p.x, p.y, true) - floor)
    };
    let mut fresh: Vec<(Vec3, Vec3, f32)> = Vec::new();
    let mut armed = None;
    // Whoever is hit by what flies about.
    let mut spines: Vec<[Vec3; 2]> = Vec::new();

    for (who, mut pose, children) in &mut roots {
        let Some(i) = roster::index_of(&who.0) else {
            continue;
        };
        if spilt.bled.len() <= i {
            spilt
                .bled
                .resize_with(roster::len().max(i + 1), Bled::default);
        }
        let cuts = blade.cuts(i);
        let seed = pose.profile.seed;
        let mut b = std::mem::take(&mut spilt.bled[i]);
        let strike = blade.strike.filter(|s| s.who[0] == i);
        if let Some(s) = strike {
            if !s.with_axe {
                armed = Some((pose.knife(), s));
            }
            if s.hit() {
                b.flecks[0] = b.flecks[0].max(0.30);
                b.flecks[1] = b.flecks[1].max(0.55);
            }
            if s.age > s.times.pulls + 0.1 {
                b.flecks[0] = (b.flecks[0] + 2. * dt).min(0.62);
                b.flecks[1] = (b.flecks[1] + 3. * dt).min(1.);
            }
            if s.age > s.times.pulls {
                b.hands[0] = b.hands[0].max(0.85);
            }
        }
        if (cuts.is_empty() && b.hands == [0.; 2] && b.out.is_empty() && spilt.pools.is_empty())
            || pose.buried()
        {
            if !b.out.is_empty() || b.hands != [0.; 2] || b.flecks != [0.; 2] {
                clean(&mut b, &mut pose, children, &mut pieces, &cast);
            }
            spilt.bled[i] = b;
            continue;
        }
        if cuts.is_empty() && !b.out.is_empty() {
            // Healed, or another world.
            clean(&mut b, &mut pose, children, &mut pieces, &cast);
        }
        if !cuts.is_empty() || strike.is_some() {
            spines.push([bone::PELVIS, bone::NECK].map(|k| pose.joint(k)));
        }
        if cuts.iter().any(|c| c.out.is_some()) {
            b.flecks[0] = b.flecks[0].max(0.45);
        }
        let alive = identity::alive(engine, &who.0);
        let down = pose.direction.down;
        let lies = down.is_some_and(|d| d.age > 1.1 && d.up.is_none());
        let (flows, falls) = b.step(cuts, seed, (alive, lies), dt);
        let wounds: Vec<_> = cuts.iter().map(|c| pose.wound(c.place)).collect();

        // Hands that hold a wound are red soon.
        let palms = [0, 1].map(|k| pose.palm(k));
        for (k, palm) in palms.iter().enumerate() {
            for (c, w) in cuts.iter().zip(&wounds) {
                if c.age > 0.5 && palm.distance(w.0) < 0.17 {
                    b.hands[k] = (b.hands[k] + 0.9 * dt).min(1.);
                }
            }
            b.hands[k] = (b.hands[k] - dt / 400.).max(0.);
        }

        // What the cloth does not hold.
        for ((c, w), f) in cuts.iter().zip(&wounds).zip(&flows) {
            let (at, out) = (w.0, w.1);
            let under = Vec2::new(at.x, at.z);
            let share = if lies {
                1.
            } else {
                // The first of it is soaked up.
                0.30 * (c.age / 5.).min(1.)
            };
            let volume = RATE * f * share * dt;
            let (floor, water) = ground(under);
            if water > 0.06 && at.y < floor + water + 1.1 {
                spilt.clouds(under, 60. * f * dt / 24.);
            } else if volume > 0. {
                let k = spilt.pools.iter().position(|p| p.0.holds(under));
                let k = k.unwrap_or_else(|| {
                    if spilt.pools.len() == 8 {
                        let (_, e, ..) = spilt.pools.remove(0);
                        commands.entity(e).despawn();
                    }
                    let mesh = meshes.add(Pool::new(under, seed).mesh(seed, &ground));
                    let e = commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(art.wet.clone()),
                        Transform::default(),
                        bevy::pbr::NotShadowCaster,
                        bevy::render::view::NoFrustumCulling,
                        Name::new("Blood"),
                    ));
                    let pool = Pool::new(under, seed ^ spilt.shed);
                    spilt.pools.push((pool, e.id(), mesh, i));
                    spilt.pools.len() - 1
                });
                // Under somebody on their feet it drips here and there.
                let own = |k| 0.5 * wander(seed, k, f64::from(c.age), 0.8);
                let wide = if lies { 0.05 } else { 0.16 };
                let to = under + wide * Vec2::new(own(70), own(71));
                spilt.pools[k].0.pour(to, volume);
            }
            // Some only drips, and some is thrown.
            let (rate, hard) = spray::thrown(c, alive, lies);
            let share = rate / (rate + 7. * f).max(1e-3);
            b.due += (rate + 7. * f) * dt;
            while b.due > 1. {
                b.due -= 1.;
                spilt.shed += 1;
                let draw = |k: u64| unit(seed ^ spilt.shed, 80 + k);
                let (speed, size) = if draw(9) < share {
                    spray::drop(out, hard, draw)
                } else {
                    (0.10 * draw(0) * out, 0.0016 + 0.0024 * draw(4).powi(2))
                };
                // Not all of them in one place, though they came in one frame.
                let since = draw(8) * dt;
                fresh.push((at + out * 0.02 + speed * since, speed, size));
            }
        }
        if let Some(size) = falls {
            fresh.push((pose.chin(b.side(seed)), Vec3::ZERO, 0.001 * size));
        }
        // It runs off the fingers too, slower and slower.
        for k in 0..2 {
            if b.hands[k] > 0.45 && alive && !lies {
                let slows = (b.hands[k] - 0.45) * 1.5;
                let was = (b.clock * f64::from(slows)).floor();
                if ((b.clock + f64::from(dt)) * f64::from(slows)).floor() > was {
                    let tip = pose.joint(bone::finger(k, 2, 2));
                    fresh.push((tip, Vec3::ZERO, 0.0021));
                }
            }
        }

        // Who treads in it takes it along.
        for k in 0..2 {
            let foot = pose.joint(bone::of(k, bone::FOOT));
            let toe = pose.joint(bone::of(k, bone::TOE));
            let sole = foot.lerp(toe, 0.55);
            let at = Vec2::new(sole.x, sole.z);
            let (floor, water) = ground(at);
            if sole.y > floor + 0.11 || lies {
                continue;
            }
            if spilt.pools.iter().any(|p| p.0.depth(at) > 0.0012) {
                b.soles[k] = 1.;
                b.trod[k] = sole;
            } else if water > 0.02 {
                b.soles[k] = 0.;
            } else if b.soles[k] > 0.16 && b.trod[k].distance(sole) > 0.34 {
                b.trod[k] = sole;
                let ahead = (toe - foot).with_y(0.).normalize_or(Vec3::Z);
                let turn = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
                let size = Vec3::new(b.soles[k].sqrt(), 1., 0.55 + 0.45 * b.soles[k]);
                b.soles[k] *= 0.74;
                let at = Vec3::new(sole.x, floor + 0.0035, sole.z);
                let e = commands.spawn((
                    Mesh3d(art.sole.clone()),
                    MeshMaterial3d(art.wet.clone()),
                    Transform::from_translation(at)
                        .with_rotation(level(&ground, at) * turn)
                        .with_scale(size),
                    bevy::pbr::NotShadowCaster,
                ));
                spilt.marks.push_back((e.id(), 0.));
            }
        }

        show(
            &mut b,
            &mut pose,
            (&wounds, palms),
            children,
            &mut pieces,
            &mut cloths,
            &cast,
            lies,
        );
        spilt.bled[i] = b;
    }

    // The knife.
    match armed {
        Some((at, s)) => {
            let bloody = s.age > s.times.pulls;
            let k = spilt.knife.get_or_insert_with(|| Held {
                entity: forge(&mut commands, &art, at),
                at,
                free: None,
                speed: 0.,
                bloody: false,
            });
            if k.free.take().is_some() {
                k.bloody = false;
            }
            k.at = at;
            k.speed = 0.;
            k.bloody |= bloody;
        }
        None => {
            if let Some(k) = &mut spilt.knife {
                let t = k.free.get_or_insert(0.);
                *t += dt;
                let gone = *t > 110.;
                let p = Vec2::new(k.at.translation.x, k.at.translation.z);
                let floor = ground(p).0 + 0.012;
                if k.at.translation.y > floor {
                    k.speed += 9.81 * dt;
                    k.at.translation.y = (k.at.translation.y - k.speed * dt).max(floor);
                    // It turns over once on the way and comes to lie flat.
                    let flat = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(FRAC_PI_2);
                    let left = ((k.at.translation.y - floor) / 0.5).clamp(0., 1.);
                    let t = 1. - (left * 9. * dt).exp().recip();
                    let t = if left == 0. { 1. } else { t };
                    k.at.rotation =
                        k.at.rotation
                            .slerp(level(&ground, k.at.translation) * flat, t);
                }
                if gone {
                    commands.entity(k.entity).despawn();
                    spilt.knife = None;
                }
            }
        }
    }
    if let Some(k) = &spilt.knife {
        if let Ok(mut t) = held.get_mut(k.entity) {
            *t = k.at;
        }
        for mut v in &mut bloodied {
            let to = if k.bloody {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            v.set_if_neq(to);
        }
    }

    // Drops fall and leave their marks.
    spilt.drops = 0;
    for (e, mut t, mut d) in &mut drops {
        d.speed.y -= 9.81 * dt;
        d.age += dt;
        // The air holds up what is small.
        let slows = (-dt * 0.0009 / d.size).exp();
        d.speed.x *= slows;
        d.speed.z *= slows;
        t.translation += d.speed * dt;
        // Thrown, it is drawn out into threads before it is drops.
        let young = (1. - d.age / 0.22).max(0.);
        let quick = d.speed.length();
        let long = (1. + (0.22 + 2.4 * young) * quick).min(2.2 + 6. * young);
        t.rotation = Quat::from_rotation_arc(Vec3::Y, d.speed.normalize_or(Vec3::NEG_Y));
        t.scale = d.size * Vec3::new(1. / long.sqrt(), long, 1. / long.sqrt());
        let p = t.translation;
        let at = Vec2::new(p.x, p.z);
        if d.age > 0.09 && quick > 0.4 && spines.iter().any(|s| spray::caught(p, *s)) {
            commands.entity(e).despawn();
            continue;
        }
        if p.y > d.clear {
            spilt.drops += 1;
            continue;
        }
        let (floor, water) = ground(at);
        d.clear = floor + water.max(0.) + 0.30;
        if p.y > floor + water.max(0.) {
            spilt.drops += 1;
            continue;
        }
        commands.entity(e).despawn();
        if water > 0.03 {
            spilt.clouds(at, 0.05);
        } else if !spilt.pools.iter().any(|p| p.0.depth(at) > 0.001) {
            spilt.shed += 1;
            let own = unit(spilt.shed, 3);
            let wide = d.size * (3.2 + 2.6 * own + 0.5 * d.speed.length());
            let at = Vec3::new(p.x, floor + 0.0025, p.z);
            // One that comes in at a slant is drawn out.
            let slant = d.speed.with_y(0.).length() / d.speed.length().max(0.1);
            let way = d.speed.x.atan2(d.speed.z);
            // One of the fine ones stands for all that came down with it.
            let many = slant > 0.12 && d.size < 0.0019;
            let k = (own * 3.99) as usize;
            let (mesh, size) = if many {
                let s = 0.7 + 0.6 * unit(spilt.shed, 4);
                (&art.specks[k], Vec3::new(s, 1., s * (0.8 + 0.9 * slant)))
            } else {
                let size = Vec3::new(wide, 0.02, wide * (1. + 1.6 * slant));
                (&art.marks[k], size)
            };
            let e = commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(art.wet.clone()),
                Transform::from_translation(at)
                    .with_rotation(level(&ground, at) * Quat::from_rotation_y(way))
                    .with_scale(size),
                bevy::pbr::NotShadowCaster,
            ));
            spilt.marks.push_back((e.id(), 0.));
        }
    }
    for (at, speed, size) in fresh {
        if spilt.drops >= DROPS || !near(at) {
            break;
        }
        spilt.drops += 1;
        commands.spawn((
            Drip {
                speed,
                size,
                age: 0.,
                clear: f32::INFINITY,
            },
            Mesh3d(art.drop.clone()),
            MeshMaterial3d(art.wet.clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
            bevy::pbr::NotShadowCaster,
        ));
    }
    for m in &mut spilt.marks {
        m.1 += dt;
    }
    while spilt.marks.len() > MARKS || spilt.marks.front().is_some_and(|m| m.1 > STAYS) {
        let (e, _) = spilt.marks.pop_front().expect("there is one");
        commands.entity(e).despawn();
    }

    // Pools run ten times a second.
    spilt.clock += dt;
    if spilt.clock >= 0.1 {
        spilt.clock = (spilt.clock - 0.1).min(0.1);
        let mut into = Vec::new();
        spilt.pools.retain_mut(|(pool, e, mesh, i)| {
            if pool.age > STAYS {
                commands.entity(*e).despawn();
                return false;
            }
            let seed = *i as u64 ^ 0x9001;
            if pool.runs(seed, &ground) {
                meshes.insert(mesh.id(), pool.mesh(seed, &ground));
            }
            let end = pool.thread.as_ref().and_then(pool::Thread::arrived);
            if let Some(p) = end.filter(|_| pool.age < 150.) {
                into.push((Vec2::new(p.x, p.z), 0.055));
            }
            if pool.lost > 0. {
                let much = 900. * std::mem::take(&mut pool.lost);
                into.push((pool.shore, much.min(0.2)));
            }
            true
        });
        for (at, much) in into {
            spilt.clouds(at, much);
        }
    }
    for p in &mut spilt.murk {
        let flow = water_view::stream(&control, p.at);
        p.at += flow * dt;
        p.age += dt;
        p.wide += (0.030 + 0.075 * flow.length()) * dt;
    }
    spilt.murk.retain(|p| p.age < LASTS);
    spilt.art = Some(art);
}

/// How the ground lies at a place.
fn level(ground: pool::Ground, at: Vec3) -> Quat {
    let h = |x: f32, z: f32| ground(Vec2::new(at.x + x, at.z + z)).0;
    let n = Vec3::new(h(-0.1, 0.) - h(0.1, 0.), 0.2, h(0., -0.1) - h(0., 0.1));
    Quat::from_rotation_arc(Vec3::Y, n.normalize())
}

/// The root of a knife.
#[derive(Component)]
pub struct Held3;

fn forge(commands: &mut Commands, art: &Art, at: Transform) -> Entity {
    let k = &art.knife;
    let layers = RenderLayers::layer(0).with(1);
    commands
        .spawn((Held3, at, Visibility::default(), Name::new("Knife")))
        .with_children(|all| {
            for mesh in &k.steel {
                all.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(k.metal.clone()),
                    layers.clone(),
                ));
            }
            all.spawn((
                Mesh3d(k.grip.clone()),
                MeshMaterial3d(k.wood.clone()),
                layers.clone(),
            ));
            all.spawn((
                Bloodied,
                Mesh3d(k.blood.clone()),
                MeshMaterial3d(art.wet.clone()),
                Visibility::Hidden,
                layers.clone(),
            ));
        })
        .id()
}

/// Takes it all off somebody again.
fn clean(
    b: &mut Bled,
    pose: &mut Pose,
    children: &Children,
    pieces: &mut Query<Piece>,
    cast: &Cast,
) {
    for c in children.iter() {
        let Ok((part, cloth)) = pieces.get_mut(c) else {
            continue;
        };
        if let (Part::Wear | Part::Waist, Some(mut m)) = (part, cloth) {
            m.0 = cast.cloth.clone();
        }
    }
    pose.tears.blood = default();
    pose.sight.dim = 0.;
    *b = Bled::default();
}

/// Tells cloth, skin and eyes what is on them.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // One person with all they wear.
fn show(
    b: &mut Bled,
    pose: &mut Pose,
    (wounds, palms): (&[(Vec3, Vec3, Vec3)], [Vec3; 2]),
    children: &Children,
    pieces: &mut Query<Piece>,
    cloths: &mut Assets<cloth::Cloth>,
    cast: &Cast,
    lies: bool,
) {
    let seed = pose.profile.seed;
    let mut worn = b.stains(|k| wounds[k].2, seed);
    if b.flecks != [0.; 2] {
        // On the breast, and on the arm that held the knife.
        let rest = &pose.body.person.body.skeleton.rest;
        let arm = rest[bone::of(0, bone::FOREARM)].lerp(rest[bone::of(0, bone::HAND)], 0.5);
        let front = pose.wound(chronicles_motion::ail::Place::Belly).2 + Vec3::Y * 0.10;
        let step = |v: f32| (v * 32.).round() / 32.;
        worn[6] = front.extend(0.40);
        worn[7] = arm.extend(0.30);
        worn[8] = Vec4::new(
            step(b.flecks[0]),
            step(b.flecks[1]),
            9. * unit(seed, 33),
            0.,
        );
    }
    if worn != b.worn {
        let handle = b.cloth.get_or_insert_with(|| {
            let plain = cloths.get(&cast.cloth).expect("everybody wears it").clone();
            cloths.add(plain)
        });
        if let Some(m) = cloths.get_mut(&*handle) {
            m.extension.stain = worn;
        }
        b.worn = worn;
    }
    let dead = pose.direction.down.and_then(|d| d.dead);
    let dim = dead.map_or(0., |t| ((t / 7.).min(1.) * 32.).round() / 32.);
    // `pupil` clouds the eyes.
    pose.sight.dim = dim;
    for c in children.iter() {
        let Ok((part, cloth)) = pieces.get_mut(c) else {
            continue;
        };
        if let (Part::Wear | Part::Waist, Some(mut m), Some(own)) = (part, cloth, &b.cloth)
            && m.0 != *own
        {
            m.0 = own.clone();
        }
    }

    // Which way is down on the face, once they lie there.
    let place = pose.body.place();
    let head = Quat::from_rotation_y(place.facing) * pose.body.head().rotation;
    let down = head.inverse() * Vec3::NEG_Y;
    if lies && b.rills[2].reach < 1. {
        b.way = Vec2::new(down.x, down.y + 0.12).normalize_or(Vec2::NEG_Y);
    }
    let side = if lies && b.rills[0].reach < 3. && b.way.x.abs() > 0.2 {
        b.way.x.signum()
    } else {
        b.side(seed)
    };
    let scale = place.scale;
    let mut rows: Rows = default();
    rows[0] = Vec4::new(b.mouth, b.rills[0].reach, side, 1. + 7. * unit(seed, 22));
    rows[1] = Vec4::new(b.rills[2].reach, b.way.x, b.way.y, 0.8 * b.flecks[0]);
    for k in 0..2 {
        rows[2 + k] = palms[k].extend(b.hands[k] * scale);
    }
    let from = wounds.len().saturating_sub(3);
    for (i, k) in (from..wounds.len()).enumerate() {
        let wide = 0.008 + 0.050 * (1. - (-b.out[k] / 5.).exp());
        rows[4 + 2 * i] = wounds[k].0.extend(wide * scale);
        let run = Vec3::NEG_Y * (b.run[k] * 0.55 * scale);
        let run = run - wounds[k].1 * run.dot(wounds[k].1);
        rows[5 + 2 * i] = run.extend(0.012 * scale);
    }
    let fresh = b.rills.iter().map(|r| r.fresh).fold(0., f32::max);
    for (row, r) in rows[10..].iter_mut().zip(&b.rills) {
        *row = r.row();
    }
    let round = |v: f32| (v * 32.).round() / 32.;
    rows[13] = Vec4::new(b.rills[1].reach, round(fresh), round(b.flecks[1]), 0.);
    pose.tears.blood = rows;
}

#[cfg(test)]
#[path = "blood/tests.rs"]
mod tests;
