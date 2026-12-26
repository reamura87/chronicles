//! The camera and the look of a film.
//!
//! The view everybody knows from above stays what it was; this one stands
//! lower and nearer, has a long lens, and goes after the player like somebody
//! who carries it: a little late, a little ahead of where they are bound, and
//! never quite still. This is the view the game is played in; `K` still shows
//! the other one.
//!
//! The mouse takes it round the player and up and down, the wheel nearer and
//! further away, and the keys that walk go by where it looks. For that the
//! window keeps the pointer: `Esc` gives it back, a click takes it again.
//!
//! When two are close, in an embrace or with a knife, it comes round to their
//! side by itself, and time slows down while a blade goes in. The mouse can
//! take it over there as well. A step takes the camera back.
//!
//! `film` is the look: one pass over the finished picture. After a killing
//! that is also where the player's horror is seen (see `talk::blade`).
use super::*;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::window::{CursorGrabMode, PrimaryWindow};
use chronicles_core::BiologicalNeedKind;
use chronicles_motion::{bone, math::wander, together::Deed};
use figure::Pose;
use talk::{Together, ailing::Ailing, blade::Blade};

pub mod film;

/// Seconds a shot stays on somebody who is dying, and after they are dead.
const LINGERS: f32 = 27.;
const MOURNS: f32 = 7.;

/// Radians for a count of the mouse, sideways and up.
const TURNS: Vec2 = Vec2::new(0.0026, 0.0021);
/// How far down and up it may look at somebody.
const PITCH: (f32, f32) = (-0.30, 1.35);
/// What a notch of the wheel does.
const NOTCH: f32 = 0.13;

/// A value that goes softly after another one.
#[derive(Clone, Copy, Debug, Default)]
struct Soft {
    at: Vec3,
    speed: Vec3,
}

impl Soft {
    /// Critically damped: there after about `long` seconds, never past it.
    fn follow(&mut self, goal: Vec3, long: f32, dt: f32) -> Vec3 {
        let rate = 4.6 / long.max(0.01);
        let off = self.at - goal;
        let drive = self.speed + rate * off;
        let ebbs = (-rate * dt).exp();
        self.at = goal + (off + drive * dt) * ebbs;
        self.speed = (self.speed - rate * drive * dt) * ebbs;
        self.at
    }
}

/// What the camera has come close for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scene {
    who: [usize; 2],
    /// Which side of the two it is on, and for how long.
    side: f32,
    age: f32,
    /// How long something has been in the way.
    blind: f32,
    /// Since the blade came out, for one that is about a knife.
    after: Option<f32>,
    /// From where it looks at whoever was hurt, as an angle in the world.
    from: Option<f32>,
    /// The player has taken it over, and the picture is theirs.
    hand: bool,
    /// How much further away than usual the wheel has put it.
    zoom: f32,
}

/// Where the hand on the mouse holds the camera.
#[derive(Clone, Copy, Debug)]
struct Hand {
    /// Round the player, and above what the distance asks for by itself.
    yaw: f32,
    tilt: f32,
    /// Moved since the last frame, in radians, and the wheel in notches.
    moved: Vec2,
    wheel: f32,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            // From where the high view looks as well.
            yaw: std::f32::consts::FRAC_PI_4,
            tilt: 0.,
            moved: Vec2::ZERO,
            wheel: 0.,
        }
    }
}

/// From somebody towards a camera that looks at them.
fn away(yaw: f32, pitch: f32) -> Vec3 {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * Vec3::Z
}

/// Metres to the player, for the distance of the high view: 6.4 m as it
/// begins, and from the shoulders to the whole square.
fn reach(distance: f32) -> f32 {
    let far = distance / 19.;
    6.43 * far.powf(if far < 1. { 1.12 } else { 1.65 })
}

/// How high it stands by itself: lower, the nearer it is.
fn stands(far: f32) -> f32 {
    0.14 + 0.24 * ((far - 2.6) / 6.4).clamp(0., 1.)
}

#[derive(Resource, Default)]
pub struct Cinema {
    /// The player wants this camera.
    pub on: bool,
    /// Where it is this frame, and its vertical angle of view.
    pub shot: Option<(Transform, f32)>,
    /// Metres to what should be sharp, while the rest should not.
    pub focus: Option<f32>,
    eye: Soft,
    look: Soft,
    fov: f32,
    ahead: Vec3,
    was: Vec3,
    scene: Option<Scene>,
    hand: Hand,
    /// The hand as the picture shows it: a little smoother.
    yaw: f32,
    pitch: f32,
    far: f32,
    /// How much of the way out to there is free.
    room: f32,
    /// Smooth 0..=1 blend when the player is inside a completed building.
    indoor: f32,
    /// Seconds since it came from another kind of shot.
    since: f32,
    own: bool,
    /// The player wants the pointer, and the window has the mouse.
    loose: bool,
    held: bool,
    busy: bool,
    shake: f32,
    clock: f64,
    slowed: bool,
    /// Black above and below, as a share of the height.
    bars: f32,
}

impl Cinema {
    /// Whether the camera is close to somebody just now.
    pub fn close(&self) -> bool {
        self.shot.is_some() && self.scene.is_some()
    }

    /// The way the picture looks round the world, while it is this one.
    pub fn way(&self) -> Option<f32> {
        self.shot.is_some().then_some(self.hand.yaw)
    }

    /// Whether the mouse moves the camera and not a pointer.
    pub fn held(&self) -> bool {
        self.held
    }

    /// The mouse went `by`, and the wheel so many notches.
    pub fn steer(&mut self, by: Vec2, notches: f32) {
        self.hand.moved += Vec2::new(-by.x, by.y) * TURNS;
        self.hand.wheel += notches;
    }

    /// Goes to look from there, as if the hand had put it there: round the
    /// world and up in radians, and how many times as far as usual.
    pub fn stand(&mut self, yaw: f32, pitch: f32, zoom: f32) {
        self.hand.yaw = yaw;
        self.hand.tilt = pitch - stands(2.6);
        if let Some(s) = &mut self.scene {
            (s.hand, s.zoom) = (true, zoom);
        }
    }

    fn stays(&self, who: [usize; 2]) -> Option<Scene> {
        self.scene.filter(|s| s.who == who)
    }
}

/// The game as it is played, and not one of its tests or photographs.
pub fn plays() -> bool {
    talk::films() || std::env::args().skip(1).all(|a| {
        !(a == "--no-film"
            || a.starts_with("--capture")
            || a.contains("preview")
            || a == "--patrol"
            || a == "--legacy")
            || a == "--capture-knife"
    })
}

pub struct Theatre;

impl Plugin for Theatre {
    fn build(&self, app: &mut App) {
        app.insert_resource(Cinema {
            on: plays(),
            ..default()
        })
        .add_plugins(film::Film)
        .add_systems(
            Update,
            (
                hands.before(direct::follow).before(viewpoint::look),
                frame
                    .after(direct::follow)
                    .after(figure::blood::bleed)
                    .before(viewpoint::isolate),
                film::expose.after(viewpoint::sync),
                hush.after(direct::follow),
            ),
        );
    }
}

/// The mouse, the wheel and `K`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn hands(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut cinema: ResMut<Cinema>,
    mut rig: ResMut<CameraRig>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    buttons: Query<&Interaction>,
    (talk, editor, planner, settings, creation, inventory): (
        Option<Res<talk::Talk>>,
        Option<Res<studio::Editor>>,
        Option<Res<build::Planner>>,
        Option<Res<settings::Settings>>,
        Option<Res<creation::Creation>>,
        Option<Res<inventory::Inventory>>,
    ),
) {
    let c = &mut *cinema;
    let busy = talk.is_some_and(|t| t.session.is_some())
        || editor.is_some_and(|e| e.open)
        || planner.is_some_and(|p| p.open)
        || settings.is_some_and(|s| s.open)
        || creation.is_some_and(|cr| cr.open)
        || inventory.is_some_and(|inv| inv.open);
    let was = std::mem::replace(&mut c.busy, busy);
    if keys.just_pressed(KeyCode::KeyK) && !busy {
        c.on = !c.on;
    }
    if let Ok(mut window) = windows.single_mut() {
        if !window.focused {
            // Whoever comes back finds a pointer.
            c.loose = true;
        } else if !busy && !was {
            let over = buttons.iter().any(|i| *i != Interaction::None);
            if keys.just_pressed(KeyCode::Escape) {
                c.loose = !c.loose;
            } else if c.loose && mouse.just_pressed(MouseButton::Left) && !over {
                c.loose = false;
            }
        }
        // Nobody holds the mouse where the game plays by itself.
        let films = std::env::args().any(|a| a.starts_with("--capture"));
        let held = c.on && !c.loose && !busy && !films;
        if held != c.held {
            c.held = held;
            window.cursor_options.visible = !held;
            window.cursor_options.grab_mode = if held {
                CursorGrabMode::Locked
            } else {
                CursorGrabMode::None
            };
        } else if held {
            c.steer(motion.delta, 0.);
        }
    }
    if !busy {
        c.steer(
            Vec2::ZERO,
            match scroll.unit {
                MouseScrollUnit::Line => scroll.delta.y,
                MouseScrollUnit::Pixel => scroll.delta.y / 40.,
            },
        );
    }
    let wheel = std::mem::take(&mut c.hand.wheel);
    if wheel != 0. {
        let much = (-NOTCH * wheel).exp();
        match &mut c.scene {
            Some(s) => s.zoom = (s.zoom * much).clamp(0.45, 3.),
            None => rig.distance = (rig.distance * much).clamp(5., 28.),
        }
    }
}

/// How much of the way from `from` to `to` the camera can go before it is in
/// something that stands there.
fn free(
    control: &direct::Control,
    village: Option<&build::Village>,
    from: Vec3,
    to: Vec3,
) -> f32 {
    // The stone in the middle, then the stalls, the troughs and the beds.
    let tall = |kind| match kind {
        BiologicalNeedKind::Food => 2.05,
        BiologicalNeedKind::Water => 1.7,
        BiologicalNeedKind::Sleep => 0.75,
    };
    let stone = (GroundPoint { x: 0, z: -30 }, Vec3::new(0.95, 3.8, 1.1));
    let things = needs::WEST.into_iter().chain(needs::EAST).map(|s| {
        let at = GroundPoint {
            x: s.position.x,
            z: s.position.z - 9,
        };
        (at, Vec3::new(0.95, tall(s.kind), 0.7))
    });
    let mut most = 1_f32;
    let way = to - from;
    if !roster::is_procedural() {
        for (at, half) in std::iter::once(stone).chain(things) {
            let at = control.local(at);
            if at.distance(from.xz()) > way.length() + 2. {
                continue;
            }
            let base = control.floor(at.x, at.y, true);
            let low = Vec3::new(at.x - half.x, base - 0.5, at.y - half.z);
            let high = Vec3::new(at.x + half.x, base + half.y, at.y + half.z);
            if let Some(t) = enters(from, way, low, high) {
                most = most.min(t);
            }
        }
    }
    if let Some(v) = village {
        for ([wx, wz], base, half) in v.camera_walls() {
            let lx = wx - control.origin.x as f32;
            let lz = wz - control.origin.y as f32;
            if Vec2::new(lx, lz).distance(from.xz()) > way.length() + 2. {
                continue;
            }
            let low = Vec3::new(lx - half[0], base, lz - half[2]);
            let high = Vec3::new(lx + half[0], base + half[1], lz + half[2]);
            if let Some(t) = enters(from, way, low, high) {
                most = most.min(t);
            }
        }
    }
    most
}

/// Where a way goes into a box, as a share of it. One that begins inside
/// is let out.
fn enters(from: Vec3, way: Vec3, low: Vec3, high: Vec3) -> Option<f32> {
    let over = way.map(|w| if w.abs() < 1e-6 { 1e-6 } else { w }).recip();
    let (a, b) = ((low - from) * over, (high - from) * over);
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    (near <= far && (0.0..1.).contains(&near)).then_some(near)
}

/// Marks on the ground are for the view from above.
fn hush(cinema: Res<Cinema>, mut rings: Query<&mut Visibility, With<travel::Destination>>) {
    if cinema.shot.is_some() {
        for mut ring in &mut rings {
            ring.set_if_neq(Visibility::Hidden);
        }
    }
}

fn soft(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The two as the camera sees them: chests and the head of the second.
struct Two {
    chests: [Vec3; 2],
    head: Vec3,
    /// The way the face looks.
    face: Vec3,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn frame(
    mut cinema: ResMut<Cinema>,
    mut virt: ResMut<Time<Virtual>>,
    real: Res<Time<Real>>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    rig: Res<CameraRig>,
    keys: Res<ButtonInput<KeyCode>>,
    (together, blade, ailing, talk): (Res<Together>, Res<Blade>, Res<Ailing>, Res<talk::Talk>),
    (village, creation): (Option<Res<build::Village>>, Option<Res<creation::Creation>>),
    roots: Query<(&ResidentVisual, &Transform, &Pose), Without<Camera3d>>,
    camera: Query<&Transform, water_view::mirror::MainCamera>,
) {
    let c = &mut *cinema;
    let me = player.index;
    let dt = real.delta_secs().min(0.05);
    c.clock += f64::from(dt);
    let of = |i: usize| {
        let id = direct::actor(i);
        roots.iter().find(|(r, ..)| r.0 == id)
    };

    // Frame the player character from the front during World Creation while
    // keeping the Paleolithic village visible right behind them.
    if creation.as_deref().is_some_and(|cr| cr.open)
        && let Some((_, root, pose)) = of(me)
    {
        let here = root.translation + pose.slip();
        let facing = Quat::from_rotation_y(pose.facing) * Vec3::Z;
        let look = here + Vec3::Y * (0.98 * root.scale.y);
        let eye = here + facing * 3.15 + Vec3::Y * (1.22 * root.scale.y);
        c.shot = Some((
            Transform::from_translation(eye).looking_at(look, Vec3::Y),
            38.0_f32.to_radians(),
        ));
        c.focus = Some(3.15);
        c.bars = 0.0;
        return;
    }

    // Time slows while the blade goes in.
    let strike = blade.strike.filter(|s| s.who.contains(&me));
    let slow = strike.map_or(1., |s| {
        let t = s.age - s.times.hit;
        let much = soft((t + 0.30) / 0.14) * (1. - soft((t - 0.30) / 0.30));
        1. - 0.68 * much
    });
    if c.on && slow < 1. {
        virt.set_relative_speed(slow);
        c.slowed = true;
    } else if std::mem::take(&mut c.slowed) {
        virt.set_relative_speed(1.);
    }

    // What there is to come close for.
    let walks = keys.any_pressed([KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD]);
    let near = |deed| {
        matches!(
            deed,
            Deed::Hug | Deed::KissCheek | Deed::KissBrow | Deed::KissLips
        )
    };
    let pair = together.pair(me).map(|(p, _)| p).filter(|p| p.begun());
    let wants = if let Some(s) = strike {
        Some((s.who, s.age > s.times.pulls + 0.25))
    } else if let Some(of) = blade.menu {
        Some(([me, of], false))
    } else if let Some(p) = pair.filter(|p| near(p.common.deed)) {
        Some((p.who(), false))
    } else if let Some(s) = c.scene.filter(|s| {
        // They still walk up to each other.
        s.after.is_none() && !walks && together.with(s.who[0], s.who[1])
    }) {
        Some((s.who, false))
    } else {
        c.scene
            .filter(|s| s.after.is_some_and(|t| t < LINGERS) && !walks)
            .filter(|_| blade.haunted.is_none_or(|t| t < MOURNS))
            .filter(|s| ailing.lies(s.who[1]) || ailing.dying(s.who[1]))
            .map(|s| (s.who, true))
    };
    let two = wants.and_then(|(who, _)| {
        let (_, _, a) = of(who[0])?;
        let (_, _, b) = of(who[1])?;
        Some(Two {
            chests: [a, b].map(|p| p.joint(bone::CHEST)),
            head: b.eyes(),
            face: {
                let up = (b.joint(bone::HEAD) - b.joint(bone::NECK)).normalize_or(Vec3::Y);
                (b.eyes() - b.joint(bone::HEAD)).reject_from_normalized(up)
            }
            .normalize_or_zero(),
        })
    });
    let eye_now = camera.iter().next().map_or(Vec3::ZERO, |t| t.translation);
    c.scene = match (wants, &two) {
        (Some((who, after)), Some(two)) if c.on => {
            let mut s = c.stays(who).unwrap_or_else(|| {
                let line = (two.chests[1] - two.chests[0]).with_y(0.);
                let side = Vec3::Y.cross(line).dot(eye_now - two.chests[0]);
                Scene {
                    who,
                    side: if side < 0. { -1. } else { 1. },
                    age: 0.,
                    blind: 0.,
                    after: None,
                    from: None,
                    hand: false,
                    zoom: 1.,
                }
            });
            s.age += dt;
            s.after = if after {
                Some(s.after.unwrap_or(0.) + dt)
            } else {
                None
            };
            Some(s)
        }
        _ => None,
    };

    let Some((_, root, pose)) = of(me).filter(|_| c.on) else {
        c.shot = None;
        c.focus = None;
        c.bars += (0. - c.bars) * (1. - (-4. * dt).exp());
        return;
    };
    let here = root.translation + pose.slip();
    if c.shot.is_none() || c.was.distance(here) > 12. {
        // From another view, or another place altogether.
        c.was = here;
        c.ahead = Vec3::ZERO;
        c.eye.speed = Vec3::ZERO;
        c.look.speed = Vec3::ZERO;
        c.look.at = Vec3::INFINITY;
        c.room = 1.;
    }
    let pace = (here - c.was) / dt.max(1e-4);
    c.was = here;
    c.ahead += (pace.with_y(0.).clamp_length_max(6.) * 0.30 - c.ahead) * (1. - (-1.6 * dt).exp());

    // The hand on the mouse.
    let moved = std::mem::take(&mut c.hand.moved);
    if let Some(s) = &mut c.scene
        && !s.hand
        && moved.length() > 0.008
    {
        // It is taken over from where it is.
        s.hand = true;
        let off = c.eye.at - c.look.at;
        c.hand.yaw = off.x.atan2(off.z);
        c.hand.tilt = off.y.atan2(off.xz().length()) - stands(2.6);
        c.yaw = c.hand.yaw;
        c.pitch = stands(2.6) + c.hand.tilt;
        s.zoom = 1.;
        c.far = off.length();
        c.since = 9.;
        c.own = true;
    }
    let mine = c.scene.is_none_or(|s| s.hand);
    if mine != c.own {
        c.own = mine;
        c.since = 0.;
    }
    c.since += dt;
    let ceiling = village.as_deref().and_then(|v| v.interior_bounds(&control));
    c.indoor += (if ceiling.is_some() { 1. } else { 0. } - c.indoor) * (1. - (-6.5 * dt).exp());

    let far = match c.scene {
        Some(s) => 2.2 * s.zoom,
        None => {
            let out_far = reach(rig.distance);
            let in_far = out_far.clamp(1.65, 2.55);
            out_far + (in_far - out_far) * c.indoor
        }
    };
    let level = stands(if c.scene.is_some() { 2.6 } else { far });
    let max_pitch = PITCH.1 + (0.42 - PITCH.1) * c.indoor;
    if mine {
        c.hand.yaw += moved.x;
        c.hand.tilt = (c.hand.tilt + moved.y).clamp(PITCH.0 - level, max_pitch - level);
    }
    // Quick enough to be the hand's own movement, and without its steps.
    let quick = 1. - (-24. * dt).exp();
    c.yaw += (c.hand.yaw - c.yaw) * quick;
    c.pitch += (level + c.hand.tilt - c.pitch) * quick;
    c.far += (far - c.far) * (1. - (-9. * dt).exp());

    // Somebody or something that stands before the lens: from the other side
    // it may be better, and the picture cuts there.
    if let (Some(mut s), Some(two)) = (c.scene.filter(|s| !s.hand), &two) {
        let mid = if s.after.is_some() {
            two.chests[1]
        } else {
            two.chests[0].lerp(two.chests[1], 0.5)
        };
        let bad = |eye: Vec3| {
            let across = eye - mid;
            let long = across.length().max(0.1);
            talk::look::hidden(&control, eye, mid)
                || roots.iter().any(|(r, _, pose)| {
                    let chest = pose.joint(bone::CHEST);
                    let along = (chest - mid).dot(across) / long;
                    // Over one who lies there even the other one is in the way.
                    let theirs = &s.who[usize::from(s.after.is_some())..];
                    !theirs.iter().any(|i| r.0 == direct::actor(*i))
                        && (0.3..long + 0.5).contains(&along)
                        && (chest - mid - across * (along / long)).length() < 0.55
                })
        };
        let there = 2. * mid - c.eye.at;
        let there = there.with_y(c.eye.at.y);
        if s.after.is_some() {
            // What the face does is what matters now, so it goes to wherever
            // most of that is seen. It would rather stay than cut again.
            let face = two.face.with_y(0.);
            let worth = |yaw: f32| {
                let way = Quat::from_rotation_y(yaw) * Vec3::Z;
                let sight = if bad(mid + way * 2. + Vec3::Y * 0.5) {
                    2.
                } else {
                    0.
                };
                way.dot(face) - sight
            };
            let best = (0..12)
                .map(|k| k as f32 * std::f32::consts::TAU / 12.)
                .max_by(|a, b| worth(*a).total_cmp(&worth(*b)))
                .unwrap_or(0.);
            let now = s.from.map_or(-9., worth);
            s.blind = if worth(best) > now + 0.6 {
                s.blind + dt
            } else {
                0.
            };
            if s.from.is_none() || s.blind > 0.5 {
                (s.from, s.blind) = (Some(best), 0.);
                c.look.at = Vec3::INFINITY;
            }
        } else {
            (s.from, s.blind) = (None, if bad(c.eye.at) { s.blind + dt } else { 0. });
        }
        if s.after.is_none() && s.blind > 0.5 && !bad(there) {
            (s.side, s.blind) = (-s.side, 0.);
            c.look.at = Vec3::INFINITY;
        }
        c.scene = Some(s);
    }

    let hold = |key: u64, rate: f32| 0.5 * wander(0xf11, key, c.clock, rate);
    let (mut eye, look, fov, long, focus) = match (&c.scene, &two) {
        (Some(s), Some(two)) if s.hand => {
            let at = if s.after.is_some() {
                two.chests[1].lerp(two.head, 0.5)
            } else {
                two.chests[0].lerp(two.chests[1], 0.55)
            };
            (at, at, 36., 1., c.far)
        }
        (Some(s), Some(two)) => {
            let line = (two.chests[1] - two.chests[0])
                .with_y(0.)
                .normalize_or(Vec3::Z);
            let side = Vec3::Y.cross(line) * s.side;
            let mid = two.chests[0].lerp(two.chests[1], 0.55);
            match s.after {
                Some(t) => {
                    // Down with them, and slowly nearer to the face.
                    let near = soft(t / 14.);
                    let at = two.chests[1].lerp(two.head, 0.35 + 0.35 * near);
                    let far = (2.15 - 0.75 * near) * s.zoom;
                    // Slowly round them, as long as it stays there.
                    let yaw = s.from.unwrap_or(0.) + 0.10 * soft(t / 14.);
                    let from = Quat::from_rotation_y(yaw) * Vec3::Z;
                    let up = 0.42 + 0.30 * near;
                    let eye = at + from * far + Vec3::Y * up;
                    (eye, at, 34., 1.5, (two.head - eye).length())
                }
                None => {
                    let slides = 0.35 * soft(s.age / 5.);
                    let far = (2.35 - slides) * s.zoom;
                    let eye = mid + side * far - line * (0.95 - 0.5 * slides) + Vec3::Y * 0.16;
                    let look = mid + Vec3::Y * 0.05 + line * 0.06;
                    (eye, look, 36., 1.0, (two.chests[1] - eye).length())
                }
            }
        }
        _ => {
            let t = ((c.far - 2.6) / 6.4).clamp(0., 1.);
            // Nearer than that it is their face and shoulders it is at.
            let near = soft((2.8 - c.far * c.room) / 1.4);
            let up = (1.22 - 0.30 * t + 0.24 * near) * (1. - c.indoor) + 1.44 * c.indoor;
            let spine = here + Vec3::Y * up * root.scale.y;
            let side_dist = 0.42 * c.indoor;
            let side_off = if side_dist > 0.005 {
                let right = Quat::from_rotation_y(c.yaw) * Vec3::X;
                let probe = side_dist + 0.22;
                let r_clear = free(&control, village.as_deref(), spine, spine + right * probe);
                let l_clear = free(&control, village.as_deref(), spine, spine - right * probe);
                let (dir, clear) = if r_clear >= l_clear {
                    (right, r_clear)
                } else {
                    (-right, l_clear)
                };
                dir * side_dist * clear
            } else {
                Vec3::ZERO
            };
            let look = spine + side_off + c.ahead * (1. - 0.7 * near) * (1. - 0.85 * c.indoor);
            let fov = 34. + 24. * c.indoor;
            (look, look, fov, 0.75, c.far)
        }
    };
    let first = c.look.at.x.is_infinite();
    if first {
        (c.look.at, c.fov, c.since) = (look, fov, 9.);
        (c.yaw, c.pitch, c.far) = (c.hand.yaw, level + c.hand.tilt, far);
    }
    let settled = soft((c.since - 0.35) / 0.8);
    let look = c.look.follow(look, 0.8 * long, dt);
    let mut long = long;
    if mine {
        // Round what it looks at, and at once where the hand puts it.
        let way = away(c.yaw + 0.05 * hold(1, 0.05), c.pitch) * c.far;
        let room = free(&control, village.as_deref(), look, look + way);
        let pad = 0.22 - 0.06 * c.indoor;
        let min_back = 0.55 + 0.17 * c.indoor;
        let room = if room < 1. {
            (room - pad / c.far).max(min_back / c.far)
        } else {
            1.
        };
        let rate = if room < c.room { 16. } else { 2.5 };
        c.room += (room - c.room) * (1. - (-rate * dt).exp());
        eye = look + way * c.room;
        long += (0.05 - long) * settled;
    }
    // Never in the ground, nor in a hill between the two.
    for k in 1..=8 {
        let t = k as f32 / 8.;
        let p = look.lerp(eye, t);
        let under = control.floor(p.x, p.z, true) + 0.30 - p.y;
        if under > 0. {
            eye.y += under / t;
        }
    }
    if let Some((floor_y, ceil_y)) = ceiling {
        eye.y = eye.y.clamp(floor_y + 0.55, ceil_y - 0.28);
    }
    if first {
        c.eye.at = eye;
    }
    let eye = c.eye.follow(eye, long, dt);
    c.fov += (fov - c.fov) * (1. - (-3. * dt).exp());

    // It is carried by hand, and starts when the blade goes in.
    let hit = blade.struck.map_or(0., |t| (-t * 5.).exp());
    c.shake = hit;
    let haunted = blade.haunted.map_or(0., film::horror);
    let sways = 0.0035 + 0.030 * hit + 0.012 * haunted;
    let quick = 0.45 + 7.5 * hit + 0.35 * haunted;
    let sway = Vec3::new(hold(11, quick), hold(12, quick), 0.4 * hold(13, quick)) * 2. * sways;
    let turn = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let turn = turn.with_rotation(turn.rotation * Quat::from_scaled_axis(sway));
    c.shot = Some((turn, c.fov.to_radians()));
    let close = c.scene.is_some() && talk.session.is_none();
    c.focus = close.then_some(focus);
    let bars = if close { 0.085 } else { 0. };
    c.bars += (bars - c.bars) * (1. - (-3.2 * dt).exp());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_arrives_softly_and_does_not_overshoot() {
        let mut s = Soft::default();
        let mut most = 0_f32;
        for _ in 0..120 {
            most = most.max(s.follow(Vec3::X, 1., 1. / 60.).x);
        }
        assert!(most <= 1.0001 && s.at.x > 0.99, "{} at most {most}", s.at.x);
        let far = |t: usize| {
            let mut s = Soft::default();
            (0..t).fold(0., |_, _| s.follow(Vec3::X, 1., 1. / 60.).x)
        };
        assert!(far(3) < 0.05 && far(30) > 0.6);
    }

    #[test]
    fn the_wheel_goes_from_the_shoulders_to_the_square() {
        // As it was before there was a wheel.
        assert!((reach(19.) - 6.43).abs() < 0.01);
        assert!((1.2..1.7).contains(&reach(5.)), "{}", reach(5.));
        assert!((11.0..13.).contains(&reach(28.)), "{}", reach(28.));
        assert!((5..28).all(|d| reach(d as f32) < reach(d as f32 + 1.)));
    }

    #[test]
    fn the_mouse_turns_the_picture_the_way_it_goes() {
        let mut c = Cinema::default();
        let ahead = |c: &Cinema| -away(c.hand.yaw + c.hand.moved.x, 0.2);
        let (was, right) = (ahead(&c), away(c.hand.yaw, 0.).cross(Vec3::NEG_Y));
        c.steer(Vec2::new(100., 0.), 0.);
        assert!(ahead(&c).dot(right) > was.dot(right) + 0.1);
        // Towards the player it looks down more, and so it goes up.
        c.steer(Vec2::new(0., 100.), 0.);
        assert!(c.hand.moved.y > 0.1 && away(0., 0.5).y > away(0., 0.2).y);
    }

    #[test]
    fn the_mouse_belongs_to_the_camera_until_escape() {
        let mut app = App::new();
        app.insert_resource(Cinema {
            on: true,
            ..default()
        })
        .insert_resource(CameraRig {
            target: Vec3::ZERO,
            distance: 19.,
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .add_systems(Update, hands);
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow));
        let window = window.id();
        let seen = |app: &App| {
            let w = app.world().get::<Window>(window).unwrap();
            w.cursor_options.visible
        };
        app.update();
        assert!(!seen(&app));
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::X * 50.;
        app.update();
        let moved = |app: &App| app.world().resource::<Cinema>().hand.moved.x;
        assert!(moved(&app) < -0.1);
        // The wheel brings it nearer.
        app.world_mut()
            .resource_mut::<AccumulatedMouseScroll>()
            .delta = Vec2::Y * 2.;
        app.update();
        assert!(app.world().resource::<CameraRig>().distance < 16.);
        // Escape gives the pointer back, and then nothing turns.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let was = moved(&app);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        assert!(seen(&app) && moved(&app) == was);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(!seen(&app));
    }

    #[test]
    fn the_camera_stays_before_what_stands_there() {
        let (low, high) = (Vec3::new(2., 0., -1.), Vec3::new(3., 2., 1.));
        let at = |from, to: Vec3| enters(from, to - from, low, high);
        let eyes = Vec3::Y * 1.3;
        assert_eq!(at(eyes, Vec3::new(4., 1.3, 0.)), Some(0.5));
        assert_eq!(at(eyes, Vec3::new(1.5, 1.3, 0.)), None);
        assert_eq!(at(eyes, Vec3::new(4., 6., 0.)), None);
        assert_eq!(at(eyes, Vec3::new(0., 1.3, 4.)), None);
        assert_eq!(at(Vec3::new(2.5, 1., 0.), Vec3::X * 9.), None);
    }

    #[test]
    fn horror_comes_at_once_and_leaves_slowly() {
        use talk::blade::HAUNTS;
        assert!(film::horror(0.) < 0.05 && film::horror(1.) > 0.8);
        assert!(film::horror(10.) > film::horror(28.));
        assert!(film::horror(HAUNTS) < 0.01);
        let beats = (0..400).map(|k| film::beat(k as f32 * 0.02));
        assert!(beats.fold(0., f32::max) <= 1.);
    }
}
