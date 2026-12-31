//! Horses to ride and carriages to drive. They stand about in every town of
//! an age that has them; in the oldest ages there are only wild ones to sit
//! on without a saddle. `E` gets on and off, the keys and the camera say where
//! to go, and the animal finds its own steps to it.
use crate::{build::carriage::Carriage, soundscape::horse_audio::Sfx, *};
use bevy::math::DVec2;
use chronicles_core::{WalkArea, WalkRect};
use chronicles_horse::{
    coat::{self, Coat},
    gait::{Ask, Horse},
    rig, smooth,
    tack::{self, Gear},
    unit,
    voice::Call,
    wander,
};
use chronicles_mind::era::Era;
use chronicles_motion::seat::Seat;
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, TAU};

mod caravan;
pub(crate) mod drive;
pub(crate) const CARAVAN_RANGE: i32 = look::FAR as i32;
mod look;
mod mount;
mod place;
#[cfg(test)]
mod tests;

use drive::{Mover, Room, Team, Wind, Wish, ahead, beside, round};
use mount::Going;

/// The player as somebody who rides, for everything that has to know of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rider {
    /// Where their feet would stand, and which way they face.
    pub root: Vec3,
    pub facing: f32,
    pub seat: Seat,
    /// How much higher they are than on foot, and how much farther off the
    /// camera has to be.
    pub lift: f32,
    pub far: f32,
    /// What the horse has left in it.
    pub wind: Wind,
}

/// Where somebody sits: on a horse, on the box of a carriage or inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Perch {
    Saddle(usize),
    Box(usize),
    Inside(usize),
}

pub(crate) struct Beast {
    pub seed: u64,
    pub coat: Coat,
    pub gear: Option<Gear>,
    pub mover: Mover,
    pub wind: Wind,
    pub horse: Horse,
    /// Which carriage it draws, and on which side.
    pub cart: Option<(usize, usize)>,
    drawn: Option<look::Drawn>,
    /// It has moved since it was drawn.
    fresh: bool,
    owed: f32,
    clock: f64,
    calls: Option<(Call, f32)>,
    /// Seconds until it has something to say.
    quiet: f32,
    rears: Option<f32>,
    graze: f32,
}

impl Beast {
    pub fn new(seed: u64, coat: Coat, gear: Option<Gear>, at: DVec2, yaw: f32) -> Self {
        Self {
            seed,
            coat,
            gear,
            mover: Mover {
                at,
                yaw,
                ..default()
            },
            wind: default(),
            horse: Horse::new(seed, coat::build(seed).size),
            cart: None,
            drawn: None,
            fresh: true,
            owed: 0.,
            clock: f64::from(unit(seed, 90)) * 400.,
            calls: None,
            quiet: 6. + 30. * unit(seed, 91),
            rears: None,
            graze: 0.,
        }
    }

    /// Where its root is in the scene.
    pub fn place(&self) -> Transform {
        let mut t = Transform::from_translation(self.horse.world(Vec3::ZERO));
        t.rotation = Quat::from_rotation_y(self.mover.yaw);
        t.scale = Vec3::splat(self.horse.size);
        t
    }

    fn says(&mut self, call: Call) {
        if self.calls.is_none() {
            self.calls = Some((call, 0.));
        }
    }
}

pub(crate) struct Cart {
    pub kind: Carriage,
    pub axles: drive::Axles,
    pub team: Team,
    pub pair: [usize; 2],
    frame: Transform,
    gear: Transform,
    body: Transform,
    /// How far the body swings on its springs: up, forwards and sideways.
    swing: [Vec3; 2],
    /// Height and speed of a moment ago.
    was: Option<(f32, f32)>,
    drawn: Option<look::Built>,
}

impl Cart {
    pub fn new(kind: Carriage, at: DVec2, yaw: f32, pair: [usize; 2]) -> Self {
        Self {
            kind,
            axles: kind.axles(),
            team: Team::standing(at, yaw),
            pair,
            frame: default(),
            gear: default(),
            body: default(),
            swing: default(),
            was: None,
            drawn: None,
        }
    }
}

/// All horses and carriages there are.
#[derive(Resource, Default)]
pub(crate) struct Stable {
    pub beasts: Vec<Beast>,
    pub carts: Vec<Cart>,
    /// Where the player sits, once they have got there.
    pub on: Option<Perch>,
    going: Option<Going>,
    /// The one `E` would take the player to.
    reach: Option<Perch>,
    /// What is still to be found a place for.
    pub(crate) search: place::Search,
    wish: Wish,
    calls: bool,
    /// `E` was pressed, or the key to change seats.
    press: [bool; 2],
    origin: IVec2,
    /// What stands about has moved, and walkers must know of it.
    moved: bool,
    cords: Vec<(Vec3, Vec3, f32)>,
    /// A film wants the player up there.
    pub(crate) film: Option<Perch>,
}

impl Stable {
    /// A horse by its colour or a carriage by its kind, for films.
    pub fn named(&self, name: &str, inside: bool) -> Option<Perch> {
        let same = |x: String| x.eq_ignore_ascii_case(name);
        let cart = self
            .carts
            .iter()
            .position(|c| same(format!("{:?}", c.kind)));
        if let Some(i) = cart {
            return Some(if inside {
                Perch::Inside(i)
            } else {
                Perch::Box(i)
            });
        }
        let free = |b: &Beast| b.cart.is_none() && same(format!("{:?}", b.coat));
        self.beasts.iter().position(free).map(Perch::Saddle)
    }

    /// Puts it down here, for films.
    pub fn bring(&mut self, p: Perch, to: GroundPoint, yaw: f32) {
        let at = DVec2::new(f64::from(to.x), f64::from(to.z)) * 0.1;
        match p {
            Perch::Saddle(i) => (self.beasts[i].mover.at, self.beasts[i].mover.yaw) = (at, yaw),
            Perch::Box(i) | Perch::Inside(i) => {
                self.carts[i].team = Team::standing(at, yaw);
                self.carts[i].was = None;
            }
        }
        self.moved = true;
    }

    /// Where somebody stands who is about to get on.
    pub fn beside(&self, p: Perch) -> Option<GroundPoint> {
        let (at, yaw, x, y) = match p {
            Perch::Saddle(i) => (self.beasts[i].mover.at, self.beasts[i].mover.yaw, 1.0, 0.),
            Perch::Box(i) => (self.carts[i].team.at, self.carts[i].team.yaw, 1.75, 0.5),
            Perch::Inside(i) => (self.carts[i].team.at, self.carts[i].team.yaw, 1.6, -1.62),
        };
        Some(point(beside(at, yaw, x, y)))
    }
}

/// What of it goes into a save.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Kept {
    beasts: Vec<KeptBeast>,
    carts: Vec<KeptCart>,
    /// 0 a saddle, 1 the box, 2 inside, and of which.
    on: Option<(u8, usize)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct KeptBeast {
    seed: u64,
    coat: usize,
    gear: Option<u8>,
    at: [f64; 2],
    yaw: f32,
    wind: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct KeptCart {
    kind: Carriage,
    at: [f64; 2],
    yaw: f32,
    pole: f32,
    pair: [usize; 2],
}

const GEARS: [Gear; 3] = [Gear::Saddle, Gear::Harness, Gear::State];

impl Kept {
    pub fn capture(s: &Stable) -> Option<Self> {
        if s.beasts.is_empty() {
            return None;
        }
        Some(Self {
            beasts: s
                .beasts
                .iter()
                .map(|b| KeptBeast {
                    seed: b.seed,
                    coat: Coat::ALL.iter().position(|c| *c == b.coat).unwrap_or(0),
                    gear: b
                        .gear
                        .and_then(|g| GEARS.iter().position(|x| *x == g))
                        .map(|g| g as u8),
                    at: b.mover.at.to_array(),
                    yaw: b.mover.yaw,
                    wind: b.wind.left,
                })
                .collect(),
            carts: s
                .carts
                .iter()
                .map(|c| KeptCart {
                    kind: c.kind,
                    at: c.team.at.to_array(),
                    yaw: c.team.yaw,
                    pole: c.team.pole,
                    pair: c.pair,
                })
                .collect(),
            on: s.on.map(|p| match p {
                Perch::Saddle(i) => (0, i),
                Perch::Box(i) => (1, i),
                Perch::Inside(i) => (2, i),
            }),
        })
    }

    fn sound(&self) -> bool {
        let fine = |at: [f64; 2], yaw: f32| {
            yaw.is_finite() && at.iter().all(|x| x.is_finite() && x.abs() < 1e8)
        };
        self.beasts.len() < 200
            && self.beasts.iter().all(|b| fine(b.at, b.yaw))
            && self.carts.iter().all(|c| {
                fine(c.at, c.yaw)
                    && c.pole.is_finite()
                    && c.pair[0] != c.pair[1]
                    && c.pair.iter().all(|i| *i < self.beasts.len())
            })
            && self.on.is_none_or(|(k, i)| {
                k < 3
                    && i < if k == 0 {
                        self.beasts.len()
                    } else {
                        self.carts.len()
                    }
            })
    }

    fn stable(self) -> Stable {
        let mut s = Stable::default();
        for b in self.beasts {
            let coat = Coat::ALL[b.coat % Coat::ALL.len()];
            let gear = b.gear.map(|g| GEARS[g as usize % 3]);
            let mut beast = Beast::new(b.seed, coat, gear, DVec2::from(b.at), b.yaw);
            beast.wind.left = b.wind.clamp(0., 1.);
            s.beasts.push(beast);
        }
        for (i, c) in self.carts.into_iter().enumerate() {
            for (k, b) in c.pair.into_iter().enumerate() {
                s.beasts[b].cart = Some((i, k));
            }
            let mut cart = Cart::new(c.kind, DVec2::from(c.at), c.yaw, c.pair);
            cart.team.pole = c.pole;
            s.carts.push(cart);
        }
        s.on = self.on.map(|(k, i)| match k {
            0 => Perch::Saddle(i),
            1 => Perch::Box(i),
            _ => Perch::Inside(i),
        });
        s.search = place::Search::Done;
        s.moved = true;
        s
    }
}

/// Puts these horses and carriages into the world in the place of its own.
/// Without any, new ones are found a place.
pub(crate) fn replace(world: &mut World, kept: Option<Kept>) {
    let Some(mut old) = world.remove_resource::<Stable>() else {
        return;
    };
    look::clear(&mut world.commands(), &mut old);
    world.flush();
    if let Some(mut c) = world.get_resource_mut::<direct::Control>() {
        c.rides = None;
        c.parked.clear();
    }
    let new = kept.filter(Kept::sound).map(Kept::stable);
    world.insert_resource(new.unwrap_or_default());
}

pub(crate) struct Riding;

impl Plugin for Riding {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stable>()
            .init_resource::<caravan::Teams>()
            .add_systems(
                Update,
                (
                    listen
                        .after(build::hired::input)
                        .before(direct::input)
                        .run_if(resource_exists::<SimulationSession>),
                    (place::find, go)
                        .chain()
                        .after(planet::rebase)
                        .before(render_residents)
                        .run_if(resource_exists::<SimulationSession>)
                        .run_if(build::closed)
                        .run_if(studio::closed)
                        .run_if(settings::closed)
                        .run_if(creation::closed),
                    caravan::lead
                        .after(go)
                        .before(look::show)
                        .run_if(resource_exists::<SimulationSession>)
                        .run_if(resource_exists::<Assets<Mesh>>),
                    look::show
                        .after(go)
                        .after(figure::animate)
                        .run_if(resource_exists::<Assets<Mesh>>)
                        .run_if(resource_exists::<Assets<StandardMaterial>>),
                    sign.after(build::hired::draw)
                        .run_if(resource_exists::<build::Yard>),
                )
                    .run_if(resource_exists::<direct::Control>),
            );
        look::install(app);
    }
}

/// The keys of somebody who rides, or is about to.
fn listen(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut stable: ResMut<Stable>,
    control: Res<direct::Control>,
    cinema: Option<Res<cinema::Cinema>>,
    session: Res<SimulationSession>,
    busy: build::hired::Busy,
) {
    let s = &mut *stable;
    s.wish = default();
    s.press = [false; 2];
    let up = control.rides.is_some();
    if session.0.is_paused() || busy.taken() || !up && s.reach.is_none() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        s.press[0] = true;
        // Nothing else gets to hear of it.
        keys.clear_just_pressed(KeyCode::KeyE);
        keys.release(KeyCode::KeyE);
    }
    if !up {
        return;
    }
    s.press[1] = keys.just_pressed(KeyCode::KeyX);
    s.calls |= keys.just_pressed(KeyCode::KeyH);
    let held = |k| i32::from(keys.pressed(k));
    let way = GroundPoint {
        x: held(KeyCode::KeyD) - held(KeyCode::KeyA),
        z: held(KeyCode::KeyS) - held(KeyCode::KeyW),
    };
    let yaw = cinema.and_then(|c| c.way()).unwrap_or(0.);
    s.wish = Wish {
        way: direct::bearing(way, yaw).map(|(w, _)| w.x.atan2(w.y)),
        hurry: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        gently: keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]),
    };
}

/// Shows what `E` would do.
fn sign(
    stable: Res<Stable>,
    control: Res<direct::Control>,
    busy: build::hired::Busy,
    mut yard: ResMut<build::Yard>,
) {
    let Some(perch) = stable.reach.filter(|_| control.rides.is_none()) else {
        return;
    };
    if busy.is() {
        return;
    }
    let (at, face) = match perch {
        Perch::Saddle(i) => (
            stable.beasts[i].horse.world(Vec3::new(0., 2.15, 0.1)),
            skin::Sign::Horse,
        ),
        Perch::Box(i) => {
            let c = &stable.carts[i];
            let seat = c.kind.places().driver[0];
            (c.body * (seat + Vec3::Y * 0.75), skin::Sign::Wheel)
        }
        Perch::Inside(i) => {
            let c = &stable.carts[i];
            (c.body * Vec3::new(0., 2.75, -1.6), skin::Sign::Wheel)
        }
    };
    yard.aim = Some(hud::Aim {
        at,
        face: hud::Face::Sign(face),
        done: 0.,
        press: hud::Press::Key("E"),
        lacks: false,
        drags: false,
    });
}

/// The world by the metre, as horses see it.
struct Land<'a> {
    /// Trees that stand, in tenths of a metre.
    trunks: Vec<(i32, i32)>,
    control: &'a direct::Control,
    bounds: WalkArea,
}

/// A place in the world to the tenth of a metre.
pub(crate) fn point(at: DVec2) -> GroundPoint {
    let wide = planet::EAST;
    GroundPoint {
        x: ((at.x * 10.).round() as i32 + wide).rem_euclid(wide * 2) - wide,
        z: (at.y * 10.).round() as i32,
    }
}

/// A place in the world in the scene, without losing what is less than that.
fn scene(control: &direct::Control, at: DVec2) -> Vec2 {
    let wide = f64::from(planet::EAST) * 0.1;
    let x = (at.x - f64::from(control.origin.x) + wide).rem_euclid(wide * 2.) - wide;
    Vec2::new(x as f32, (at.y - f64::from(control.origin.y)) as f32)
}

impl<'a> Land<'a> {
    /// Only what is within so many metres is looked at.
    fn around(control: &'a direct::Control, at: DVec2, far: f32) -> Self {
        let p = point(at);
        let r = (far * 10.) as i32;
        let near = |o: &&WalkRect| {
            o.max.x >= p.x - r && o.min.x <= p.x + r && o.max.z >= p.z - r && o.min.z <= p.z + r
        };
        Self {
            control,
            trunks: control
                .sites
                .iter()
                .filter(|id| (id.x - p.x).abs().max((id.z - p.z).abs()) <= r + 5)
                .filter(|id| !control.removed.contains(id))
                .map(|id| (id.x, id.z))
                .collect(),
            bounds: WalkArea {
                bounds: control.area.bounds,
                obstacles: control
                    .area
                    .obstacles
                    .iter()
                    .filter(near)
                    .copied()
                    .collect(),
            },
        }
    }

    fn open(&self, at: DVec2) -> bool {
        let c = self.control;
        let p = point(at);
        if p.x.abs().max(p.z.abs()) <= terrain::LIMIT {
            return self.bounds.open(p);
        }
        let g = IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10));
        planet::bounds().open(p)
            && !c.on_sea(p)
            && c.cave_step(p, p).is_some_and(|c| c.is_none())
            && country::soon(g).is_none_or(|k| !k.blocked(p))
            && !self
                .trunks
                .iter()
                .any(|(x, z)| (x - p.x).abs().max((z - p.z).abs()) <= 5)
    }

    fn height(&self, at: DVec2) -> f32 {
        let p = scene(self.control, at);
        self.control.ground_y(p.x, p.y)
    }
}

/// How far ahead somebody stands in the way, or a wall does.
fn clear(
    land: &Land,
    crowd: &[Vec2],
    at: DVec2,
    yaw: f32,
    nose: f32,
    wide: f32,
    speed: f32,
) -> f32 {
    let far = 3. + 0.16 * speed * speed;
    let here = scene(land.control, at);
    let f = ahead(yaw).as_vec2();
    let mut room = far;
    for p in crowd {
        let v = *p - here;
        let (on, off) = (v.dot(f) - nose, v.perp_dot(f).abs());
        if on > -0.9 && off < wide {
            room = room.min(on.max(0.));
        }
    }
    let mut on = 0.4;
    while on < room {
        if !land.open(beside(at, yaw, 0., nose + on)) {
            return on;
        }
        on += 0.6;
    }
    room
}

type Folk<'w, 's> = Query<
    'w,
    's,
    (
        &'static ResidentVisual,
        &'static Transform,
        &'static figure::Pose,
    ),
    Without<Camera3d>,
>;

/// Everybody who rides, draws and stands about goes on for a moment.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn go(
    time: Res<Time>,
    mut stable: ResMut<Stable>,
    mut access: ParamSet<(build::hired::Busy, ResMut<direct::Control>)>,
    mut session: ResMut<SimulationSession>,
    player: Res<market::Player>,
    village: Option<ResMut<build::Village>>,
    folk: Folk,
    camera: Query<&Transform, water_view::mirror::MainCamera>,
    sound: Option<Res<soundscape::Sound>>,
    mut crowd: Local<Vec<Vec2>>,
) {
    let s = &mut *stable;
    // Busy reads Control. Finish that borrow before updating the mount.
    let busy = s.press[0] && access.p0().is();
    let mut control = access.p1();
    if s.beasts.is_empty() {
        control.rides = None;
        return;
    }
    let me = direct::actor(player.index);
    let dt = if session.0.is_paused() {
        0.
    } else {
        time.delta_secs().min(0.1)
    };
    if s.origin != control.origin {
        // The world was moved under everybody.
        let by = (s.origin - control.origin).as_vec2();
        for b in &mut s.beasts {
            b.horse.carry(Vec3::new(by.x, 0., by.y));
        }
        s.origin = control.origin;
    }
    let Some(state) = session.0.world().spatial_state(&me).map(|s| s.position()) else {
        return;
    };
    let here = DVec2::new(f64::from(state.x), f64::from(state.z)) * 0.1;
    let (mut body, mut size) = (None, 1.);
    crowd.clear();
    for (who, at, pose) in &folk {
        if who.0 == me {
            (body, size) = (Some((at.translation, pose.facing)), pose.size());
        } else if pose.direction.down.is_none() && !pose.direction.buried {
            crowd.push(at.translation.xz());
        }
    }
    let falls = control.lies || !identity::alive(&session.0, &me);
    if falls && (s.on.is_some() || s.going.is_some()) {
        // Whoever falls comes off.
        (s.on, s.going) = (None, None);
        s.moved = true;
        control.rides = None;
    }

    // Getting on, off, and from the box inside.
    if let Some(p) = s.film.take() {
        s.on = Some(p);
        s.going = None;
        s.moved = true;
    }
    if s.going.is_none() && dt > 0. {
        if let Some(on) = s.on {
            let slow = match on {
                Perch::Saddle(i) => s.beasts[i].mover.speed,
                Perch::Box(i) | Perch::Inside(i) => s.carts[i].team.speed,
            };
            if s.press[0] && slow.abs() < 2.4 {
                let land = Land::around(&control, here, 14.);
                s.going = mount::down(s, on, &land);
            } else if s.press[1]
                && slow.abs() < 2.4
                && let Some(to) = match on {
                    Perch::Box(i) => Some(Perch::Inside(i)),
                    Perch::Inside(i) => Some(Perch::Box(i)),
                    Perch::Saddle(_) => None,
                }
            {
                s.going = Some(mount::across(&s.carts[mount::which(on)], on, to));
            }
        } else if s.press[0]
            && !busy
            && let (Some(to), Some((at, facing))) = (s.reach, body)
        {
            s.going = Some(mount::up(s, to, at, facing));
            s.moved = true;
        }
    }
    if s.press[0] && s.going.as_ref().is_some_and(Going::fresh) && s.on.is_none() {
        s.reach = None;
    }

    let rides = s.on.or(s.going.as_ref().and_then(|g| g.to));
    let settled = s.on.is_some() && s.going.is_none();
    let wish = if settled { s.wish } else { default() };
    let calls = std::mem::take(&mut s.calls) && settled;
    {
        // Those that only stand about do not ask for what is in the way.
        let land = Land::around(&control, here, if rides.is_some() { 26. } else { 0. });
        let open = |p: DVec2| land.open(p);
        // Others that stand about are in the way too.
        for (i, b) in s.beasts.iter().enumerate() {
            let mine = match rides {
                Some(Perch::Saddle(k)) => k == i,
                Some(p) => b.cart.is_some_and(|c| c.0 == mount::which(p)),
                None => true,
            };
            if !mine {
                crowd.push(scene(&control, b.mover.at));
            }
        }
        match rides {
            Some(Perch::Saddle(i)) => {
                let b = &mut s.beasts[i];
                let m = b.mover;
                let room = Room {
                    open: &open,
                    clear: clear(&land, &crowd, m.at, m.yaw, 1.45, 0.62, m.speed),
                };
                if calls && m.speed.abs() < 2.5 && b.rears.is_none() {
                    b.rears = Some(0.);
                    b.says(Call::Whinny);
                } else if calls {
                    b.says(Call::Nicker);
                }
                let wish = if b.rears.is_some() { default() } else { wish };
                b.mover.ride(wish, &b.wind, &room, dt);
                b.wind.step(b.mover.speed, dt);
            }
            Some(Perch::Box(i) | Perch::Inside(i)) => {
                let c = &mut s.carts[i];
                let nose = c.axles.hitch + 1.45;
                let t = c.team;
                let room = Room {
                    open: &open,
                    clear: clear(&land, &crowd, t.at, t.pole, nose, 1.15, t.speed),
                };
                let lead = c.pair[0];
                let wind = s.beasts[lead].wind;
                c.team.drive(&c.axles, wish, &wind, &room, dt);
                for k in c.pair {
                    // Drawing costs more than carrying.
                    s.beasts[k].wind.step(c.team.speed * 1.4, dt);
                }
                if calls {
                    s.beasts[lead].says(Call::Whinny);
                }
            }
            None => {}
        }
        let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation);
        carts(s, &land, dt);
        beasts(
            s,
            &land,
            (body.map(|b| b.0), eye, rides),
            dt,
            sound.as_deref(),
        );
        if let Some(sound) = sound.as_deref() {
            let mut rolls = [0_f32; 2];
            for c in &s.carts {
                let near = 1. / (1. + c.frame.translation.distance_squared(eye) / 90.);
                let hard = soundscape::hoofed(&control, c.frame.translation)
                    == chronicles_horse::voice::Floor::Stone;
                rolls[usize::from(hard)] += near * smooth(c.team.speed.abs() / 5.) * 0.8;
            }
            sound.rolls(if dt > 0. { rolls } else { [0.; 2] });
        }
    }

    // Where the player is now.
    let mut left = None;
    if let Some(g) = &mut s.going {
        g.t += dt / g.long;
        if g.t >= 1. {
            left = Some((g.to, g.stand));
        }
    }
    if let Some((to, stand)) = left {
        (s.on, s.going) = (to, None);
        if to.is_none() {
            s.moved = true;
            control.rides = None;
            if let Some(p) = stand {
                let _ = session.0.relocate_debug(&me, point(p), &planet::bounds());
            }
        }
    }
    let had = control.rides.is_some();
    control.rides = mount::rider(s, &control, size, dt);
    if control.rides.is_some() {
        let to = match s.on.or(s.going.as_ref().and_then(|g| g.to)) {
            Some(Perch::Saddle(i)) => s.beasts[i].mover.at,
            Some(p) => s.carts[mount::which(p)].team.at,
            None => here,
        };
        if point(to) != state {
            let _ = session.0.relocate_debug(&me, point(to), &planet::bounds());
        }
        control.off = Vec2::ZERO;
        control.trail = None;
        control.heading = None;
        control.direction = GroundPoint { x: 0, z: 0 };
        control.fraction = 0.;
        control.fast = 0;
        control.aloft = None;
        control.wind = default();
    } else if had {
        control.off = Vec2::ZERO;
    }
    s.reach = if control.rides.is_none() && !falls {
        body.and_then(|(at, _)| mount::nearest(s, at))
    } else {
        None
    };
    if std::mem::take(&mut s.moved) {
        park(s, &mut control, village);
    }
}

/// Tells walkers where horses and carriages stand.
fn park(s: &Stable, control: &mut direct::Control, village: Option<ResMut<build::Village>>) {
    let square = |at: DVec2, half: i32| {
        let p = point(at);
        direct::rect(p.x, p.z, half, half)
    };
    let used = s.on.or(s.going.as_ref().and_then(|g| g.to));
    let mut new = Vec::new();
    for (i, b) in s.beasts.iter().enumerate() {
        let mine = match used {
            Some(Perch::Saddle(k)) => k == i,
            Some(p) => b.cart.is_some_and(|c| c.0 == mount::which(p)),
            None => false,
        };
        if !mine {
            new.extend(
                [-0.75, -0.1, 0.55, 1.15]
                    .map(|y| square(beside(b.mover.at, b.mover.yaw, 0., y), 5)),
            );
        }
    }
    for (i, c) in s.carts.iter().enumerate() {
        if matches!(used, Some(Perch::Box(k) | Perch::Inside(k)) if k == i) {
            continue;
        }
        let long = c.axles.base + c.axles.tail;
        let n = (long / 0.8).ceil() as i32;
        for j in 0..=n {
            let y = 0.35 - (long + 0.2) * j as f32 / n as f32;
            new.extend([0.5, -0.5].map(|x| square(beside(c.team.at, c.team.yaw, x, y), 6)));
        }
    }
    let old = std::mem::replace(&mut control.parked, new.clone());
    let done = build::exchange(&mut control.building_obstacles, &old, &new)
        && build::exchange(&mut control.area.obstacles, &old, &new);
    if !done && let Some(mut v) = village {
        v.area_dirty = true;
    }
}

/// Frames, bodies and wheels of all carriages.
fn carts(s: &mut Stable, land: &Land, dt: f32) {
    let used = s.on.or(s.going.as_ref().and_then(|g| g.to));
    for (i, c) in s.carts.iter_mut().enumerate() {
        let driven = matches!(used, Some(Perch::Box(k) | Perch::Inside(k)) if k == i);
        if !driven
            && c.was.is_some()
            && c.swing[0].length() + c.swing[1].length() < 1e-3
            && c.team.speed == 0.
        {
            // It stands, and nothing about it changes but the scene.
            let p = scene(land.control, c.team.at);
            let by = Vec3::new(p.x - c.frame.translation.x, 0., p.y - c.frame.translation.z);
            for t in [&mut c.frame, &mut c.gear, &mut c.body] {
                t.translation += by;
            }
            continue;
        }
        if !driven {
            c.team.speed *= (-4. * dt).exp();
            if c.team.speed.abs() < 0.02 {
                c.team.speed = 0.;
            }
        }
        let t = c.team;
        let track = c.axles.track;
        let h = |yaw: f32, x: f32, y: f32| land.height(beside(t.at, yaw, x, y));
        let front = [track, -track].map(|x| h(t.pole, x, 0.));
        let hind = [track, -track].map(|x| h(t.yaw, x, -c.axles.base));
        let (f, r) = ((front[0] + front[1]) * 0.5, (hind[0] + hind[1]) * 0.5);
        let pitch = ((r - f) / c.axles.base).atan();
        let at = scene(land.control, t.at);
        let at = Vec3::new(at.x, f, at.y);
        let tilt = |sides: [f32; 2]| {
            ((sides[0] - sides[1]) / (2. * track))
                .atan()
                .clamp(-0.3, 0.3)
        };
        c.frame = Transform::from_translation(at).with_rotation(
            Quat::from_rotation_y(t.yaw)
                * Quat::from_rotation_x(pitch)
                * Quat::from_rotation_z(tilt(hind)),
        );
        let on = h(t.pole, 0., 2.);
        c.gear = Transform::from_translation(at).with_rotation(
            Quat::from_rotation_y(t.pole)
                * Quat::from_rotation_x(-((on - f) / 2.).atan())
                * Quat::from_rotation_z(tilt(front)),
        );
        // The body hangs on springs, and lags behind what the wheels do.
        let (y, v) = c
            .was
            .replace((f * 0.5 + r * 0.5, t.speed))
            .unwrap_or(((f + r) * 0.5, t.speed));
        let royal = c.kind == Carriage::Royal;
        let (stiff, soft, limp) = if royal {
            (76., 5.2, 1.)
        } else {
            (520., 17., 0.35)
        };
        if dt > 0. {
            let gone = f64::from(t.rolled[1]) + t.at.length();
            let hard =
                soundscape::hoofed(land.control, at) == chronicles_horse::voice::Floor::Stone;
            let rough = (if hard { 0.7 } else { 1.0 }) * t.speed.abs().min(7.);
            let bump = |k: u64, by: f32| rough * by * wander(0xCA4, k, gone * 2.6);
            let push = Vec3::new(
                -((f + r) * 0.5 - y) / dt * 0.9 + bump(1, 0.35),
                (t.speed - v) / dt * 0.30 + bump(2, 0.42),
                t.speed * t.turn * 0.34 + bump(3, 0.52),
            );
            let [x, u] = &mut c.swing;
            // Small steps, or stiff springs burst on a slow picture.
            let n = (dt / 0.008).ceil();
            for _ in 0..n as i32 {
                let h = dt / n;
                *u += (push * limp * 6. - *x * stiff - *u * soft) * h;
                *x += *u * h;
            }
            *x = x.clamp(
                -Vec3::new(0.05, 0.075, 0.075),
                Vec3::new(0.05, 0.075, 0.075),
            );
        }
        let x = c.swing[0];
        let mid = Vec3::new(0., 1., -0.5 * c.axles.base);
        let turn = Quat::from_rotation_x(-x.y) * Quat::from_rotation_z(x.z);
        let sway =
            Transform::from_translation(mid + Vec3::Y * x.x - turn * mid).with_rotation(turn);
        c.body = c.frame * sway;
    }
    // The horses of a carriage go where its pole does.
    for c in &s.carts {
        for (k, b) in c.pair.into_iter().enumerate() {
            s.beasts[b].mover = c.team.horse(&c.axles, k);
        }
    }
}

/// What every horse does by itself, and the steps it takes to it.
fn beasts(
    s: &mut Stable,
    land: &Land,
    (body, eye, rides): (Option<Vec3>, Vec3, Option<Perch>),
    dt: f32,
    sound: Option<&soundscape::Sound>,
) {
    let c = land.control;
    let ground = |x: f32, z: f32| c.ground_y(x, z);
    for (i, b) in s.beasts.iter_mut().enumerate() {
        let used = match rides {
            Some(Perch::Saddle(k)) => k == i,
            Some(p) => b.cart.is_some_and(|x| x.0 == mount::which(p)),
            None => false,
        };
        if !used && b.cart.is_none() {
            // Nobody holds it: it comes to a stand.
            b.mover.speed *= (-5. * dt).exp();
            b.mover.turn = 0.;
            if b.mover.speed.abs() < 0.05 {
                b.mover.speed = 0.;
            }
        }
        let p = scene(c, b.mover.at);
        let far = p.distance(eye.xz());
        b.owed += dt;
        // Nobody counts the steps of one that is far away.
        let every = if used || b.cart.is_none() && far < 6. {
            0.
        } else if far < 22. {
            1. / 32.
        } else if far < 75. {
            1. / 20.
        } else {
            1. / 5.
        };
        // Whoever rides it is where it is, and the camera comes after them. If
        // it waited for the camera, neither would ever leave the spot once the
        // world is moved under them or a world is loaded far from home.
        // One that was never put down yet still is at the middle of the scene.
        let waits = !used && far > 260. || b.owed < every || dt <= 0. && b.horse.going() > 0.;
        if waits && b.horse.stands() {
            b.owed = b.owed.min(0.1);
            continue;
        }
        let dt = std::mem::take(&mut b.owed);
        b.clock += f64::from(dt);
        b.fresh = true;
        let at = Vec3::new(p.x, c.ground_y(p.x, p.y), p.y);
        let floor = soundscape::hoofed(c, at);
        let stands = b.mover.speed == 0. && !used;
        let hungry = stands
            && b.gear != Some(Gear::State)
            && b.cart.is_none()
            && matches!(floor, chronicles_horse::voice::Floor::Turf)
            && wander(b.seed, 70, b.clock * 0.05) > -0.15;
        b.graze += (f32::from(u8::from(hungry)) - b.graze).clamp(-0.7 * dt, 0.5 * dt);
        // It looks at whoever comes near.
        let look = body.filter(|_| !used).and_then(|p| {
            let v = p - at;
            let round = round(b.mover.yaw, v.x.atan2(v.z));
            (v.xz().length() < 5.5
                && round.abs() < 2.2
                && wander(b.seed, 71, b.clock * 0.11) > -0.2)
                .then(|| Vec2::new(round.clamp(-1.1, 1.1), -0.05))
        });
        let blown = 1. - b.wind.left;
        if !used {
            b.wind.step(0., dt);
        }
        b.quiet -= dt * if far < 40. { 1. } else { 0.2 };
        if b.quiet <= 0. {
            let r = unit(b.seed ^ b.clock.to_bits(), 5);
            b.quiet = 14. + 34. * r;
            b.says(match (r * 97.).fract() {
                _ if blown > 0.5 => Call::Blow,
                x if x < 0.40 => Call::Snort,
                x if x < 0.75 => Call::Blow,
                _ => Call::Nicker,
            });
        }
        let gain = |loud: f32, wide: f32| loud / (1. + far * far / wide);
        let side = {
            let v = p - eye.xz();
            // Which side it is on depends on where the camera looks; it looks
            // at the player.
            let f = body
                .map_or(Vec2::Y, |b| b.xz() - eye.xz())
                .normalize_or(Vec2::Y);
            -f.perp_dot(v.normalize_or_zero()) * 0.8 * (far / 4.).min(1.)
        };
        let mut open = 0.;
        if let Some((call, t)) = &mut b.calls {
            if *t == 0.
                && let Some(sound) = sound
            {
                let wide = if *call == Call::Whinny { 900. } else { 110. };
                let pitch = 0.94 + 0.12 * unit(b.seed, 6);
                sound.trigger_horse(
                    Sfx::Call(*call),
                    (b.seed % 4) as u8,
                    gain(0.85, wide),
                    side,
                    pitch,
                );
            }
            *t += dt;
            open = call.open(*t);
            if *t > call.long() {
                b.calls = None;
            }
        }
        let rear = b
            .rears
            .map_or(0., |t| smooth(t / 0.55) * (1. - smooth((t - 1.25) / 0.65)));
        if let Some(t) = &mut b.rears {
            *t += dt;
            if *t > 2.1 {
                b.rears = None;
            }
        }
        let m = b.mover;
        let ask = Ask {
            at,
            facing: m.yaw,
            speed: m.speed,
            turn: m.turn,
            rear,
            call: open,
            graze: smooth(b.graze) * if look.is_some() { 0.0 } else { 1. },
            look,
            held: if used { 0.35 } else { 0. },
            blown,
        };
        for beat in b.horse.step(dt, ask, &ground).into_iter().flatten() {
            if let Some(sound) = sound {
                let hard = 0.20 + 0.80 * beat.hard;
                let which = (unit(b.seed ^ (beat.at.x * 100.) as u64, 8) * 15.9) as u8;
                sound.trigger_horse(
                    Sfx::Hoof(floor),
                    which,
                    gain(0.62 * hard, 60.),
                    side,
                    0.92 + 0.16 * unit(b.seed, u64::from(which)),
                );
            }
        }
    }
    straps(s);
}

/// Reins, traces and the rest that goes from one to the other.
fn straps(s: &mut Stable) {
    let mut cords = std::mem::take(&mut s.cords);
    cords.clear();
    let fists = mount::fists(s);
    let used = s.on.filter(|_| s.going.is_none());
    let hang = |cords: &mut Vec<_>, a: Vec3, b: Vec3, slack: f32, r: f32| {
        const N: usize = 5;
        let on = |i: usize| {
            let t = i as f32 / N as f32;
            a.lerp(b, t) - Vec3::Y * slack * 4. * t * (1. - t)
        };
        for i in 0..N {
            cords.push((on(i), on(i + 1), r));
        }
    };
    for (i, b) in s.beasts.iter().enumerate() {
        let on = |bone: usize, p: Vec3| b.horse.world(b.horse.pose.0[bone].point(p));
        let side = |p: Vec3, x: f32| Vec3::new(p.x * x, p.y, p.z);
        let Some(gear) = b.gear else { continue };
        for (k, x) in [(0, -1.), (1, 1.)] {
            let bit = on(rig::HEAD, side(rig::BIT, x));
            let Some((cart, place)) = b.cart else {
                match fists.filter(|_| used == Some(Perch::Saddle(i))) {
                    Some(f) => hang(&mut cords, bit, f[k], 0.045, 0.0075),
                    // They lie on its neck.
                    None => hang(
                        &mut cords,
                        bit,
                        on(rig::CHEST, Vec3::new(0.05 * x, 1.665, 0.34)),
                        0.10,
                        0.0075,
                    ),
                }
                continue;
            };
            let c = &s.carts[cart];
            let ring = on(rig::CHEST, side(tack::TERRET, x));
            hang(&mut cords, bit, ring, 0.02, 0.0075);
            let places = c.kind.places();
            let hold = match fists.filter(|_| used == Some(Perch::Box(cart))) {
                Some(f) => f[k],
                None => c.body * (places.driver[1] + Vec3::new(0.05 * x - 0.2, 0.12, 0.05)),
            };
            hang(&mut cords, ring, hold, 0.07, 0.0075);
            let h = c.axles.wheels[0] + 0.16;
            let mid = if place == 0 {
                drive::PAIR
            } else {
                -drive::PAIR
            };
            let bar = c.gear * Vec3::new(mid + 0.33 * x, h, 1.11);
            cords.push((
                on(rig::CHEST, side(tack::TRACE, x)),
                bar,
                if gear == Gear::State { 0.014 } else { 0.012 },
            ));
        }
        if let Some((cart, _)) = b.cart {
            let c = &s.carts[cart];
            let tip = c.gear * Vec3::new(0., c.axles.wheels[0] + 0.53, c.axles.hitch + 1.08);
            hang(
                &mut cords,
                on(rig::CHEST, Vec3::new(0., 1.02, 0.84)),
                tip,
                0.03,
                0.012,
            );
        }
    }
    s.cords = cords;
}
