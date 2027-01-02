//! What the people of a town are about all day: they look over the wares on
//! the market and carry home what they bought, bring boxes and sacks from
//! where they are piled up to where they are wanted, take somebody a thing to
//! the door, stand behind a stall, and beat iron at the forge.
//!
//! An errand is a walk, something for the hands, and another walk. It is not
//! saved: after a load everybody thinks of something new. At most one way is
//! looked for at a time, however many people there are.
//!
//! Whoever plays can be hired for it. Then the same errand waits for them to
//! come and press the key.
use super::{
    kit::{self, Kit},
    stand, statue,
    surface::{Materials, Surface::*},
    *,
};
use crate::life::{self, DailyPhase};
use chronicles_build::town::{Pattern, ThingKind, Town};
use chronicles_core::{WalkArea, WalkingRoute};
use chronicles_mind::hire::Calling;
use chronicles_motion::act::Act;
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};

/// Decimetres a tick, with empty hands and with full ones.
const PACE: [u32; 2] = [5, 4];
/// Seconds between two looks for a way.
const THINKS: f32 = 0.35;
/// How far in front of the feet a load stands, in metres.
const REACH: f32 = 0.46;
/// Height of a table on the market, and of the hands on something that stands
/// on the ground.
const TABLE: f32 = 0.98;
const GROUND: f32 = 0.15;
/// Seconds a load takes from the arms to the shoulder.
const HEAVE: f32 = 0.75;
/// Seconds to turn to what they came for.
const TURNS: f32 = 0.9;
/// Seconds one blow of the hammer takes, when it lands, and how many of them
/// a piece takes.
pub(crate) const BLOW: f32 = 1.15;
const LANDS: f32 = 0.56;
const BLOWS: u32 = 5;
/// How near the player has to be to do it, in decimetres.
const HANDY: i32 = 13;
/// How many mind a stall at once: one in so many.
const KEEPERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Load {
    Crate,
    Basket,
    Sack,
    Wood,
    Jar,
}

impl Load {
    const ALL: [Load; 5] = [Self::Crate, Self::Basket, Self::Sack, Self::Wood, Self::Jar];

    /// Whether it goes on the shoulder.
    fn high(self) -> bool {
        matches!(self, Self::Sack | Self::Wood | Self::Jar)
    }

    fn of(pattern: Pattern, seed: u64, k: i32) -> Self {
        let from: &[Self] = match pattern {
            Pattern::Camp => &[Self::Wood, Self::Basket, Self::Wood],
            Pattern::Grid => &[Self::Jar, Self::Basket, Self::Crate, Self::Sack],
            Pattern::Grown => &[Self::Sack, Self::Crate, Self::Basket, Self::Wood],
        };
        from[(kit::roll(seed, k, 91) * from.len() as f32) as usize % from.len()]
    }

    /// As two hands hold it, their middle at zero. What goes on the shoulder
    /// lies across.
    fn mesh(self) -> Mesh {
        let mut k = Kit::new(1., false, true);
        let v = Vec3::new;
        let along = Transform::from_rotation(Quat::from_rotation_z(-PI / 2.));
        match self {
            Self::Crate => statue::crate_box(&mut k, v(0., -0.13, 0.), 0.20, 0.9),
            Self::Basket => {
                let straw = v(0.98, 0.80, 0.52);
                let side = [
                    (0.15, -0.12),
                    (0.19, -0.02),
                    (0.225, 0.12),
                    (0.235, 0.14),
                    (0.215, 0.14),
                    (0.17, 0.02),
                    (0.02, -0.02),
                ];
                k.turned(Vec3::ZERO, &side, 20, 0.012, Wattle, straw);
                for i in 0..13 {
                    let a = i as f32 * TAU * 0.382;
                    let r = 0.045 * (i as f32).sqrt();
                    let c = [v(1.1, 0.34, 0.20), v(0.62, 0.80, 0.30), v(1.1, 0.78, 0.30)];
                    let at = v(a.sin() * r, 0.13 + 0.03 * (1. - r * 6.), a.cos() * r);
                    k.stone(at, Vec3::splat(0.042), i, Clay, c[i as usize % 3]);
                }
            }
            Self::Sack => {
                k.at = along.with_translation(v(-0.32, 0.10, 0.));
                statue::sack(&mut k, Vec3::ZERO, 0.95, 5);
            }
            Self::Wood => {
                for i in 0..11 {
                    let a = i as f32 * TAU * 0.382;
                    let r = 0.036 * (i as f32).sqrt();
                    let (y, z) = (0.07 + r * a.sin(), r * a.cos());
                    let (l, d) = (kit::roll(9, i, 1) * 0.06, kit::roll(9, i, 2) * 0.05);
                    let tint = Vec3::splat(0.62 + 0.3 * kit::roll(9, i, 3));
                    let (from, to) = (v(-0.40 - l, y, z), v(0.40 + d, y, z));
                    k.rod(from, to, [0.024, 0.019], 6, Pole, tint);
                }
                for x in [-0.22, 0.24] {
                    let ring: Vec<_> = (0..=14)
                        .map(|i| {
                            let a = i as f32 * TAU / 14.;
                            (v(x, 0.07 + 0.142 * a.sin(), 0.142 * a.cos()), 0.009)
                        })
                        .collect();
                    k.tube(&ring, 5, Cloth, v(0.72, 0.58, 0.40));
                }
            }
            Self::Jar => {
                k.at = along.with_translation(v(-0.36, 0.10, 0.));
                let side = [
                    (0.012, 0.),
                    (0.030, 0.05),
                    (0.105, 0.20),
                    (0.140, 0.36),
                    (0.120, 0.48),
                    (0.045, 0.57),
                    (0.036, 0.68),
                    (0.056, 0.72),
                    (0.030, 0.72),
                ];
                let clay = v(1.02, 0.66, 0.46);
                k.turned(Vec3::ZERO, &side, 18, 0., Clay, clay);
                for s in [-1., 1.] {
                    let ear = [
                        (v(0.11 * s, 0.49, 0.), 0.013),
                        (v(0.125 * s, 0.60, 0.), 0.013),
                        (v(0.04 * s, 0.67, 0.), 0.012),
                    ];
                    k.tube(&ear, 6, Clay, clay);
                }
            }
        }
        k.home();
        k.mesh()
    }
}

/// Where somebody stands to have something before them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Site {
    at: GroundPoint,
    dir: Vec2,
    /// How high the hands find it.
    high: f32,
}

/// What an errand is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Errand,
    /// Behind this stall until the market closes.
    Keeps(usize),
    /// At the anvil.
    Beats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// On the way there.
    Goes,
    /// Looking over what is there.
    Looks,
    Lifts,
    /// On the way with it.
    Bears,
    Puts,
}

#[derive(Clone, Debug)]
struct Job {
    kind: Kind,
    from: Site,
    /// What is taken from there, and where to.
    load: Option<(Load, Site)>,
    /// Seconds they look the wares over first.
    looks: f32,
    stage: Stage,
    since: f32,
    /// Which movement this is, so that the body knows a new one.
    turn: u32,
    tries: u8,
    /// Somebody talks to them, or they are hungry.
    waits: bool,
}

/// What lies where they left it.
#[derive(Clone, Copy, Debug)]
struct Left(Load, Site);

/// What the body of somebody at work does.
#[derive(Clone, Copy)]
pub(crate) struct Work {
    pub act: Act,
    pub age: f32,
    pub turn: u32,
    /// What they are about, in the scene.
    pub at: Vec3,
    /// Whether they turn to it.
    pub turns: bool,
}

#[derive(Default)]
struct Places {
    key: (u64, usize),
    /// Places before the stalls, and which stall it is.
    stalls: Vec<Site>,
    of: Vec<usize>,
    /// Behind each stall, for whoever minds it.
    counters: Vec<Site>,
    stores: Vec<Site>,
    forge: Option<Site>,
}

/// Something for the player to do.
pub(crate) struct Prompt {
    /// Where the wheel hangs.
    pub at: Vec3,
    pub to: GroundPoint,
    /// Near enough to do it.
    pub near: bool,
    pub done: f32,
    pub calling: Calling,
    /// They have it in their hands.
    pub bears: bool,
}

#[derive(Resource, Default)]
pub(crate) struct Chores {
    jobs: Vec<Option<Job>>,
    left: Vec<Option<Left>>,
    /// Seconds until they think of something new.
    rest: Vec<f32>,
    places: Places,
    /// Nobody gets there.
    shut: Vec<GroundPoint>,
    think: f32,
    turn: u32,
    /// How many things were brought where they belong.
    pub brought: u32,
    /// Who took something from which stall since somebody last asked.
    pub sold: Vec<(usize, usize)>,
    /// The player presses the key for work.
    pub press: bool,
    /// Blows of the player on the piece that lies on the anvil.
    blows: u32,
    /// Hammers that came down since somebody last asked.
    pub rang: Vec<usize>,
    pub(super) lanes: std::sync::Arc<chronicles_core::Lanes>,
    /// Who works a bed of the fields, and how.
    tends: Vec<Option<Work>>,
}

impl Chores {
    /// `i` goes to work on the bed at a point, with the hoe or with their
    /// hands, or leaves it.
    pub(super) fn digs(&mut self, i: usize, bed: Option<(Vec3, bool, u32)>) {
        if self.tends.len() <= i {
            self.tends.resize(i + 1, None);
        }
        self.tends[i] = bed.map(|(at, hoe, turn)| Work {
            act: if hoe { Act::Mine } else { Act::Browse },
            age: 0.,
            turn: turn.wrapping_mul(64),
            at,
            turns: true,
        });
    }

    pub(super) fn age(&mut self, i: usize, t: f32) {
        if let Some(Some(w)) = self.tends.get_mut(i) {
            let blow = if w.act == Act::Mine { BLOW } else { f32::MAX };
            let n = (t / blow).floor();
            w.turn = (w.turn & !63) + n as u32;
            w.age = t - if n > 0. { n * blow } else { 0. };
        }
    }

    fn hoes(&self) -> impl Iterator<Item = usize> + '_ {
        let hoe = |w: &Option<Work>| w.as_ref().is_some_and(|w| w.act == Act::Mine);
        let all = self.tends.iter().enumerate();
        all.filter(move |(_, w)| hoe(w)).map(|(i, _)| i)
    }
}

fn near(a: GroundPoint, b: GroundPoint, dm: i32) -> bool {
    (a.x - b.x).abs().max((a.z - b.z).abs()) < dm
}

/// Where one stands before the things of a town.
fn places(town: &Town, area: &WalkArea) -> Places {
    let mut out = Places::default();
    for t in &town.things {
        let stall = match t.kind {
            ThingKind::Stall => true,
            ThingKind::HideRack => town.pattern == Pattern::Camp,
            _ => false,
        };
        let store = matches!(
            t.kind,
            ThingKind::Crates | ThingKind::Cart | ThingKind::Barrels | ThingKind::Woodpile
        ) || town.pattern == Pattern::Camp && t.kind == ThingKind::Fire;
        let forge = t.kind == ThingKind::Forge;
        if !stall && !store && !forge {
            continue;
        }
        let (half, deep) = t.kind.half();
        let front = Vec2::new(t.facing.yaw().sin(), t.facing.yaw().cos());
        let spot = |way: Vec2, far: f32, aside: f32| {
            let p = Vec2::from(t.at) + way * far + way.perp() * aside;
            GroundPoint {
                x: (p.x * 10.).round() as i32,
                z: (p.y * 10.).round() as i32,
            }
        };
        if forge {
            let far = [0.5, 0.6, 0.7].map(|f| deep as f32 * 0.1 + f);
            out.forge = far
                .into_iter()
                .map(|f| spot(front, f, 0.))
                .find(|at| area.open(*at))
                .map(|at| Site {
                    at,
                    dir: -front,
                    high: 0.62,
                });
            continue;
        }
        if stall {
            // Whoever minds it needs room behind the table.
            let behind = [0., 0.5, -0.5, 0.9, -0.9]
                .into_iter()
                .map(|aside| spot(-front, deep as f32 * 0.1 + 0.45, aside))
                .find(|at| area.open(*at));
            let Some(at) = behind else { continue };
            out.counters.push(Site {
                at,
                dir: front,
                high: TABLE,
            });
        }
        for side in 0..4 {
            // Wares are looked at from the front.
            if stall && side > 0 {
                break;
            }
            let yaw = t.facing.yaw() + side as f32 * PI / 2.;
            let out_by = if side % 2 == 0 { deep } else { half };
            let way = Vec2::new(yaw.sin(), yaw.cos());
            let steps: &[f32] = if stall { &[-0.85, 0., 0.85] } else { &[0.] };
            for s in steps {
                let p = Vec2::from(t.at) + way * (out_by as f32 * 0.1 + 0.55) + way.perp() * *s;
                let at = GroundPoint {
                    x: (p.x * 10.).round() as i32,
                    z: (p.y * 10.).round() as i32,
                };
                if !area.open(at) {
                    continue;
                }
                let high = if stall { TABLE } else { GROUND };
                let site = Site {
                    at,
                    dir: -way,
                    high,
                };
                if stall {
                    out.stalls.push(site);
                    out.of.push(out.counters.len() - 1);
                } else {
                    out.stores.push(site);
                }
            }
        }
    }
    out
}

impl Chores {
    /// Before somebody's own door.
    fn door(e: &roster::ResidentEntry) -> Option<Site> {
        let at = e.yard_spot?;
        let way = Vec2::new((e.home.x - at.x) as f32, (e.home.z - at.z) as f32);
        Some(Site {
            at,
            dir: way.normalize_or(Vec2::NEG_Y),
            high: GROUND,
        })
    }

    fn taken(&self, at: GroundPoint) -> bool {
        self.used(at) || self.shut.contains(&at)
    }

    fn used(&self, at: GroundPoint) -> bool {
        let of = |j: &Job| {
            let bears = matches!(j.stage, Stage::Bears | Stage::Puts);
            near(j.from.at, at, 8) && !bears || j.load.is_some_and(|l| near(l.1.at, at, 8))
        };
        self.jobs.iter().flatten().any(of)
    }

    pub fn stalls(&self) -> usize {
        self.places.counters.len()
    }

    /// Whether the key for work does something for `me` at `at`.
    pub fn handy(&self, me: usize, at: GroundPoint) -> bool {
        self.jobs.get(me).is_some_and(|j| {
            j.as_ref().is_some_and(|j| {
                let goal = match (j.stage, j.load) {
                    (Stage::Bears, Some(l)) => l.1.at,
                    (Stage::Goes | Stage::Looks, _) => j.from.at,
                    _ => return false,
                };
                near(at, goal, HANDY)
            })
        })
    }

    /// Who stands behind a stall now.
    pub fn keeper(&self, stall: usize) -> Option<usize> {
        self.jobs.iter().position(|j| {
            j.as_ref()
                .is_some_and(|j| j.kind == Kind::Keeps(stall) && j.stage == Stage::Looks)
        })
    }

    /// The stall one stands before at `at`, and whoever minds it.
    pub fn stall_at(&self, at: GroundPoint) -> Option<(usize, usize)> {
        let of = |(s, &k): (&Site, &usize)| near(s.at, at, 11).then_some(k);
        let stall = self
            .places
            .stalls
            .iter()
            .zip(&self.places.of)
            .find_map(of)?;
        Some((stall, self.keeper(stall)?))
    }

    /// Where one is served, for the films.
    pub fn served(&self, n: usize) -> Option<GroundPoint> {
        self.open_fronts().get(n).map(|s| s.at)
    }

    /// Places before stalls where somebody serves.
    fn open_fronts(&self) -> Vec<Site> {
        let kept: Vec<bool> = (0..self.places.counters.len())
            .map(|k| self.keeper(k).is_some())
            .collect();
        let fronts = self.places.stalls.iter().zip(&self.places.of);
        fronts.filter(|(_, k)| kept[**k]).map(|(s, _)| *s).collect()
    }

    /// A stall that nobody minds, for `i` to stand behind.
    fn vacant(&self, i: usize) -> Option<usize> {
        let vendor = roster::vendor_index();
        let taken = |k: usize| {
            let of = |j: &Job| j.kind == Kind::Keeps(k);
            self.jobs.iter().flatten().any(of) || self.shut.contains(&self.places.counters[k].at)
        };
        let most = self.jobs.len() / KEEPERS;
        let now = self.jobs.iter().flatten();
        if now.filter(|j| matches!(j.kind, Kind::Keeps(_))).count() >= most {
            return None;
        }
        // The food is sold by whoever has it.
        let first = (vendor == Some(i)).then(|| self.food()).flatten();
        first.filter(|&k| !taken(k)).or_else(|| {
            (0..self.places.counters.len()).find(|&k| !taken(k) && Some(k) != self.food())
        })
    }

    /// The stall with the food on it.
    fn food(&self) -> Option<usize> {
        let at = needs::WEST[0].position;
        let k = self.places.stalls.iter().position(|s| near(s.at, at, 14))?;
        Some(self.places.of[k])
    }

    pub fn sells_food(&self, stall: usize) -> bool {
        self.food() == Some(stall)
    }

    /// One of the nearer of `sites` that nobody else is at.
    fn pick(&self, sites: &[Site], from: GroundPoint, seed: u64, k: i32) -> Option<Site> {
        let far = |s: &Site| (s.at.x - from.x).abs() + (s.at.z - from.z).abs();
        let mut free: Vec<Site> = sites
            .iter()
            .filter(|s| (30..700).contains(&far(s)) && !self.taken(s.at))
            .copied()
            .collect();
        free.sort_by_key(far);
        free.truncate(8);
        let i = (kit::roll(seed, k, 93) * free.len() as f32) as usize;
        free.get(i).copied()
    }

    /// The same for the player, who may be hired anywhere and finds ways that
    /// residents do not: with nothing near by, it is the nearest there is.
    fn seek(&self, sites: &[Site], from: GroundPoint, seed: u64, k: i32) -> Option<Site> {
        let far = |s: &&Site| (s.at.x - from.x).abs() + (s.at.z - from.z).abs();
        self.pick(sites, from, seed, k).or_else(|| {
            let free = sites.iter().filter(|s| far(s) >= 30 && !self.used(s.at));
            free.min_by_key(far).copied()
        })
    }

    /// Something to do for `i`, who is at `at`.
    fn thinks(
        &self,
        roster: &roster::Roster,
        i: usize,
        at: GroundPoint,
        pattern: Pattern,
        seed: u64,
        (market, hungry): (bool, bool),
    ) -> Option<Job> {
        let e = &roster.entries[i];
        let draw = |k: i32| kit::roll(seed, k, 97);
        let stays = |kind, from, looks| Job {
            kind,
            from,
            load: None,
            looks,
            stage: Stage::Goes,
            since: 0.,
            turn: 0,
            tries: 0,
            waits: false,
        };
        if market && let Some(k) = self.vacant(i) {
            return Some(stays(
                Kind::Keeps(k),
                self.places.counters[k],
                f32::INFINITY,
            ));
        }
        let beats = matches!(e.role, roster::LifeRole::Builder) || draw(8) < 0.06;
        if let Some(forge) = self
            .places
            .forge
            .filter(|f| beats && !self.taken(f.at) && !self.lent())
        {
            return Some(stays(
                Kind::Beats,
                forge,
                BLOW * (12. + 14. * draw(9)).floor(),
            ));
        }
        let (stalls, stores) = (&self.open_fronts(), &self.places.stores);
        let load = Load::of(pattern, seed, 1);
        let own = |s: Option<Site>| s.filter(|s| !self.taken(s.at));
        let mut looks = 0.;
        let what = if hungry { 0. } else { draw(2) };
        let (from, to) = if what < 0.52 && !stalls.is_empty() {
            // To the market, and home with it.
            looks = 5. + 8. * draw(3);
            let to = own(Self::door(e)).filter(|_| draw(4) < 0.85);
            (self.pick(stalls, at, seed, 2)?, to)
        } else if what < 0.80 {
            // From one pile to another, or to a stall.
            let from = self.pick(stores, at, seed, 2)?;
            let to = if draw(4) < 0.4 && !stalls.is_empty() {
                stalls
            } else {
                stores
            };
            let to = self.pick(to, from.at, seed, 3)?;
            let to = Site { high: GROUND, ..to };
            (from, Some(to))
        } else {
            // To somebody's door.
            let n = roster.entries.len();
            let k = (draw(5) * n as f32) as usize % n;
            let from = self.pick(stores, at, seed, 2)?;
            let to = own(Self::door(&roster.entries[k])).filter(|_| k != i)?;
            looks = 1.5;
            (from, Some(to))
        };
        // From a table one takes what is not too heavy.
        let light = |l: Load| {
            if l == Load::Jar { l } else { Load::Basket }
        };
        let load = if from.high > 0.5 { light(load) } else { load };
        Some(Job {
            kind: Kind::Errand,
            from,
            load: to.map(|to| (load, to)),
            looks,
            stage: Stage::Goes,
            since: 0.,
            turn: 0,
            tries: 0,
            waits: false,
        })
    }

    /// Goes on with everybody's errands by `dt` seconds.
    /// Whoever runs for their life lets go of what they carry.
    fn drops(&mut self, engine: &SimulationEngine, folk: &mut folk::Folk, i: usize) {
        let Some(job) = self.jobs[i].take() else {
            return;
        };
        let at = engine.world().spatial_state(&direct::actor(i));
        if let (Some((load, to)), Some(s)) = (job.load, at)
            && matches!(job.stage, Stage::Bears | Stage::Puts)
        {
            self.left[i] = Some(Left(
                load,
                Site {
                    at: s.position(),
                    ..to
                },
            ));
        }
        self.rest[i] = 25.;
        if let Some(w) = folk.works.get_mut(i) {
            *w = folk::Works::No;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        engine: &mut SimulationEngine,
        folk: &mut folk::Folk,
        roster: &roster::Roster,
        town: Option<&Town>,
        area: &WalkArea,
        me: usize,
        dt: f32,
    ) {
        let n = roster.entries.len();
        let Some(town) = town.filter(|_| roster.procedural) else {
            let board = &mut folk.society.board;
            board.place(Calling::Porter, false);
            board.place(Calling::Smith, false);
            if !self.jobs.is_empty() {
                *self = Self::default();
                folk.works.clear();
                (folk.dark, folk.shut) = (false, false);
            }
            return;
        };
        let key = (town.seed ^ town.era as u64, town.things.len());
        if self.places.key == key && (1..n).contains(&self.jobs.len()) {
            // Somebody came; the others go on with what they do.
            self.jobs.resize(n, None);
            self.left.resize(n, None);
            self.rest.resize(n, 2.);
        }
        if self.places.key != key || self.jobs.len() != n {
            *self = Self::default();
            self.places = places(town, area);
            self.places.key = key;
            let board = &mut folk.society.board;
            let ways = !self.places.stalls.is_empty() && !self.places.stores.is_empty();
            board.place(Calling::Porter, ways);
            board.place(Calling::Smith, self.places.forge.is_some());
            self.jobs = vec![None; n];
            self.left = vec![None; n];
            // Not all of them set out at once.
            let first = |i| 1.5 + 14. * kit::roll(town.seed, i as i32, 95);
            self.rest = (0..n).map(first).collect();
        }
        folk.works.resize(n, folk::Works::No);
        let (dark, market) = (life::night(engine), life::market_hours(engine));
        let dark = dark || folk.alert;
        (folk.dark, folk.shut) = (dark, !market || folk.alert);
        self.think -= dt;
        let mut thinks = self.think <= 0.;
        for i in 0..n {
            let id = &roster.entries[i].id;
            let Some(state) = engine.world().spatial_state(id) else {
                continue;
            };
            let at = state.position();
            let hungry = state.need_visit().is_some();
            let idle = state.destination().is_none();
            if i == me && identity::alive(engine, id) {
                self.hired(folk, me, at, town, dt);
                continue;
            }
            let lost = i == me || !identity::alive(engine, id);
            // A job picked on the previous frame may still be waiting for
            // its first step when the merchant sets out. Release it before
            // it can reserve the merchant for a shift back in town.
            if lost || folk.travelling(id) || folk.resettled(i) || folk.company.role(id).is_some() {
                self.jobs[i] = None;
                folk.works[i] = folk::Works::No;
                continue;
            }
            // Home, all of them.
            if dark && let Some(job) = &self.jobs[i] {
                if !matches!(job.stage, Stage::Bears | Stage::Puts) {
                    self.jobs[i] = None;
                }
                self.drops(engine, folk, i);
                self.rest[i] = 0.;
                let _ = engine.execute(SimulationCommand::SetWalkingRoute {
                    character: id.clone(),
                    route: None,
                });
                folk.works[i] = folk::Works::No;
                continue;
            }
            let free = folk.free(i) && !hungry;
            let Some(mut job) = self.jobs[i].take() else {
                folk.works[i] = folk::Works::No;
                self.rest[i] -= dt;
                let day = DailyPhase::personal(engine, roster.entries[i].shift_offset);
                // Lords do not carry crates.
                let idle = !free || folk.nobility(i) > 0;
                if self.rest[i] > 0. || idle || !thinks || day == DailyPhase::Sleep {
                    continue;
                }
                thinks = false;
                self.think = THINKS;
                self.turn += 1;
                let seed = town.seed ^ (u64::from(self.turn) * 977) ^ ((i as u64) << 40);
                let hungry = engine
                    .world()
                    .biological_needs(id)
                    .is_ok_and(|n| n.food < 55)
                    && engine.world().resources.carried(id).food == 0;
                let about = (market, hungry);
                self.jobs[i] = self.thinks(roster, i, at, town.pattern, seed, about);
                if self.jobs[i].is_none() {
                    self.rest[i] = 4.;
                } else {
                    self.left[i] = None;
                }
                continue;
            };
            job.waits = !free;
            if free {
                if job.kind == Kind::Beats && job.stage == Stage::Looks {
                    let lands = |t: f32| ((t - TURNS - LANDS) / BLOW).floor();
                    if job.since > TURNS && lands(job.since + dt) > lands(job.since) {
                        self.rang.push(i);
                    }
                }
                job.since += dt;
                let goal = match (job.stage, job.load) {
                    (Stage::Bears | Stage::Puts, Some(l)) => l.1.at,
                    _ => job.from.at,
                };
                let laden = usize::from(job.stage == Stage::Bears);
                let next = match job.stage {
                    Stage::Goes | Stage::Bears if at == goal && idle => Some(if laden == 1 {
                        Stage::Puts
                    } else {
                        Stage::Looks
                    }),
                    Stage::Goes | Stage::Bears => {
                        if idle && thinks {
                            thinks = false;
                            self.think = THINKS;
                            job.tries += 1;
                            let way = self.lanes.route(area, at, goal, i as u64);
                            let way = way.or_else(|| area.route(at, goal, 32));
                            let way = way.filter(|_| job.tries < 5);
                            let Some(waypoints) = way else {
                                // There is no way. What they carry stays here.
                                if job.tries < 5 {
                                    self.shut.push(goal);
                                }
                                if let Some((load, to)) = job.load.filter(|_| laden == 1) {
                                    self.left[i] = Some(Left(load, Site { at, ..to }));
                                }
                                self.rest[i] = 5.;
                                folk.works[i] = folk::Works::No;
                                continue;
                            };
                            let _ = engine.execute(SimulationCommand::SetWalkingRoute {
                                character: id.clone(),
                                route: Some(WalkingRoute {
                                    waypoints,
                                    units_per_tick: PACE[laden],
                                    repeat: false,
                                }),
                            });
                        }
                        None
                    }
                    // Something made them walk off in between.
                    Stage::Looks | Stage::Lifts if at != goal => Some(Stage::Goes),
                    Stage::Looks if matches!(job.kind, Kind::Keeps(_)) && !market => {
                        self.rest[i] = 1.;
                        folk.works[i] = folk::Works::No;
                        continue;
                    }
                    Stage::Looks if job.since > TURNS + job.looks => {
                        // Nobody takes anything where nobody serves.
                        let stall = self.places.stalls.iter().position(|s| *s == job.from);
                        let stall = stall.map(|k| self.places.of[k]);
                        let served = stall.is_none_or(|k| self.keeper(k).is_some());
                        if let Some(k) = stall.filter(|_| served && job.load.is_some()) {
                            self.sold.push((i, k));
                        }
                        if job.load.is_none() || !served {
                            self.rest[i] = 3. + 9. * kit::roll(town.seed, job.turn as i32, 96);
                            folk.works[i] = folk::Works::No;
                            continue;
                        }
                        Some(Stage::Lifts)
                    }
                    Stage::Lifts if job.since > Act::LIFTED => Some(Stage::Bears),
                    Stage::Puts if job.since > TURNS + Act::EMPTY => {
                        self.left[i] = job.load.map(|(l, s)| Left(l, s));
                        self.brought += 1;
                        self.rest[i] = 3. + 9. * kit::roll(town.seed, job.turn as i32, 96);
                        folk.works[i] = folk::Works::No;
                        continue;
                    }
                    _ => None,
                };
                if let Some(next) = next {
                    self.turn += 1;
                    (job.stage, job.since, job.turn, job.tries) = (next, 0., self.turn, 0);
                }
            }
            folk.works[i] = match job.stage {
                Stage::Lifts | Stage::Bears | Stage::Puts => folk::Works::Laden,
                _ => folk::Works::Empty,
            };
            self.jobs[i] = Some(job);
        }
    }

    /// What the player was hired for, one frame of it.
    fn hired(&mut self, folk: &mut folk::Folk, me: usize, at: GroundPoint, town: &Town, dt: f32) {
        folk.works[me] = folk::Works::No;
        let press = std::mem::take(&mut self.press);
        let open = folk.society.board.open.as_ref().filter(|c| !c.finished());
        let Some(c) = open.filter(|c| &c.worker == folk.mind(me)) else {
            self.jobs[me] = None;
            self.blows = 0;
            return;
        };
        let (calling, seed) = (c.calling, u64::from(c.id) << 8 | u64::from(c.done));
        let fits = |j: &Job| match calling {
            Calling::Porter => j.kind == Kind::Errand,
            Calling::Smith => j.kind == Kind::Beats,
            _ => false,
        };
        let Some(mut job) = self.jobs[me].take().filter(fits) else {
            let seed = town.seed ^ seed;
            let begins = |kind, from, load| Job {
                kind,
                from,
                load,
                looks: 0.,
                stage: Stage::Goes,
                since: 0.,
                turn: 0,
                tries: 0,
                waits: false,
            };
            self.jobs[me] = match calling {
                Calling::Porter => {
                    let from = self.seek(&self.places.stores, at, seed, 2);
                    let to = from.and_then(|f| self.seek(&self.places.stalls, f.at, seed, 3));
                    from.zip(to).map(|(from, to)| {
                        let load = Load::of(town.pattern, seed, 1);
                        begins(
                            Kind::Errand,
                            from,
                            Some((load, Site { high: GROUND, ..to })),
                        )
                    })
                }
                Calling::Smith => self.places.forge.map(|f| begins(Kind::Beats, f, None)),
                _ => None,
            };
            if self.jobs[me].is_some() {
                self.left[me] = None;
            }
            // The anvil is theirs now.
            if calling == Calling::Smith {
                for i in (0..self.jobs.len()).filter(|&i| i != me) {
                    if self.jobs[i].as_ref().is_some_and(|j| j.kind == Kind::Beats) {
                        self.jobs[i] = None;
                        folk.works[i] = folk::Works::No;
                    }
                }
            }
            return;
        };
        let was = job.since;
        job.since += dt;
        let goal = match (job.stage, job.load) {
            (Stage::Bears | Stage::Puts, Some(l)) => l.1.at,
            _ => job.from.at,
        };
        let handy = near(at, goal, HANDY);
        let next = match (job.kind, job.stage) {
            (Kind::Beats, Stage::Goes) if press && handy => Some(Stage::Looks),
            (Kind::Beats, Stage::Looks) => {
                if was < LANDS && job.since >= LANDS && handy {
                    self.rang.push(me);
                    self.blows += 1;
                    if self.blows >= BLOWS {
                        self.blows = 0;
                        folk.society.work_done(Calling::Smith, 1);
                    }
                }
                // The next one can be asked for before the last is over.
                (job.since > BLOW || press && job.since > BLOW * 0.72).then_some(if press {
                    Stage::Looks
                } else {
                    Stage::Goes
                })
            }
            (_, Stage::Goes) if press && handy => Some(Stage::Lifts),
            (_, Stage::Lifts) if !handy => Some(Stage::Goes),
            (_, Stage::Lifts) if job.since > Act::LIFTED => Some(Stage::Bears),
            (_, Stage::Bears) if press && handy => Some(Stage::Puts),
            (_, Stage::Puts) if job.since > TURNS + Act::EMPTY => {
                self.left[me] = job.load.map(|(l, s)| Left(l, s));
                self.brought += 1;
                folk.society.work_done(Calling::Porter, 1);
                return;
            }
            _ => None,
        };
        if let Some(next) = next {
            self.turn += 1;
            (job.stage, job.since, job.turn) = (next, 0., self.turn);
        }
        if matches!(job.stage, Stage::Lifts | Stage::Bears | Stage::Puts) {
            folk.works[me] = folk::Works::Laden;
        }
        self.jobs[me] = Some(job);
    }

    #[cfg(test)]
    pub fn trace(&self, i: usize) -> String {
        let p = &self.places;
        let free = |s: &[Site]| (s.iter().filter(|s| !self.taken(s.at)).count(), s.len());
        format!(
            "{:?}, stores {:?} and stalls {:?}, {} shut",
            self.jobs.get(i),
            free(&p.stores),
            free(&p.stalls),
            self.shut.len()
        )
    }

    /// Where the player is wanted next for what they carry or make.
    pub fn prompt(&self, me: usize, at: GroundPoint, control: &direct::Control) -> Option<Prompt> {
        let job = self.jobs.get(me)?.as_ref()?;
        let bears = matches!(job.stage, Stage::Bears);
        let site = match (job.stage, job.load) {
            (Stage::Bears | Stage::Puts, Some(l)) => l.1,
            _ => job.from,
        };
        let beats = job.kind == Kind::Beats;
        let up = if beats { 1.0 } else { 1.1 };
        Some(Prompt {
            at: lies(site, control) + Vec3::Y * up,
            to: site.at,
            near: near(site.at, at, HANDY) && !matches!(job.stage, Stage::Lifts | Stage::Puts),
            done: if beats {
                self.blows as f32 / BLOWS as f32
            } else {
                0.
            },
            calling: if beats {
                Calling::Smith
            } else {
                Calling::Porter
            },
            bears,
        })
    }

    /// Where the anvil of the town stands, in the scene.
    pub fn anvil(&self, control: &direct::Control) -> Option<Vec3> {
        self.places.forge.map(|f| lies(f, control))
    }

    /// Whether somebody has the anvil for longer: whoever was hired for it.
    fn lent(&self) -> bool {
        let beats = |j: &Job| j.kind == Kind::Beats && j.looks == 0.;
        self.jobs.iter().flatten().any(beats)
    }

    /// Whether `i` holds the hammer.
    pub fn beats(&self, i: usize) -> bool {
        self.smiths().any(|s| s == i)
    }

    /// Whoever has a hammer in the hand.
    fn smiths(&self) -> impl Iterator<Item = usize> + '_ {
        let beats = |j: &Job| j.kind == Kind::Beats && j.stage == Stage::Looks && !j.waits;
        let jobs = self.jobs.iter().enumerate();
        jobs.filter(move |(_, j)| j.as_ref().is_some_and(beats))
            .map(|(i, _)| i)
    }

    /// What the body of `i` does about it.
    pub fn work(&self, i: usize, control: &direct::Control) -> Option<Work> {
        if let Some(Some(w)) = self.tends.get(i) {
            return Some(*w);
        }
        let job = self.jobs.get(i)?.as_ref()?;
        let site = match (job.stage, job.load) {
            (Stage::Puts, Some(l)) => l.1,
            _ => job.from,
        };
        let at = lies(site, control);
        let bears = |l: (Load, Site)| {
            if l.0.high() {
                Act::Shoulder
            } else {
                Act::Carry
            }
        };
        let (act, age, turns) = match job.stage {
            Stage::Goes => return None,
            Stage::Looks if job.waits => return None,
            Stage::Looks if job.kind == Kind::Beats => {
                // The player is turned to it already.
                let t = job.since - if job.looks > 0. { TURNS } else { 0. };
                let n = (t / BLOW).floor().max(0.);
                return Some(Work {
                    act: Act::Mine,
                    age: if t < 0. { -1. } else { t - n * BLOW },
                    turn: job.turn.wrapping_mul(64).wrapping_add(n as u32),
                    at,
                    turns: true,
                });
            }
            // They put their wares in order, and wait for somebody to come.
            Stage::Looks if matches!(job.kind, Kind::Keeps(_)) => {
                let t = (job.since + job.turn as f32 * 3.7) % 21.;
                (Act::Browse, if t < 9. { t } else { -1. }, true)
            }
            Stage::Looks if job.looks > 0. && job.since > TURNS => {
                (Act::Browse, job.since - TURNS, true)
            }
            // They only turn to it.
            Stage::Looks => (Act::Browse, -1., true),
            Stage::Lifts => (Act::Lift, job.since, true),
            Stage::Bears => (job.load.map(bears)?, job.since, false),
            Stage::Puts if job.since < TURNS => (job.load.map(bears)?, job.since + 9., true),
            Stage::Puts => (Act::PutDown, job.since - TURNS, true),
        };
        let turn = job.turn * 2 + u32::from(act == Act::PutDown);
        Some(Work {
            act,
            age,
            turn,
            at,
            turns,
        })
    }

    /// Who has something in their hands, for the camera of a film.
    pub fn laden(&self) -> impl Iterator<Item = usize> + '_ {
        let hands = |j: &Job| matches!(j.stage, Stage::Lifts | Stage::Bears | Stage::Puts);
        let of = move |(i, j): (usize, &Option<Job>)| j.as_ref().filter(|j| hands(j)).map(|_| i);
        self.jobs.iter().enumerate().filter_map(of)
    }

    /// The thing of `i`: what it is, where it stands when nobody holds it, or
    /// how far it is on the shoulder when somebody does.
    fn thing(&self, i: usize) -> Option<(Load, Site, Option<f32>)> {
        let Some(job) = self.jobs.get(i)?.as_ref() else {
            let Left(load, site) = (*self.left.get(i)?)?;
            return Some((load, site, None));
        };
        let (load, to) = job.load?;
        let high = |t: f32| Some(if load.high() { ramp(t / HEAVE) } else { 0. });
        let waits = match job.stage {
            Stage::Goes | Stage::Looks => true,
            Stage::Lifts => job.since < Act::HOLDS,
            _ => false,
        };
        // Out of the wares on a table it only comes into their hands.
        if waits && job.from.high > GROUND {
            return None;
        }
        Some(match job.stage {
            Stage::Goes | Stage::Looks => (load, job.from, None),
            Stage::Lifts if waits => (load, job.from, None),
            Stage::Lifts => (load, job.from, Some(0.)),
            Stage::Bears => (load, to, high(job.since)),
            Stage::Puts if job.since < TURNS + Act::LEAVES => {
                (load, to, high(HEAVE * 0.8 - (job.since - TURNS)))
            }
            Stage::Puts => (load, to, None),
        })
    }
}

fn ramp(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Where the hands find what stands at a site, in the scene.
fn lies(s: Site, control: &direct::Control) -> Vec3 {
    let p = control.local(s.at) + s.dir * REACH;
    Vec3::new(p.x, control.ground_y(p.x, p.y) + s.high, p.y)
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(crate) fn tend(
    mut chores: ResMut<Chores>,
    folk: Option<ResMut<folk::Folk>>,
    mut session: ResMut<SimulationSession>,
    roster: Option<Res<roster::Roster>>,
    village: Res<Village>,
    mut control: ResMut<direct::Control>,
    player: Option<Res<market::Player>>,
    speed: Option<Res<SimulationSpeed>>,
    blade: Option<Res<talk::blade::Blade>>,
    time: Res<Time>,
) {
    let (Some(mut folk), Some(roster), Some(player)) = (folk, roster, player) else {
        return;
    };
    let engine = &mut session.0;
    let dt = time.delta_secs().min(0.1) * speed.map_or(1., |s| f32::from(s.0.max(1)));
    if engine.is_paused() || dt <= 0. {
        return;
    }
    let (town, area) = (village.town.as_deref(), &control.area);
    if let Some(blade) = blade {
        for i in 0..chores.jobs.len() {
            if chores.jobs[i].is_some() && blade.flees(i).is_some() {
                chores.drops(engine, &mut folk, i);
            }
        }
    }
    if !std::sync::Arc::ptr_eq(&chores.lanes, &control.lanes) {
        chores.lanes = control.lanes.clone();
    }
    chores.step(engine, &mut folk, &roster, town, area, player.index, dt);
    let laden = chores.laden().any(|i| i == player.index);
    if control.laden != laden {
        control.laden = laden;
    }
}

/// Something that is carried about, by the number of whose it is.
#[derive(Component)]
pub(crate) struct Carried(usize, Load);

/// The same wood and joinery as the crates in the market, with no inventory
/// or picking component. Only installed by the debug dialogue rehearsal.
pub(crate) fn rehearsal(app: &mut App, initial: Option<Vec3>) {
    app.insert_resource(CrateMark(initial))
        .add_systems(Update, cargo);
}

#[derive(Resource)]
struct CrateMark(Option<Vec3>);

fn cargo(
    mut commands: Commands,
    talk: Res<talk::Talk>,
    initial: Res<CrateMark>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut display: Local<Option<(Entity, Vec3)>>,
) {
    // Dress the market before the camera arrives and leave the crates
    // where the NPC indicated once the pair has finished talking.
    let mark = talk::cinematic::cargo(&talk).or(initial.0.filter(|_| display.is_none()));
    let (Some(at), Some(mats)) = (mark, mats) else {
        return;
    };
    let pose = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.38));
    if let Some((id, previous)) = display.as_mut() {
        if *previous != at {
            commands.entity(*id).insert(pose);
            *previous = at;
        }
        return;
    }
    let mut kit = Kit::new(1., false, true);
    for (foot, size, tone) in [
        (Vec3::ZERO, 0.30, 1.05),
        (Vec3::new(0.02, 0.57, 0.03), 0.23, 0.92),
        (Vec3::new(-0.60, 0., 0.04), 0.24, 0.80),
    ] {
        statue::crate_box(&mut kit, foot, size, tone);
    }
    let id = commands
        .spawn((
            stand::mesh_pair(meshes.add(kit.mesh()), &mats),
            pose,
            Name::new("Debug cargo"),
        ))
        .id();
    *display = Some((id, at));
}

#[derive(Default)]
pub(super) struct WorkProps {
    tooled: [Vec<Entity>; 4],
    hands: [Vec<Transform>; 4],
    holds: Vec<Option<Transform>>,
    known: Vec<bool>,
}

/// Shows what they carry, in their hands or where it stands.
#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    folk: Option<Res<folk::Folk>>,
    chores: Res<Chores>,
    control: Res<direct::Control>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut looks: Local<HashMap<Load, Handle<Mesh>>>,
    (mut props, village): (Local<WorkProps>, Res<Village>),
    poses: Query<(&figure::Pose, &ResidentVisual)>,
    mut seen: Query<(
        Entity,
        &mut Carried,
        &mut Mesh3d,
        &mut Transform,
        &mut Visibility,
    )>,
    mut tools: Query<(&mut Transform, &mut Visibility), Without<Carried>>,
) {
    let Some(mats) = mats else { return };
    let WorkProps { tooled, hands, holds, known } = &mut *props;
    let hoes = chores.hoes().next().is_some() || !tooled[1].is_empty();
    let escort = folk.as_deref().map(|f| &f.escort);
    let builders = escort.is_some_and(|e| e.working());
    if chores.jobs.is_empty() && seen.is_empty() && !hoes && !builders && tooled.iter().all(Vec::is_empty) {
        return;
    }
    if looks.is_empty() {
        looks.extend(Load::ALL.map(|l| (l, meshes.add(l.mesh()))));
    }
    let count = if builders { chores.jobs.len().max(roster::len()) } else { chores.jobs.len() };
    holds.clear();
    holds.resize(count, None);
    for group in hands.iter_mut() { group.clear(); }
    if builders || hoes || chores.smiths().next().is_some() {
        for (pose, who) in &poses {
            let Some(i) = roster::index_of(&who.0) else {
                continue;
            };
            if let Some(source) = escort.and_then(|e| e.tool(i)) {
                let slot = if source == chronicles_core::harvest::Source::Tree { 2 } else { 3 };
                hands[slot].push(pose.axe());
            } else if chores.smiths().any(|s| s == i) || escort.is_some_and(|e| e.hammer(i)) {
                hands[0].push(pose.axe());
            } else if chores.hoes().any(|s| s == i) || escort.is_some_and(|e| e.hoe(i)) {
                hands[1].push(pose.axe());
            }
        }
    }
    for (kind, (iron, hands)) in tooled.iter_mut().zip(hands.iter()).enumerate() {
        while iron.len() < hands.len() {
            let pattern = village.town.as_ref().map_or(Pattern::Grown, |t| t.pattern);
            let mesh = match kind {
                0 => town::hammer(pattern),
                1 => town::hoe(pattern),
                _ => town::field_tool(pattern, kind == 3),
            };
            let tool = (
                stand::mesh_pair(meshes.add(mesh), &mats),
                hands[iron.len()],
                Name::new("Tool"),
            );
            iron.push(commands.spawn(tool).id());
        }
        for (k, e) in iron.iter().enumerate() {
            if let Ok((mut t, mut v)) = tools.get_mut(*e) {
                v.set_if_neq(if k < hands.len() {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                });
                if let Some(now) = hands.get(k) {
                    t.set_if_neq(*now);
                }
            }
        }
    }
    let cargo = |i| escort.and_then(|e| e.cargo(i));
    for (pose, who) in &poses {
        if let Some(i) = roster::index_of(&who.0)
            && i < holds.len()
            && let Some(high) = cargo(i).map(|l| f32::from(l.high())).or_else(|| chores.thing(i)?.2)
        {
            holds[i] = Some(pose.burden(high));
        }
    }
    let place = |i: usize| -> Option<(Load, Transform)> {
        if let Some(load) = cargo(i) { return Some((load, holds[i]?)); }
        let (load, site, held) = chores.thing(i)?;
        let t = match held {
            Some(_) => holds[i]?,
            None => {
                let yaw = (-site.dir.x).atan2(-site.dir.y);
                Transform::from_translation(lies(site, &control))
                    .with_rotation(Quat::from_rotation_y(yaw))
            }
        };
        Some((load, t))
    };
    known.clear();
    known.resize(count, false);
    for (e, mut c, mut mesh, mut t, mut v) in &mut seen {
        if c.0 >= known.len() {
            commands.entity(e).despawn();
            continue;
        }
        known[c.0] = true;
        let now = place(c.0);
        v.set_if_neq(if now.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if let Some((load, now)) = now {
            t.set_if_neq(now);
            if c.1 != load {
                c.1 = load;
                mesh.0 = looks[&load].clone();
            }
        }
    }
    for (i, _) in known.iter().enumerate().filter(|k| !k.1) {
        if let Some((load, t)) = place(i) {
            commands.spawn((
                Carried(i, load),
                stand::mesh_pair(looks[&load].clone(), &mats),
                t,
                Visibility::Visible,
                Name::new("Load"),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of their way people of a town go on the streets.
    #[test]
    fn people_walk_in_the_streets() {
        for era in [Era::Classical, Era::Medieval] {
            let (r, mut eng, c, v, mut f) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed: profile::SEED,
                    era,
                    culture: None,
                    resident_count: 24,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            assert!(!c.lanes.is_empty());
            let hour = 8 * u64::from(eng.ticks_per_day()) / 24;
            while eng.tick() < hour {
                let _ = needs::advance(&mut eng, Some(&c.area));
                eng.drain_events();
            }
            let mut on = [0_u32; 3];
            let mut most = std::time::Duration::ZERO;
            for _ in 0..1500 {
                let at = |eng: &SimulationEngine, i: usize| {
                    eng.world().spatial_state(&r.entries[i].id).unwrap().position()
                };
                let before: Vec<_> = (1..r.entries.len()).map(|i| at(&eng, i)).collect();
                let _ = needs::advance(&mut eng, Some(&c.area));
                f.tick_with_village(&mut eng, &c, 0, Some(&v));
                let t = std::time::Instant::now();
                life::tick_lives(&mut eng, &r, &f, &c, Some(&v), 0);
                most = most.max(t.elapsed());
                needs::plan(&mut eng, 0, true, &f.kept());
                eng.drain_events();
                for (i, was) in (1..r.entries.len()).zip(before) {
                    let p = at(&eng, i);
                    if p != was {
                        on[c.lanes.at(p) as usize] += 1;
                    }
                }
            }
            let all: u32 = on.iter().sum();
            println!("{era:?}: {on:?} steps in grass, yard and street; {most:?} at most");
            assert!(all > 500 && on[2] * 2 > all, "{era:?}: {on:?}");
        }
    }

    /// Some minutes in a town of every age: people carry things about, and
    /// what they carry gets where it should.
    #[test]
    fn a_town_is_about_its_errands() {
        for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
            let (r, mut eng, c, v, mut f) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed: profile::SEED,
                    era,
                    culture: None,
                    resident_count: 24,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            let hour = 10 * u64::from(eng.ticks_per_day()) / 24;
            while eng.tick() < hour {
                let _ = needs::advance(&mut eng, Some(&c.area));
                eng.drain_events();
            }
            let mut chores = Chores::default();
            let mut seen = std::collections::HashSet::new();
            let (mut most, mut spent) = (0, std::time::Duration::ZERO);
            for tick in 0..600 {
                let _ = needs::advance(&mut eng, Some(&c.area));
                f.tick_with_village(&mut eng, &c, 0, Some(&v));
                life::tick_lives(&mut eng, &r, &f, &c, Some(&v), 0);
                needs::plan(&mut eng, 0, true, &f.kept());
                eng.drain_events();
                for _ in 0..5 {
                    let t = std::time::Instant::now();
                    let town = v.town.as_deref();
                    chores.step(&mut eng, &mut f, &r, town, &c.area, 0, 0.1);
                    spent += t.elapsed();
                }
                for (i, j) in chores.jobs.iter().enumerate() {
                    if let Some(j) = j {
                        seen.insert(std::mem::discriminant(&j.stage));
                        let p = eng.world().spatial_state(&r.entries[i].id).unwrap();
                        assert!(c.area.open(p.position()), "{era:?} {tick}");
                    }
                    if let Some((_, site, None)) = chores.thing(i) {
                        assert_eq!(site.high, GROUND, "{era:?} {tick}: in the air");
                    }
                    if let Some(w) = chores.work(i, &c) {
                        assert!(w.at.is_finite());
                    }
                }
                most = most.max(chores.jobs.iter().flatten().count());
            }
            println!(
                "{era:?}: {} stalls, {} stores, {} brought, {most} at once, {} shut, {:?} a frame",
                chores.places.stalls.len(),
                chores.places.stores.len(),
                chores.brought,
                chores.shut.len(),
                spent / 3000
            );
            assert!(chores.brought >= 6, "{era:?}: only {}", chores.brought);
            assert_eq!(seen.len(), 5, "{era:?}");
            assert!(most >= 5, "{era:?}: {most}");
        }
    }

    #[test]
    fn every_load_fits_between_two_hands() {
        for load in Load::ALL {
            let mesh = load.mesh();
            let at = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
                .unwrap();
            let low = at.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            let wide = at.iter().map(|p| p[0].abs()).fold(0., f32::max);
            assert!((-0.17..-0.03).contains(&low), "{load:?} {low}");
            assert!((0.18..0.52).contains(&wide), "{load:?} {wide}");
        }
    }
}
