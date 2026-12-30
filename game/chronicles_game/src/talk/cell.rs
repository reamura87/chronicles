//! A cage of bars for whoever has broken the law or was taken in a war: one
//! sits it out, buys oneself out, or works on the lock.
//!
//! It stands in the open near the watch, so that everybody sees who is in
//! it. Who shuts it learns in [`Cell::over`] how it ended.
use super::cards::{Card, Cards, Deck, Lock, Of};
use super::style::unit;
use super::*;
use chronicles_core::WalkArea;
use chronicles_mind::era::Age;
use skin::{Ink, Sign};

/// Half as wide as the cage, and how far one can go in it.
const HALF: f32 = 1.35;
const ROOM: f32 = 0.85;
const HIGH: f32 = 2.15;
/// Pins of a lock, and slips until somebody hears it.
const PINS: u8 = 3;
const SLIPS: u8 = 3;
/// Asleep the time goes by so much faster.
const DREAMS: f32 = 5.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Over {
    /// They sat all of it.
    Served,
    Paid,
    Fled,
}

#[derive(Clone, Copy, Debug)]
struct Held {
    at: Vec2,
    /// Seconds still to sit, and in all.
    left: f32,
    all: f32,
    /// Coins that open it, and who takes them.
    sum: u64,
    keeper: usize,
    sleeps: bool,
    picks: bool,
    pins: u8,
    slips: u8,
    age: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Cell {
    held: Option<Held>,
    over: Option<Over>,
    /// Where the cage stands, and for how much longer once it is empty.
    stands: Option<(Vec2, f32)>,
}

impl Cell {
    pub fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// How it ended, once.
    pub(super) fn over(&mut self) -> Option<Over> {
        self.over.take()
    }

    pub(super) fn shuts(&mut self, at: Vec2, seconds: f32, sum: u64, keeper: usize) {
        self.over = None;
        self.stands = Some((at, f32::INFINITY));
        self.held = Some(Held {
            at,
            left: seconds,
            all: seconds,
            sum,
            keeper,
            sleeps: false,
            picks: false,
            pins: 0,
            slips: 0,
            age: 0.,
        });
    }
}

/// Somewhere near `about` with room for a cage.
pub(super) fn place(area: &WalkArea, about: Vec2) -> Option<Vec2> {
    let ground = |p: Vec2| chronicles_core::GroundPoint {
        x: (p.x * 10.).round() as i32,
        z: (p.y * 10.).round() as i32,
    };
    let fits = |p: &Vec2| {
        (-2..=2)
            .all(|x| (-2..=2).all(|z| area.open(ground(*p + Vec2::new(x as f32, z as f32) * 0.85))))
    };
    (0..9)
        .flat_map(|r| (0..16).map(move |k| (r, k)))
        .map(|(r, k)| {
            let a = k as f32 * std::f32::consts::TAU / 16.;
            about + Vec2::from_angle(a) * (4. + 2.5 * r as f32)
        })
        .find(fits)
}

fn moves(engine: &mut SimulationEngine, control: &mut direct::Control, me: usize, to: Vec2) {
    let to = chronicles_core::GroundPoint {
        x: (to.x * 10.).round() as i32,
        z: (to.y * 10.).round() as i32,
    };
    let _ = engine.relocate_debug(&direct::actor(me), to, &planet::bounds());
    control.trail = None;
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut cell: ResMut<Cell>,
    mut cards: ResMut<Cards>,
    mut talk: ResMut<Talk>,
    mut session: ResMut<SimulationSession>,
    mut control: ResMut<direct::Control>,
    folk: Res<folk::Folk>,
    player: Res<market::Player>,
    sound: Option<Res<soundscape::Sound>>,
    time: Res<Time>,
) {
    let engine = &mut session.0;
    let cell = &mut *cell;
    if engine.is_paused() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    if let Some((_, left)) = &mut cell.stands {
        *left -= dt;
    }
    cell.stands = cell.stands.filter(|s| s.1 > 0.);
    let me = player.index;
    let Some(h) = &mut cell.held else {
        cards.folds(Of::Cell);
        cards.lock = None;
        return;
    };
    let lang = folk.society.lang;
    let own = (engine.tick() % 4) as u8;
    let play = |what, loud: f32| {
        if let Some(s) = sound.as_deref() {
            s.trigger_timber(what, own, loud, 0., 1.);
        }
    };
    use soundscape::timber_audio::TimberSfx;
    if h.age == 0. {
        play(TimberSfx::SwordClash, 0.4);
    }
    h.age += dt;
    h.left -= dt * if h.sleeps { DREAMS } else { 1. };
    // The bars.
    let here = spot(engine, me).unwrap_or(h.at);
    let off = here - h.at;
    if off.abs().max_element() > ROOM + 0.05 {
        let to = h.at + off.clamp(Vec2::splat(-ROOM), Vec2::splat(ROOM));
        moves(engine, &mut control, me, to);
    }
    if h.sleeps {
        control.pace = 0.;
    }

    let purse = engine
        .world()
        .resources
        .balance(&direct::actor(me))
        .unwrap_or(0);
    let mut over = (h.left <= 0.).then_some(Over::Served);
    match cards.takes(Of::Cell) {
        Some(0) => h.sleeps = !h.sleeps,
        Some(1) => {
            h.picks = !h.picks;
            h.sleeps = false;
        }
        Some(2) if purse >= h.sum => over = Some(Over::Paid),
        _ => {}
    }
    let tries = std::mem::take(&mut cards.tries);
    cards.lock = h.picks.then(|| {
        // To and fro, faster with each pin that holds.
        let quick = 0.50 + 0.17 * f32::from(h.pins);
        let t = (h.age * quick).rem_euclid(2.);
        let key = u64::from(h.pins) * 8 + u64::from(h.slips);
        Lock {
            needle: if t > 1. { 2. - t } else { t },
            at: 0.18 + 0.64 * unit((h.at.x * 7.).to_bits().into(), key, 0x10C),
            wide: 0.17 - 0.025 * f32::from(h.pins),
            pins: [h.pins, PINS],
        }
    });
    if let Some(l) = cards.lock.filter(|_| tries) {
        if (l.needle - l.at).abs() <= 0.5 * l.wide {
            h.pins += 1;
            play(TimberSfx::SwordSwing, 0.35);
            if h.pins >= PINS {
                over = Some(Over::Fled);
            }
        } else {
            h.slips += 1;
            play(TimberSfx::SwordClash, 0.3);
            if h.slips >= SLIPS {
                // Somebody comes and looks.
                (h.pins, h.slips, h.picks) = (0, 0, false);
                h.left += 15.;
                h.all = h.all.max(h.left);
                let text = lang.pick(
                    "Hands off that lock! That is a longer stay for you.",
                    "Jauhkan tanganmu dari gembok itu! Masa tahananmu ditambah.",
                );
                talk.notice = Some((text.to_owned(), 0.));
            }
        }
    }
    if let Some(over) = over {
        let (at, sum) = (h.at, h.sum);
        if over == Over::Paid && sum > 0 {
            let pays = chronicles_core::ResourceAction::Pay {
                from: direct::actor(me),
                to: direct::actor(h.keeper),
                amount: sum,
            };
            if h.keeper != me {
                needs::tries(engine, pays);
            }
        }
        cell.held = None;
        cell.over = Some(over);
        cell.stands = Some((at, 90.));
        cards.folds(Of::Cell);
        cards.lock = None;
        moves(engine, &mut control, me, at + Vec2::Y * (HALF + 1.1));
        return;
    }
    let sum = h.sum;
    let clock = h.left.ceil() as u32;
    let mut all = vec![
        Card::new(
            Sign::Sleep,
            if h.sleeps { Ink::Good } else { Ink::Main },
            format!("{}:{:02}", clock / 60, clock % 60),
        ),
        Card::new(
            Sign::Lock,
            if h.picks { Ink::Good } else { Ink::Main },
            format!("{}/{PINS}", h.pins),
        ),
    ];
    if sum > 0 {
        all.push(Card::coins(format!("-{sum}"), purse < sum));
    }
    cards.lays(Deck {
        of: Of::Cell,
        says: lang
            .pick(
                "Behind bars. Sit it out, or see to the lock.",
                "Di balik jeruji. Jalani hukumanmu, atau akali gemboknya.",
            )
            .to_owned(),
        cards: all,
        left: h.left / h.all.max(1.),
    });
}

/// The cage: posts and beams of wood, bars of iron or of wood.
fn cage(age: Age) -> [Mesh; 2] {
    let block = |size: Vec3, at: Vec3| Mesh::from(Cuboid::from_size(size)).translated_by(at);
    let join = |all: Vec<Mesh>| {
        let mut all = all.into_iter();
        let mut out = all.next().expect("something");
        for m in all {
            let _ = out.merge(&m);
        }
        out
    };
    let (mut wood, mut bars) = (Vec::new(), Vec::new());
    let post = 0.13;
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let at = Vec3::new(x * HALF, 0.5 * HIGH - 0.2, z * HALF);
            wood.push(block(Vec3::new(post, HIGH + 0.4, post), at));
        }
        for y in [0.06, HIGH] {
            let long = Vec3::new(2. * HALF, 0.11, 0.11);
            wood.push(block(long, Vec3::new(0., y, x * HALF)));
            wood.push(block(long.zyx(), Vec3::new(x * HALF, y, 0.)));
        }
    }
    let thick = if age == Age::Stone { 0.055 } else { 0.026 };
    let n = if age == Age::Stone { 9 } else { 13 };
    for k in 1..n {
        let a = -HALF + 2. * HALF * k as f32 / n as f32;
        let up = Vec3::new(thick, HIGH, thick);
        for s in [-1., 1.] {
            bars.push(block(up, Vec3::new(a, 0.5 * HIGH, s * HALF)));
            bars.push(block(up, Vec3::new(s * HALF, 0.5 * HIGH, a)));
        }
        // And over the head.
        let over = Vec3::new(thick, thick, 2. * HALF);
        bars.push(block(over, Vec3::new(a, HIGH, 0.)));
    }
    // Half-way up, and the lock.
    for s in [-1., 1.] {
        let long = Vec3::new(2. * HALF, 0.05, 0.03);
        bars.push(block(long, Vec3::new(0., 1.05, s * HALF)));
        bars.push(block(long.zyx(), Vec3::new(s * HALF, 1.05, 0.)));
    }
    let lock = Vec3::new(0.14, 0.17, 0.07);
    bars.push(block(lock, Vec3::new(0.35, 1.05, HALF + 0.05)));
    [join(wood), join(bars)]
}

#[derive(Component)]
pub(crate) struct Cage(Vec2, IVec2);

pub(crate) fn show(
    mut commands: Commands,
    cell: Res<Cell>,
    control: Option<Res<direct::Control>>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    old: Query<(Entity, &Cage)>,
) {
    let Some(control) = control else { return };
    let at = cell.stands.map(|s| s.0);
    for (e, c) in &old {
        if at == Some(c.0) && c.1 == control.origin {
            return;
        }
        commands.entity(e).despawn();
    }
    let Some(at) = at else { return };
    let age = skin::age();
    let p = at - control.origin.as_vec2();
    let [wood, bars] = cage(age);
    let timber = Color::srgb(0.24, 0.155, 0.09);
    let iron = age != Age::Stone;
    let looks = [
        (wood, timber, 0., 0.9),
        (
            bars,
            if iron {
                Color::srgb(0.20, 0.19, 0.18)
            } else {
                timber
            },
            if iron { 0.8 } else { 0. },
            if iron { 0.55 } else { 0.9 },
        ),
    ];
    commands
        .spawn((
            Cage(at, control.origin),
            Transform::from_xyz(p.x, control.floor(p.x, p.y, false), p.y),
            Visibility::default(),
            Name::new("Cell"),
        ))
        .with_children(|c| {
            for (mesh, base_color, metallic, perceptual_roughness) in looks {
                c.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color,
                        metallic,
                        perceptual_roughness,
                        ..default()
                    })),
                ));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::MeshAabb;

    #[test]
    fn a_cage_has_room_for_one_and_bars_all_round() {
        for age in Age::ALL {
            for m in cage(age) {
                let b = m.compute_aabb().unwrap();
                assert!(b.half_extents.x < HALF + 0.15 && b.half_extents.z < HALF + 0.15);
                assert!(b.half_extents.y * 2. > 2.);
            }
        }
        const { assert!(ROOM + 0.3 < HALF) };
    }
}
