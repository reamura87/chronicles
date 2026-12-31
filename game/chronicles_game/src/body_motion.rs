//! The living body of a figure. How people stand, walk, laugh and hide
//! their faces belongs to `chronicles_motion`; here a body gets the build of
//! its resident, the ground it stands on, its time and its clothes.
use super::*;
use bevy::render::mesh::VertexAttributeValues;
use chronicles_motion::{
    bone,
    gait::Way,
    marks::{Marks, Sheet},
    math::{Spring, turn},
    person::{Ask, Person},
    rig::Skeleton,
    skirt::{Cloth, Skirt},
    together::{Common, Partner, Plan, With},
};

/// The longest step a body takes at once. Longer frames are cut up.
const STEP: f32 = 1. / 45.;
/// Nobody runs faster. What goes beyond it carries the body along.
const FASTEST: f32 = 3.2;

/// Where a figure is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Place {
    pub root: Vec3,
    pub facing: f32,
    pub scale: f32,
}

impl Place {
    /// A point of the figure's own space, in the world.
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.root + Quat::from_rotation_y(self.facing) * (p * self.scale)
    }
}

/// How a body got from its last place to this one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Travel {
    /// On its own feet.
    #[default]
    Afoot,
    /// Standing in something that moves, or put somewhere else.
    Carried,
    /// Walking on the spot at so many metres a second, for the studio.
    OnTheSpot(f32),
}

pub(super) struct Body {
    pub person: Person,
    place: Place,
    /// Seconds the last frame lasted for this body, and how far it was
    /// carried: what it wears comes along.
    passed: f32,
    carried: Vec3,
    /// The head's way from its place at rest, as somebody carrying a camera
    /// follows it and as they turn the camera after it.
    lean: [Spring<Vec3>; 2],
    /// Not yet put on the ground.
    fresh: bool,
    /// Has got to its feet away from where it stood, and how far that is.
    pub rose: Option<Vec3>,
}

impl Body {
    pub fn new(p: Profile, skin: &Paint, root: Vec3) -> Self {
        Self::with(p, fitted(p, skin), root)
    }

    /// The same with the joints and touching places measured before.
    pub fn with(p: Profile, (skeleton, marks): (Skeleton, Marks), root: Vec3) -> Self {
        let place = Place {
            root,
            facing: 0.,
            scale: p.scale(),
        };
        let level = root.y;
        let person = Person::new(
            skeleton,
            marks,
            p.seed,
            &Way {
                dt: 0.,
                root,
                facing: 0.,
                scale: place.scale,
                ground: &|_, _| level,
            },
        );
        Self {
            person,
            place,
            passed: 0.,
            carried: Vec3::ZERO,
            lean: Default::default(),
            fresh: true,
            rose: None,
        }
    }

    /// Takes on the build of an edited profile. `skin` is given when it was
    /// made anew; else the touching places stay as they were measured.
    pub fn refit(&mut self, p: Profile, skin: Option<&Paint>) {
        self.fit(match skin {
            Some(m) => fitted(p, m),
            None => (skeleton(p), self.person.body.marks.clone()),
        });
    }

    /// Takes on a build that was measured before.
    pub fn fit(&mut self, (skeleton, mut marks): (Skeleton, Marks)) {
        // Those of the hair come with the hair.
        marks.locks = self.person.body.marks.locks;
        self.person.refit(skeleton, marks);
    }

    /// Goes on by `seconds`. Gives the place of a foot that has just come
    /// down in walking.
    pub fn step(
        &mut self,
        to: Place,
        travel: Travel,
        seconds: f32,
        ask: &Ask,
        ground: &dyn Fn(f32, f32) -> f32,
    ) -> Option<Vec3> {
        let part = self.depart(to, travel, seconds)?;
        let mut landing = None;
        for i in 1..=part.steps {
            let mut at = part.arrive(self, i);
            at.root += self.rose.unwrap_or(Vec3::ZERO);
            self.person.step(at.way(part.dt, ground), ask);
            if let Some(by) = self.person.rose(&at.way(part.dt, ground)) {
                self.rose = Some(by);
                self.place.root += by;
            }
            landing = self.landed().or(landing);
        }
        self.settle(seconds);
        landing
    }

    /// Two who do something with each other go on together, step by step, so
    /// that each always finds the other where they are at that very moment.
    pub fn both(
        mut two: [&mut Self; 2],
        to: [Place; 2],
        travel: [Travel; 2],
        seconds: f32,
        ask: [&Ask; 2],
        (common, plan): (&Common, &Plan),
        ground: &dyn Fn(f32, f32) -> f32,
    ) -> [Option<Vec3>; 2] {
        let mut landing = [None; 2];
        let parts = [0, 1].map(|k| two[k].depart(to[k], travel[k], seconds));
        let [Some(a), Some(b)] = parts else {
            return landing;
        };
        let parts = [a, b];
        for i in 1..=a.steps {
            let at = [0, 1].map(|k| parts[k].arrive(two[k], i));
            let seen = [0, 1].map(|k| two[k].sees(at[k]));
            let left = seconds * a.left(i);
            let common = Common {
                age: common.age - left,
                leave: common.leave.map(|t| t - left),
                changed: common.changed - left,
                ..*common
            };
            for k in 0..2 {
                let with = With {
                    common,
                    part: k,
                    other: &seen[1 - k],
                    plan,
                };
                let way = at[k].way(a.dt, ground);
                two[k].person.step_with(way, ask[k], Some(&with));
                landing[k] = two[k].landed().or(landing[k]);
            }
        }
        for body in two {
            body.settle(seconds);
        }
        landing
    }

    /// Sets out for a new place. None if no time passes on the way: then it
    /// is there already.
    fn depart(&mut self, to: Place, travel: Travel, seconds: f32) -> Option<Stretch> {
        let from = self.place;
        self.place = to;
        self.passed = seconds;
        self.carried = Vec3::ZERO;
        let by = to.root - from.root;
        let spin = turn(from.facing, to.facing);
        let afoot = match travel {
            Travel::Afoot if !self.fresh => {
                by.clamp_length_max(FASTEST * to.scale * seconds.max(1e-4))
            }
            // Whoever is carried goes along step by step.
            Travel::Carried if !self.fresh && by.length() < 0.5 => by,
            _ => Vec3::ZERO,
        };
        self.fresh = false;
        self.carry(by - afoot);
        if seconds <= 0. {
            // It moves without time passing: the feet come along.
            self.carry(afoot);
            if travel == Travel::Carried {
                self.person.spin(to.root, spin);
            }
            return None;
        }
        let steps = (seconds / STEP).ceil().max(1.) as usize;
        Some(Stretch {
            to,
            travel,
            by: afoot,
            spin,
            steps,
            dt: seconds / steps as f32,
        })
    }

    /// The foot that has just come down in walking, where it stands.
    fn landed(&self) -> Option<Vec3> {
        let walker = &self.person.body.walker;
        let side = walker.struck.filter(|_| walker.walking())?;
        Some(walker.feet[side].at)
    }

    fn settle(&mut self, seconds: f32) {
        let head = self.away();
        for (follow, rate) in self.lean.iter_mut().zip([0.9, 2.2]) {
            follow.follow(head, rate, 1., seconds);
        }
    }

    /// This body as somebody else finds it.
    pub fn seen(&self) -> Partner {
        self.sees(self.place)
    }

    fn sees(&self, at: Place) -> Partner {
        self.person.seen(at.root, at.facing, at.scale)
    }

    /// Whether the legs are to run. How soon they do is theirs to say.
    pub fn runs(&mut self, runs: bool) {
        self.person.body.walker.runs = runs;
    }

    /// Where it was drawn last.
    pub fn place(&self) -> Place {
        self.place
    }

    /// The heading nearest to `to` that it can have: it is the feet that
    /// bring a body round.
    pub fn allow(&self, to: f32) -> f32 {
        if self.fresh {
            return to;
        }
        self.person.body.walker.allow(to)
    }

    fn carry(&mut self, by: Vec3) {
        if by != Vec3::ZERO {
            self.person.carry(by);
            self.carried += by;
        }
    }

    /// Where joint `b` carries what lies on it at rest.
    pub fn joint(&self, b: usize) -> Transform {
        let (translation, rotation, scale) =
            self.person.joints().skin(&self.person.body.skeleton, b);
        Transform {
            translation,
            rotation,
            scale,
        }
    }

    pub fn head(&self) -> Transform {
        self.joint(bone::HEAD)
    }

    fn brow(&self) -> Vec3 {
        self.person.body.skeleton.bind[bone::HEAD] + Vec3::new(0., 0.06, 0.02)
    }

    /// Where joint `b` is in the world.
    pub fn at(&self, b: usize) -> Vec3 {
        self.place.point(self.person.joints().all[b].at)
    }

    /// How far the head has gone from its place at rest, in the figure's own
    /// space.
    pub fn away(&self) -> Vec3 {
        self.head().transform_point(self.brow()) - self.brow()
    }

    /// The same, followed as softly as somebody carries a camera.
    pub fn lean(&self) -> Vec3 {
        self.lean[0].x
    }

    /// The same, followed as closely as somebody turns one.
    pub fn track(&self) -> Vec3 {
        self.lean[1].x
    }
}

/// One frame of a body's way, in as many steps as it takes.
#[derive(Clone, Copy)]
struct Stretch {
    to: Place,
    travel: Travel,
    by: Vec3,
    spin: f32,
    steps: usize,
    dt: f32,
}

impl Stretch {
    /// What is still to come after the step `i`, of the whole.
    fn left(&self, i: usize) -> f32 {
        1. - i as f32 / self.steps as f32
    }

    /// Where `body` is after the step `i`. What is not walked is done for it.
    fn arrive(&self, body: &mut Body, i: usize) -> Place {
        let left = self.left(i);
        let at = Place {
            root: self.to.root - self.by * left,
            facing: self.to.facing - self.spin * left,
            ..self.to
        };
        match self.travel {
            Travel::Afoot => {}
            Travel::Carried => {
                // Whatever carries it turns it round as well.
                body.carry(self.by / self.steps as f32);
                body.person.spin(at.root, self.spin / self.steps as f32);
            }
            Travel::OnTheSpot(speed) => {
                let ahead = Vec3::new(at.facing.sin(), 0., at.facing.cos());
                body.carry(ahead * (-speed * at.scale * self.dt));
            }
        }
        at
    }
}

impl Place {
    fn way<'a>(&self, dt: f32, ground: &'a dyn Fn(f32, f32) -> f32) -> Way<'a> {
        Way {
            dt,
            root: self.root,
            facing: self.facing,
            scale: self.scale,
            ground,
        }
    }
}

/// The joints of this resident, moved with the skin by the same sliders.
pub(super) fn skeleton(p: Profile) -> Skeleton {
    let build = body::build(p);
    Skeleton::new(p.broad, |v, arm| {
        let mut v = body::joint(v, f32::from(u8::from(arm)), p);
        v.y = face::height(v.y, p);
        v
    })
    .lived(build.fat - build.thin, build.old, build.limbs())
    .headed(p.head())
    .legged(p.legs())
}

/// The joints of somebody and where hands can lie on them. This takes long.
pub(super) fn fitted(p: Profile, skin: &Paint) -> (Skeleton, Marks) {
    let skeleton = skeleton(p);
    let marks = measure(&skeleton, p, skin);
    (skeleton, marks)
}

/// Finds where hands can lie, on the skin as it is dressed and girded.
fn measure(skeleton: &Skeleton, p: Profile, m: &Paint) -> Marks {
    let trunk = |b: usize| {
        b < bone::CORE
            || [0, 1].into_iter().any(|side| {
                [bone::CLAVICLE, bone::HIP, bone::THIGH]
                    .into_iter()
                    .any(|part| b == bone::of(side, part))
            })
    };
    let worn = &m.sewn.get_or_init(|| Box::new((p, wear::dress(p, m)))).1;
    let mut girdle = Paint::default();
    wear::girdle(&mut girdle, p);
    let faces = |m: &Paint, t: &[u32]| [0, 1, 2].map(|k| Vec3::from(m.xyz[t[k] as usize]));
    let skin = m
        .indices
        .chunks_exact(3)
        .filter(|t| trunk(m.blend[t[0] as usize].main()))
        .map(|t| faces(m, t));
    let worn = [worn, &girdle].into_iter().flat_map(|worn| {
        worn.indices
            .chunks_exact(3)
            .filter(|t| trunk(worn.blend[t[0] as usize].main()))
            .map(|t| faces(worn, t))
    });
    Marks::measure(skeleton, &Sheet::new(skin.chain(worn)))
}

/// Wool that hangs from the belt, a skirt and a cloak. It comes first in the
/// waist's mesh and is written in the space of the figure.
#[derive(Component)]
pub(in super::super) struct Wool {
    net: Skirt,
    cloth: Cloth,
    /// The net as it was last drawn, and whether that has to be done again.
    shown: Vec<Vec3>,
    stale: bool,
    /// Whether it hangs as it was sewn, because nobody is near.
    laid: bool,
    /// Seconds it has not moved on for, and whether it does so now.
    waits: f32,
    turn: bool,
    /// The cloth as it goes into the mesh: which point, where, its normal and
    /// tangent. Kept, so that no frame has to make room for it.
    sheet: Vec<Stitch>,
}

/// A point of the mesh: which, where, its normal and its tangent.
type Stitch = (usize, [f32; 3], [f32; 3], [f32; 4]);

impl Wool {
    pub(super) fn sew(p: Profile, m: &Paint) -> Self {
        let (trunk, lies) = (wear::middle(p), wear::skirt(p));
        let y = wear::tie(p) + 0.021;
        let net = Skirt::new(
            |round, down| lies(round, 1. - down),
            |v| body::worn(&trunk, v, y),
        );
        let cloth = Cloth::new(
            &net,
            wear::hung(p)
                .into_iter()
                .zip(m.xyz.iter().zip(&m.normals))
                .map(|(on, (&at, &normal))| (on, at.into(), normal.into())),
        );
        Self {
            net,
            cloth,
            shown: Vec::new(),
            stale: false,
            laid: false,
            waits: 0.,
            turn: false,
            sheet: Vec::new(),
        }
    }

    /// Where the points of the cloth hang on somebody who stands as they were
    /// drawn.
    #[cfg(test)]
    pub(super) fn hangs(p: Profile, skin: &Paint, waist: &Paint) -> Vec<Vec3> {
        let (skeleton, marks) = fitted(p, skin);
        let joints = chronicles_motion::pose::Pose::rest(&skeleton).joints(&skeleton);
        let mut wool = Self::sew(p, waist);
        let way = Way {
            dt: STEP,
            root: Vec3::ZERO,
            facing: 0.,
            scale: 1.,
            ground: &|_, _| 0.,
        };
        wool.net.step(&skeleton, &marks, &joints, &way);
        let mut hung = Vec::new();
        wool.cloth.over(&wool.net, |_, at, _| hung.push(at));
        hung
    }

    /// Whether it goes down past the knees.
    fn long(&self) -> bool {
        self.net.at_rest().last().is_some_and(|p| p.y < 0.45)
    }

    /// Lays the cloth over the net.
    fn fold(&mut self) {
        let Self {
            net, cloth, sheet, ..
        } = self;
        sheet.clear();
        cloth.over(net, |i, p, n| {
            let n = n.to_array();
            sheet.push((i, p.to_array(), n, Paint::indexed_tangent(n)));
        });
    }

    fn write(&self, mesh: &mut Mesh) {
        let (mut xyz, mut normals, mut tangents) = (None, None, None);
        for (attribute, values) in mesh.attributes_mut() {
            use VertexAttributeValues::{Float32x3, Float32x4};
            let id = attribute.id;
            match values {
                Float32x3(v) => {
                    if id == Mesh::ATTRIBUTE_POSITION.id {
                        xyz = Some(v);
                    } else if id == Mesh::ATTRIBUTE_NORMAL.id {
                        normals = Some(v);
                    }
                }
                Float32x4(v) if id == Mesh::ATTRIBUTE_TANGENT.id => tangents = Some(v),
                _ => {}
            }
        }
        if let (Some(xyz), Some(normals), Some(tangents)) = (xyz, normals, tangents) {
            for &(i, p, n, t) in &self.sheet {
                (xyz[i], normals[i], tangents[i]) = (p, n, t);
            }
        }
    }
}

/// Whether somebody's hips are well below where they stand.
fn low(b: &Body) -> bool {
    let b = &b.person.body;
    b.joints.all[bone::PELVIS].at.y < b.skeleton.rest[bone::PELVIS].y - 0.10
}

/// How many garments of a crowd are drawn anew in one picture.
const GARMENTS: usize = 4;

/// Moves the skirts after the bodies that wear them. A net that has hardly
/// moved is not sent to the graphics card again. In a crowd
/// they go on by turns, a few in each picture and none more than some 30 times
/// a second: each time all of the garment is copied to the card, the better
/// part of a megabyte, and that is what a full town waited for.
pub(in super::super) fn drape(
    motor: Option<Res<direct::Control>>,
    view: Res<viewpoint::View>,
    player: Option<Res<market::Player>>,
    roots: Query<(&Pose, &ResidentVisual)>,
    mut skirts: Query<(Entity, &ChildOf, &Mesh3d, &mut Wool)>,
    mut turns: Local<Vec<(f32, Entity)>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (motor, portrait) = (motor.as_deref(), view.portrait());
    let own = player.map(|p| direct::actor(p.index));
    turns.clear();
    for (e, parent, _, mut wool) in &mut skirts {
        let Ok((pose, resident)) = roots.get(parent.parent()) else {
            continue;
        };
        if pose.outside || pose.lod >= 3 {
            wool.waits = 0.;
            wool.turn = false;
            continue;
        }
        wool.waits += pose.body.passed;
        // Whoever is looked at moves with every picture.
        wool.turn = portrait
            || pose.featured
            || wool.shown.is_empty()
            || own.as_ref() == Some(&resident.0);
        let rests = if pose.lod >= 1 || pose.small() {
            0.05
        } else {
            0.032
        };
        if !wool.turn && !wool.laid && wool.waits >= rests {
            turns.push((wool.waits, e));
        }
        // Who comes near again must not be seen in what hung as it was sewn.
        wool.turn |= wool.laid;
    }
    turns.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for &(_, e) in turns.iter().take(GARMENTS) {
        if let Ok((.., mut wool)) = skirts.get_mut(e) {
            wool.turn = true;
        }
    }
    skirts.par_iter_mut().for_each(|(_, parent, _, mut wool)| {
        let Ok((pose, _)) = roots.get(parent.parent()) else {
            return;
        };
        let b = &pose.body;
        // Further off a short one hangs as it was sewn. Legs would walk out
        // through a long gown that does, and one who crouches out of any.
        if pose.outside || pose.lod >= 3 { return; }
        let far = pose.lod >= 1 && !portrait && !pose.featured;
        if far && (pose.lod >= 2 || !(wool.long() || low(b))) {
            if !wool.laid {
                let s = &b.person.body.skeleton;
                let belt = wool.net.at_rest()[0].y;
                wool.net.lay(s.level(belt) - belt);
                wool.laid = true;
                wool.stale = true;
                wool.waits = 0.;
                wool.fold();
            }
            return;
        }
        wool.laid = false;
        wool.net.carry(b.carried);
        if b.passed <= 0. && !wool.shown.is_empty() {
            return;
        }
        if !wool.turn {
            return;
        }
        let dt = std::mem::take(&mut wool.waits);
        let level = b.place.root.y;
        let ground = |x: f32, z: f32| match motor {
            Some(c) if !portrait => c.ground_near(x, z, level),
            _ => level,
        };
        let Person { body, .. } = &b.person;
        wool.net.step(
            &body.skeleton,
            &body.marks,
            &body.joints,
            &Way {
                dt,
                root: b.place.root,
                facing: b.place.facing,
                scale: b.place.scale,
                ground: &ground,
            },
        );
        let near = if portrait || pose.featured {
            0.0003_f32
        } else if far {
            0.006
        } else {
            // Nobody sees less than half a pixel.
            (0.5 * pose.grain).clamp(0.0025, 0.006)
        };
        let moved = |(a, b): (&Vec3, &Vec3)| a.distance_squared(*b) > near * near;
        wool.stale = wool.shown.len() != wool.net.net().len()
            || wool.shown.iter().zip(wool.net.net()).any(moved);
        if wool.stale {
            wool.fold();
        }
    });
    for (_, _, mesh, mut wool) in &mut skirts {
        if wool.stale
            && let Some(mesh) = meshes.get_mut(&mesh.0)
        {
            wool.write(mesh);
            let Wool { net, shown, .. } = &mut *wool;
            shown.clear();
            shown.extend_from_slice(net.net());
            wool.stale = false;
        }
    }
}

#[cfg(test)]
#[path = "body_motion/tests.rs"]
mod tests;
