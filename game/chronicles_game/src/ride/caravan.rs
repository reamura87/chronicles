//! The same horse, tack, sound, axle suspension and LOD as player vehicles.
//! These teams are projections of a merchant's journey. They are never
//! mountable, saved as extra horses or left behind in the player's stable.
use super::*;
use crate::country;
use std::{collections::BTreeMap, f32::consts::PI};

/// Carts do not come within so many metres of the houses of a town.
const APART: f32 = 14.;
/// Nearer to the eye than this none comes from nowhere, and none goes.
const PLAIN: f32 = 45.;

#[derive(Resource, Default)]
pub(super) struct Teams(
    pub BTreeMap<CharacterId, Stable>,
    BTreeMap<CharacterId, Escort>,
);

struct Escort {
    /// Where the one who leads the horses goes.
    lead: DVec2,
    berth: Option<Berth>,
    /// The land round the gate was there to look for one.
    looked: bool,
    /// How many points the road had when that was looked for.
    points: usize,
}

/// Streets are for people: the cart waits outside of the gate while its
/// merchant is in town, and follows them from there.
#[derive(Clone, Copy, Debug)]
struct Berth {
    /// Where its lead waits on the way out and which way it looks, and where
    /// it stops on the way back.
    out: (DVec2, f32),
    back: (DVec2, f32),
    /// The point of the road beside it.
    mark: GroundPoint,
    k: usize,
}

fn direction(v: DVec2) -> f32 {
    v.x.atan2(v.y) as f32
}

/// How far in front of the axle the one who leads the horses walks.
fn reach(axles: &drive::Axles) -> f32 {
    axles.hitch + 2.3
}

impl Berth {
    /// The first place beside the road out of a town so wide that has room.
    fn find(road: &[GroundPoint], town: f32, room: &dyn Fn(DVec2, f32) -> bool) -> Option<Self> {
        let far = |p: GroundPoint| position(p).length() as f32 - town;
        // Where it leaves the town for good: the way from door to gate may
        // lead round behind the last houses. Whoever sets out from beyond
        // has the cart with them.
        let first = road.iter().rposition(|&p| far(p) <= APART)? + 1;
        let mut last = DVec2::MAX;
        for (k, &p) in road.iter().enumerate().skip(first) {
            let at = position(p);
            if far(p) > APART + 70. {
                break;
            }
            if last.distance(at) < 3. {
                continue;
            }
            last = at;
            let way = road
                .get(k + 1)
                .map_or(at - position(road[k - 1]), |&q| position(q) - at);
            let yaw = direction(way);
            let home = round(0., yaw + PI);
            for side in [3., -3.] {
                let out = beside(at, yaw, side, 0.);
                let back = beside(out, yaw, 0., -6.);
                if room(out, yaw) && room(back, home) {
                    return Some(Self {
                        out: (out, yaw),
                        back: (back, home),
                        mark: p,
                        k,
                    });
                }
            }
        }
        None
    }

    /// Whether the merchant, who stands at `at`, has the cart with them.
    fn left(&self, returning: bool, leg: usize, at: DVec2) -> bool {
        if returning {
            return leg >= self.k;
        }
        // They have walked past the horses before these follow.
        leg > self.k && (at - position(self.mark)).dot(ahead(self.out.1)) > 4.
    }
}

fn make(id: &CharacterId, at: DVec2, yaw: f32, origin: IVec2) -> Stable {
    let seed = chronicles_mind::rand::hash_str(&id.0);
    let mut s = Stable {
        origin,
        ..default()
    };
    let cart = Cart::new(Carriage::Covered, at, yaw, [0, 1]);
    for (i, coat) in [Coat::Bay, Coat::Chestnut].into_iter().enumerate() {
        let m = cart.team.horse(&cart.axles, i);
        let mut b = Beast::new(seed ^ i as u64, coat, Some(Gear::Harness), m.at, yaw);
        b.cart = Some((0, i));
        s.beasts.push(b);
    }
    s.carts.push(cart);
    s
}

fn position(p: GroundPoint) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.z)) * 0.1
}

// The simulation supplies the guide's position. Use the existing drawbar
// steering and separate axle rotations, even across right-angle street turns.
fn follow(cart: &mut Cart, at: DVec2, yaw: f32, dt: f32) {
    let t = &mut cart.team;
    let reach = reach(&cart.axles);
    let previous = beside(t.at, t.pole, 0., reach);
    t.speed = 0.;
    t.turn = 0.;
    if cart.was.is_some() && dt > 0. {
        t.speed = (at.distance(previous) as f32 / dt).min(drive::TROT);
        if t.speed > 0. {
            let limit = t.turn_limit();
            t.turn = (round(t.pole, yaw) / dt).clamp(-limit, limit);
            t.roll(&cart.axles, t.turn, dt);
        }
    }
    t.at = beside(at, t.pole, 0., -reach);
}

/// The lead walks after whoever it belongs to, faster the farther away they
/// are. The way it goes, unless it stands.
fn chase(lead: &mut DVec2, goal: DVec2, dt: f32) -> Option<f32> {
    let gap = goal - *lead;
    let far = gap.length();
    let step = far.min((far * 1.5 + f64::from(drive::WALK)) * f64::from(dt));
    (step > 1e-3).then(|| {
        *lead += gap / far * step;
        direction(gap)
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lead(
    mut commands: Commands,
    mut teams: ResMut<Teams>,
    folk: Option<Res<crate::folk::Folk>>,
    control: Res<direct::Control>,
    sim: Res<SimulationSession>,
    time: Res<Time>,
    clock: Res<TickAccumulator>,
    talk: Option<Res<talk::Talk>>,
    sound: Option<Res<soundscape::Sound>>,
    camera: Query<&Transform, water_view::mirror::MainCamera>,
    mut seen: Local<bool>,
) {
    if teams.0.is_empty() && folk.as_ref().is_none_or(|f| f.caravans.is_empty()) {
        return;
    }
    // In the oldest eras the merchants go on foot, like residents at home.
    let wheeled = roster::era() >= Era::BronzeAge;
    let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation);
    let away = |at: DVec2| scene(&control, at).distance(eye.xz());
    let Teams(teams, escorts) = &mut *teams;
    let journey = |id: &CharacterId| {
        let world = sim.0.world();
        folk.as_ref()
            .and_then(|f| f.caravans.get(id))
            .and_then(|log| log.current())
            .filter(|j| {
                wheeled
                    && world.character_life(id).is_ok_and(|life| life.is_alive())
                    && world
                        .spatial_state(id)
                        .is_some_and(|s| s.position() == j.position())
            })
    };
    // What nobody drives any more stands there until nobody looks.
    let stays = folk.is_some();
    teams.retain(|id, s| {
        let far = away(s.carts[0].team.at);
        let keep = stays && far <= look::FAR && (far <= PLAIN || journey(id).is_some());
        if !keep {
            look::clear(&mut commands, s);
        }
        keep
    });
    escorts.retain(|id, _| teams.contains_key(id) || journey(id).is_some());
    let first = !std::mem::replace(&mut *seen, true);
    let Some(folk) = &folk else { return };
    let dt = if sim.0.is_paused() || talk.is_some_and(|t| t.still()) {
        0.
    } else {
        time.delta_secs().min(0.1)
    };
    let fraction = f64::from((clock.0 / TICK_SECONDS).clamp(0., 1.));
    // Collision was resolved in the world tick. The rig only samples height.
    let land = Land {
        control: &control,
        trunks: Vec::new(),
        bounds: planet::bounds(),
    };
    for id in folk.caravans.keys() {
        let Some(j) = journey(id) else {
            continue;
        };
        let end = position(j.position());
        let start = position(j.previous());
        let at = start.lerp(end, fraction);
        let road = &j.passage().road;
        if away(at) > look::FAR && !teams.contains_key(id) && escorts.contains_key(id) {
            // Neither the merchant nor, most likely, the cart is in sight.
            let waits = !escorts[id].looked || escorts[id].berth.is_some_and(|b| away(b.out.0) <= look::FAR);
            if !waits {
                continue;
            }
        }
        let town = country::now().map(|c| c.reach);
        if let Some(e) = escorts.get_mut(id).filter(|e| e.points != road.len()) {
            // They found another way through the streets.
            e.points = road.len();
            e.berth = e.berth.and_then(|b| {
                let k = road.iter().position(|p| *p == b.mark)?;
                Some(Berth { k, ..b })
            });
        }
        if !escorts.get(id).is_some_and(|e| e.looked) {
            let gate = town.and_then(|t| road.iter().find(|p| position(**p).length() as f32 > t));
            // Its trees are only known from near by.
            let looked = gate.is_none_or(|g| away(position(*g)) <= look::FAR);
            let berth = town.zip(gate.filter(|_| looked)).and_then(|(town, gate)| {
                let around = Land::around(&control, position(*gate), 110.);
                let axles = Carriage::Covered.axles();
                Berth::find(road, town, &|lead, yaw| {
                    let at = beside(lead, yaw, 0., -reach(&axles));
                    let mut others = teams
                        .values()
                        .map(|s| s.carts[0].team.at)
                        .chain(escorts.values().filter_map(|e| Some(e.berth?.out.0)));
                    Team::standing(at, yaw).fits(&axles, &|p| around.open(p))
                        && others.all(|o| o.distance(at) > 11.)
                })
            });
            escorts.insert(
                id.clone(),
                Escort {
                    lead: escorts.get(id).map_or(at, |e| e.lead),
                    berth,
                    looked,
                    points: road.len(),
                },
            );
        }
        let e = escorts.get_mut(id).unwrap();
        let (goal, yaw) = match e.berth {
            Some(b) if !b.left(j.returning(), j.leg(), at) => {
                if j.returning() {
                    b.back
                } else {
                    b.out
                }
            }
            // With no room anywhere the cart is met farther out.
            None if town.is_some_and(|t| at.length() as f32 - t < APART) => {
                if let Some(mut s) = teams.remove(id) {
                    look::clear(&mut commands, &mut s);
                }
                continue;
            }
            _ => {
                let way = if start == end {
                    position(j.target()) - end
                } else {
                    end - start
                };
                (at, direction(way))
            }
        };
        if e.lead.distance(goal) > 40.
            && let Some(mut s) = teams.remove(id)
        {
            look::clear(&mut commands, &mut s);
        }
        if !teams.contains_key(id) {
            let far = away(goal);
            if far > look::FAR || far < PLAIN && !first {
                continue;
            }
            e.lead = goal;
            teams.insert(id.clone(), make(id, goal, yaw, control.origin));
        }
        let s = teams.get_mut(id).unwrap();
        if s.origin != control.origin {
            let by = (s.origin - control.origin).as_vec2();
            for b in &mut s.beasts {
                b.horse.carry(Vec3::new(by.x, 0., by.y));
            }
            s.origin = control.origin;
        }
        let yaw = chase(&mut e.lead, goal, dt).unwrap_or(s.carts[0].team.pole);
        follow(&mut s.carts[0], e.lead, yaw, dt);
        carts(s, &land, dt);
        beasts(s, &land, (None, eye, None), dt, sound.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use chronicles_sim::caravan::Passage;

    #[test]
    fn caravan_turns_gradually_and_holds_position_when_paused() {
        let mut cart = Cart::new(Carriage::Covered, DVec2::ZERO, 0., [0, 1]);
        follow(&mut cart, DVec2::ZERO, 0., 0.);
        cart.was = Some((0., 0.));
        let dt = 1. / 60.;
        let next = DVec2::X * f64::from(drive::WALK * dt);
        follow(&mut cart, next, FRAC_PI_2, dt);
        let t = cart.team;
        assert!(t.pole > 0. && t.pole <= t.turn_limit() * dt + f32::EPSILON);
        assert!(t.yaw < t.pole && t.rolled[0] > 0.);
        follow(&mut cart, next, 0., 0.);
        assert_eq!(cart.team.at, t.at);
        assert_eq!(cart.team.rolled, t.rolled);
    }

    #[test]
    fn caravan_team_is_visible_only_near_the_real_merchant() {
        let mut app = crate::tests::direct_app();
        let world = app.world_mut();
        world.init_resource::<Teams>();
        world.init_resource::<Stable>();
        let mut sim = world.resource_mut::<SimulationSession>();
        let mut f = crate::folk::Folk::new(&sim.0);
        let id = direct::actor(2);
        let start = sim.0.world().spatial_state(&id).unwrap().position();
        let market = GroundPoint {
            x: (CARAVAN_RANGE + 1) * 10,
            z: 0,
        };
        let p = Passage {
            market,
            road: vec![start, market],
        };
        assert!(f.caravans.entry(id.clone()).or_default().depart(
            &mut sim.0,
            &id,
            p,
            &planet::bounds()
        ));
        world.insert_resource(f);
        world.run_system_once(lead).unwrap();
        let team = &world.resource::<Teams>().0[&id];
        assert_eq!(team.beasts.len(), 2);
        assert_eq!(team.carts.len(), 1);
        assert!(
            team.beasts
                .iter()
                .enumerate()
                .all(|(k, b)| b.cart == Some((0, k)))
        );
        assert!(world.resource::<Stable>().beasts.is_empty());
        world.resource_mut::<direct::Control>().origin = IVec2::splat(512);
        world.run_system_once(lead).unwrap();
        assert!(world.resource::<Teams>().0.is_empty());
        world.resource_mut::<direct::Control>().origin = IVec2::ZERO;
        world.run_system_once(lead).unwrap();
        assert_eq!(world.resource::<Teams>().0.len(), 1);
        world.remove_resource::<crate::folk::Folk>();
        world.run_system_once(lead).unwrap();
        assert!(world.resource::<Teams>().0.is_empty());
    }

    /// How often the body of a cart is inside of something on its way there
    /// and back: in town and outside of it, if it follows its merchant from
    /// door to door, and if it waits outside of the gate.
    fn strikes(seed: u64, standing: chronicles_mind::standing::Standing) -> [[usize; 4]; 2] {
        use crate::realm;
        let seed = realm::begin(seed, Some(standing), Some(realm::Belt::Temperate));
        terrain::elsewhere(Some(seed));
        let (r, sim, c, ..) = roster::build_procedural_world_with_options(roster::WorldOptions {
            seed,
            era: Era::Medieval,
            culture: None,
            resident_count: 8,
            city: true,
            player_name: None,
            player_male: None,
        });
        let home = country::now().unwrap();
        let mut n = [[0; 4]; 2];
        for (k, road) in home.trade_roads.iter().enumerate() {
            let i = 1 + k % (r.entries.len() - 1);
            let at = sim.world().spatial_state(&r.entries[i].id).unwrap().position();
            let Some(p) = planet::atlas::journal::caravan::join(at, &c.area, road) else {
                continue;
            };
            let gate = p
                .road
                .iter()
                .find(|p| position(**p).length() as f32 > home.reach)
                .unwrap();
            let around = Land::around(&c, position(*gate), 110.);
            let axles = Carriage::Covered.axles();
            let berth = Berth::find(&p.road, home.reach, &|lead, yaw| {
                let at = beside(lead, yaw, 0., -reach(&axles));
                Team::standing(at, yaw).fits(&axles, &|p| around.open(p))
            })
            .expect("room for a cart");
            for (way, n) in n.iter_mut().enumerate() {
                let mut here = position(p.road[0]);
                let first = position(p.road[1]) - here;
                let (mut lead, yaw) = if way == 0 {
                    (here, direction(first))
                } else {
                    berth.out
                };
                let mut cart = Cart::new(Carriage::Covered, lead, yaw, [0, 1]);
                follow(&mut cart, lead, yaw, 0.);
                cart.was = Some((0., 0.));
                let mut land = Land::around(&c, here, 50.);
                let mut seen = here;
                let there = (1..p.road.len()).map(|k| (false, k));
                let back = (0..p.road.len() - 1).rev().map(|k| (true, k));
                for (returning, leg) in there.chain(back) {
                    let to = position(p.road[leg]);
                    while here.distance(to) > 0.01 {
                        let step = to - here;
                        here += step.normalize() * step.length().min(0.25);
                        let goal = if way == 0 || berth.left(returning, leg, here) {
                            here
                        } else if returning {
                            berth.back.0
                        } else {
                            berth.out.0
                        };
                        let dt = 0.25 / drive::WALK;
                        let yaw = chase(&mut lead, goal, dt).unwrap_or(cart.team.pole);
                        follow(&mut cart, lead, yaw, dt);
                        if seen.distance(cart.team.at) > 25. {
                            seen = cart.team.at;
                            land = Land::around(&c, seen, 50.);
                        }
                        let hit = !cart.team.fits(&cart.axles, &|p| land.open(p));
                        let out = usize::from(cart.team.at.length() as f32 > home.reach + 2.);
                        n[out * 2] += 1;
                        n[out * 2 + 1] += usize::from(hit);
                    }
                }
            }
        }
        n
    }

    #[test]
    fn carts_keep_out_of_houses() {
        use chronicles_mind::standing::Standing::*;
        let mut ways = 0;
        for (seed, standing) in [(1068, City), (5, Village), (3, Town), (4, LargeTown)] {
            let [was, is] = strikes(seed, standing);
            println!("{standing:?} {seed}: was {was:?}, is {is:?}");
            assert_eq!(is[0], 0, "no cart comes into town");
            // A tree may be brushed where a road bends.
            assert!(is[3] * 500 < is[2], "nor into anything on the road");
            ways += is[2];
        }
        assert!(ways > 10_000);
    }
}
