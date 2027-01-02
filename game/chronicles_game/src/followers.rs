//! Followers keep their own bodies and inventories. Decisions and movement
//! happen on world ticks. Only the last step and current work pose are transient.
use super::*;
use chronicles_build::{BuildingId, BuildingRecord};
use chronicles_core::{WalkArea, WalkRect};
use chronicles_sim::company::Role;
use first_night::forage;
use talk::guard::{FENCES, RING};
#[cfg(test)]
mod duties;
mod jobs;
mod mining;

pub(crate) const WORK_RADIUS: i32 = jobs::WORK_RADIUS;

pub(crate) fn entrance(p: GroundPoint) -> Option<cave::Cave> {
    cave::at(IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10)))
        .filter(|v| v.point(0., 0.).distance_squared(p) <= i128::from(jobs::WORK_RADIUS).pow(2))
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct CompanyState<'w> {
    timber: Option<Res<'w, timber::Timber>>,
    duel: Option<Res<'w, talk::duel::Duel>>,
    ailing: Option<Res<'w, talk::ailing::Ailing>>,
    together: Option<Res<'w, talk::Together>>,
}

#[derive(Default, Debug, Clone)]
pub(super) struct Escort {
    // Like the pose array, indexed only for this active roster.
    steps: Vec<Step>,
    obstacles: Vec<WalkRect>,
    cursor: usize,
    route_cursor: usize,
    claims: Vec<jobs::Target>,
    harvested: Vec<chronicles_core::harvest::NodeId>,
    mines: Vec<mining::Survey>,
}

#[derive(Default, Debug, Clone)]
struct Step {
    last: Option<(u64, GroundPoint, GroundPoint)>,
    // Walk around the obstacle before aiming at a moving leader again.
    corners: Vec<GroundPoint>,
    waiting_for_route: bool,
    site: Option<(BuildingId, GroundPoint)>,
    task: jobs::Task,
    trip: mining::Trip,
}

impl Escort {
    pub fn underground(&self, i: usize) -> Option<cave::Cave> {
        self.steps.get(i)?.trip.gallery
    }
    pub fn previous(&self, id: &CharacterId, at: GroundPoint, tick: u64) -> Option<GroundPoint> {
        if self.steps.is_empty() {
            return None;
        }
        let (when, from, to) = self.steps.get(roster::index_of(id)?)?.last?;
        (tick == when && to == at).then_some(from)
    }

    pub fn clear(&mut self, i: usize) {
        if let Some(step) = self.steps.get_mut(i) {
            *step = Step::default();
        }
    }

    pub fn hoe(&self, i: usize) -> bool {
        self.steps
            .get(i)
            .is_some_and(|s| s.task.active && s.task.digging)
    }

    pub fn hammer(&self, i: usize) -> bool {
        self.steps
            .get(i)
            .is_some_and(|s| s.site.is_some() || s.task.hammer())
    }

    pub fn building(&self) -> bool {
        self.steps.iter().any(|s| s.site.is_some())
    }

    pub fn tool(&self, i: usize) -> Option<chronicles_core::harvest::Source> {
        self.steps.get(i)?.task.tool()
    }

    pub fn working(&self) -> bool {
        self.steps.iter().any(|s| {
            s.site.is_some()
                || s.task.hammer()
                || s.task.tool().is_some()
                || s.task.cargo.is_some()
                || s.task.digging
        })
    }

    pub fn cargo(&self, i: usize) -> Option<build::chores::Load> {
        self.steps.get(i)?.task.cargo
    }

    pub fn work(&self, i: usize, c: &direct::Control, clock: f32) -> Option<build::chores::Work> {
        let step = self.steps.get(i)?;
        if let Some(work) = step.task.work(c, clock, step.trip.gallery) {
            return Some(work);
        }
        let (_, point) = step.site?;
        let here = c.local(point);
        let blow = build::chores::BLOW;
        Some(build::chores::Work {
            act: chronicles_motion::act::Act::Mine,
            age: clock % blow,
            turn: (clock / blow) as u32,
            at: Vec3::new(here.x, c.ground_y(here.x, here.y), here.y),
            turns: true,
        })
    }

    pub fn hands(&self, folk: &folk::Folk, sim: &SimulationEngine, b: &BuildingRecord) -> usize {
        if !self.building() {
            return 0;
        }
        roster::with_active(|r| {
            self.steps
                .iter()
                .zip(&r.entries)
                .enumerate()
                .filter(|(i, (s, e))| {
                    s.site.is_some_and(|(id, _)| id == b.blueprint.id)
                        && matches!(
                            folk.company.role(&e.id),
                            Some(Role::Builder | Role::Settler)
                        )
                        && identity::alive(sim, &e.id)
                        && !folk.condition(*i).faint
                        && sim
                            .world()
                            .spatial_state(&e.id)
                            .is_some_and(|p| at_site(b, p.position()))
                })
                .count()
        })
    }
}

fn at_site(b: &BuildingRecord, at: GroundPoint) -> bool {
    build::beside(&b.blueprint, at).is_some_and(|d| (7..=build::BESIDE).contains(&d))
}

// A plan must stay empty until the fence goes up. Aim for the nearest
// accessible edge, even when a newly placed plan surrounds the worker.
fn workplace(
    b: &BuildingRecord,
    at: GroundPoint,
    area: &WalkArea,
) -> Option<(GroundPoint, GroundPoint)> {
    let r = b.blueprint.footprint_rect(0)?;
    let x = at.x.clamp(r.min.x, r.max.x);
    let z = at.z.clamp(r.min.z, r.max.z);
    let near = build::BESIDE;
    let choices = [
        GroundPoint {
            x: r.min.x - near,
            z,
        },
        GroundPoint {
            x: r.max.x + near,
            z,
        },
        GroundPoint {
            x,
            z: r.min.z - near,
        },
        GroundPoint {
            x,
            z: r.max.z + near,
        },
    ];
    let aim = GroundPoint { x, z };
    let p = choices
        .into_iter()
        .filter(|&p| area.open(p))
        .min_by_key(|p| p.distance_squared(at))?;
    Some((p, aim))
}

fn offset(center: GroundPoint, v: Vec2) -> GroundPoint {
    GroundPoint {
        x: center.x + (v.x * 10.).round() as i32,
        z: center.z + (v.y * 10.).round() as i32,
    }
}

fn dry(c: &direct::Control, at: GroundPoint) -> bool {
    if c.area.bounds.contains(at) {
        return c.area.open(at);
    }
    planet::bounds().open(at)
        && !c.on_sea(at)
        && forage::depth(c, at) <= 0.
        && !country::soon(IVec2::new(at.x.div_euclid(10), at.z.div_euclid(10)))
            .is_some_and(|place| place.blocked(at))
}

// An unrepresented adult from this world's population sits down by a new
// outdoor fire. Their existing home and hearth distinguish a visited camp
// even after the flames die, the visitor leaves or the game is saved.
pub(super) fn visitor(
    sim: &mut SimulationEngine,
    r: &mut roster::Roster,
    f: &mut folk::Folk,
    c: &direct::Control,
    v: &build::Village,
    fire: GroundPoint,
) -> bool {
    if !r.procedural
        || terrain::solo()
        || r.entries.len() >= roster::LOCAL_CAPACITY
        || f.alert
        || c.cave.is_some()
        || fire.distance_squared(GroundPoint { x: 0, z: 0 })
            <= i128::from(anew::town_reach(v) * 10).pow(2)
        || r.entries.iter().any(|e| {
            e.home_building.is_none() && forage::distance(e.hangout_spot, fire) <= cold::FAR.pow(2)
        })
    {
        return false;
    }
    let Some(who) = f
        .society
        .people
        .iter()
        .find(|p| {
            p.alive()
                && !p.is_player
                && p.bondage.is_none()
                && !f.society.minor(&p.id)
                && !f.society.outlaw(&p.id)
                && f.society.serves(&p.id).is_none()
                && !f.minds_slice().contains(&p.id)
                && !f.society.condition(&p.id).faint
        })
        .map(|p| p.id.clone())
    else {
        return false;
    };
    let Some(place) = (0..8)
        .map(|i| {
            offset(
                fire,
                Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * FENCES,
            )
        })
        .find(|&p| {
            dry(c, p)
                && !c.roofs.covers(p)
                && c.sites.iter().all(|id| {
                    c.removed.contains(id) || (id.x - p.x).abs().max((id.z - p.z).abs()) > 5
                })
                && r.entries
                    .iter()
                    .filter_map(|e| sim.world().spatial_state(&e.id))
                    .all(|s| s.position().distance_squared(p) >= 10 * 10)
        })
    else {
        return false;
    };
    roster::join(r, sim, f, c, who, place, fire).is_ok()
}

fn aim_at(
    center: GroundPoint,
    from: GroundPoint,
    distance: f32,
    slot: usize,
    area: &WalkArea,
) -> GroundPoint {
    let v = Vec2::new((from.x - center.x) as f32, (from.z - center.z) as f32);
    let dir = v.normalize_or(Vec2::X);
    // Different places in the column for people approaching along the same line.
    let begin = if slot == 0 { 0. } else { slot as f32 * 2.4 };
    (0..8)
        .map(|k| {
            offset(
                center,
                Vec2::from_angle(begin + k as f32 * std::f32::consts::FRAC_PI_4).rotate(dir)
                    * distance,
            )
        })
        .find(|&p| area.open(p))
        .unwrap_or(from)
}

fn soldier_goal(
    state: &CompanyState,
    sim: &SimulationEngine,
    r: &roster::Roster,
    i: usize,
    at: GroundPoint,
    area: &WalkArea,
) -> Option<GroundPoint> {
    let duel = state.duel.as_deref()?;
    let foe = duel.fencer(i)?.foe?;
    let id = &r.entries.get(foe)?.id;
    if !identity::alive(sim, id) || state.ailing.as_ref().is_some_and(|a| a.lies(foe)) {
        return None;
    }
    let them = sim.world().spatial_state(id)?.position();
    let stop = if duel.leads(i) { FENCES } else { RING };
    Some(aim_at(them, at, stop, 0, area))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn advance(
    sim: &mut SimulationEngine,
    r: &roster::Roster,
    f: &mut folk::Folk,
    c: &mut direct::Control,
    mut v: Option<&mut build::Village>,
    me: usize,
    state: &CompanyState,
) {
    let Some(leader) = r.entries.get(me) else {
        return;
    };
    let Some(here) = sim.world().spatial_state(&leader.id).map(|s| s.position()) else {
        return;
    };
    let active =
        f.company.leader() == Some(&leader.id) && identity::alive(sim, &leader.id) && f.lives(me);
    if !active {
        f.disband(sim, &c.area);
        return;
    }
    let mut field = std::mem::take(&mut f.escort);
    field.steps.resize_with(r.entries.len(), Step::default);
    field.claims.clear();
    field
        .claims
        .extend(field.steps.iter().filter_map(|s| s.task.target));
    field.harvested.clear();
    field.mines.retain(|s| {
        r.entries.iter().any(|e| {
            f.company.role(&e.id) == Some(Role::CaveMiner)
                && f.company.post(&e.id).and_then(entrance) == Some(s.cave)
        })
    });
    // Permit one new search or plot probe per world tick, rotating through
    // workers. En route or already busy workers don't consume a search.
    let search = (0..r.entries.len())
        .map(|k| (field.cursor + k) % r.entries.len())
        .find(|&i| {
            f.company.role(&r.entries[i].id).is_some_and(Role::works)
                && field.steps[i].task.ready(sim.tick())
        });
    if let Some(k) = search {
        field.cursor = k + 1;
    }
    // A blocked gate must not monopolise the path search on later ticks.
    let priority = (0..field.steps.len())
        .map(|k| (field.route_cursor + k) % field.steps.len())
        .find(|&i| field.steps[i].waiting_for_route);
    let mut routed = false;
    let mut outside = planet::bounds();
    outside.obstacles = std::mem::take(&mut field.obstacles);
    outside.obstacles.clear();
    let mut extended = None;
    let mut rank = 0;
    for (i, e) in r.entries.iter().enumerate() {
        let Some(role) = f.company.role(&e.id) else {
            continue;
        };
        let step = &mut field.steps[i];
        step.waiting_for_route = false;
        step.site = None;
        step.task.active = false;
        step.task.cargo = None;
        if !identity::alive(sim, &e.id)
            || !f.lives(i)
            || f.society.outlaw(f.mind(i))
            || f.society.serves(f.mind(i)).is_some()
            || f.society
                .get(f.mind(i))
                .is_some_and(|p| p.bondage.is_some())
        {
            f.company.remove(&e.id);
            *step = Step::default();
            if !f.duty.contains(&i) && f.along(i) {
                f.release(sim, &c.area, i);
            }
            continue;
        }
        let slot = rank;
        rank += 1;
        if c.occupants
            .get(&i)
            .is_some_and(build::aloft::Aloft::falling)
            || (c.cave.is_some() && !role.works() && !matches!(role, Role::Patrol | Role::Guard))
            || f.condition(i).faint
            || f.on_road(i)
            || f.duty.contains(&i)
            || state.ailing.as_ref().is_some_and(|a| a.busy(i))
            || state.together.as_ref().is_some_and(|t| t.busy(i))
        {
            step.corners.clear();
            step.task.pause();
            continue;
        }
        let Some(now) = sim.world().spatial_state(&e.id) else {
            continue;
        };
        let at = now.position();
        if !f.along(i) || now.destination().is_some() {
            f.take(sim, i);
        }
        if role == Role::CaveMiner
            && let Some(cave) = f.company.post(&e.id).and_then(entrance)
            && (f.company.level(&e.id).is_some()
                || (cave.point(0., 0.) == at && f.company.haul(sim, &e.id) == Default::default()))
        {
            let pace = f.walking_pace(i, true, false);
            step.corners.clear();
            mining::advance(
                sim,
                &mut f.company,
                &e.id,
                step,
                cave,
                at,
                pace,
                &mut field.mines,
                &mut field.claims,
                search == Some(i),
                state.timber.as_deref(),
            );
            continue;
        }
        let follow =
            matches!(role, Role::Companion | Role::Soldier) && f.company.post(&e.id).is_none();
        let stairs = c.stair_goal(i, at, follow);
        let area = if let Some(a) = c.occupants.get(&i) {
            a.area()
        } else if c.area.bounds.contains(at)
            && (c.area.bounds.contains(here)
                || f.company
                    .post(&e.id)
                    .is_some_and(|p| c.area.bounds.contains(p) && !step.task.returning))
        {
            &c.area
        } else {
            if let Some(n) = extended {
                outside.obstacles.truncate(n);
            } else {
                outside.obstacles.extend_from_slice(&c.area.obstacles);
                outside.obstacles.extend(
                    c.sites
                        .iter()
                        .filter(|id| {
                            !c.removed.contains(id)
                                && !planet::home(id.x.div_euclid(10), id.z.div_euclid(10))
                        })
                        .map(|id| direct::rect(id.x, id.z, 5, 5)),
                );
                extended = Some(outside.obstacles.len());
            }
            if !c.area.bounds.contains(at)
                && let Some(region) =
                    country::soon(IVec2::new(at.x.div_euclid(10), at.z.div_euclid(10)))
            {
                region.obstacles_near(at, &mut outside.obstacles);
            }
            &outside
        };
        let project = v
            .as_deref()
            .filter(|_| role == Role::Builder && !f.alert)
            .and_then(|v| {
                v.ledger
                    .buildings
                    .values()
                    .filter(|b| !b.is_complete() && b.stock.is_some() && b.progress < b.reach())
                    .filter_map(|b| Some((build::beside(&b.blueprint, here)?, b)))
                    .filter(|(gap, _)| *gap <= 90)
                    .min_by_key(|(gap, _)| *gap)
                    .map(|(_, b)| b)
            });
        let goal = if let Some(landing) = stairs {
            if step.corners.first() != Some(&landing) {
                step.corners.clear();
            }
            landing
        } else if role.works() {
            if f.alert {
                step.task.pause();
                step.corners.clear();
                continue;
            }
            let mut job = jobs::Job {
                sim,
                company: &mut f.company,
                timber: state.timber.as_deref(),
                r,
                c,
                who: &e.id,
                at,
                here,
                role,
                area,
                can_search: search == Some(i),
                claims: &mut field.claims,
                harvested: &mut field.harvested,
            };
            let goal = job.advance(step, v.as_deref_mut());
            if let Some(cell) = step.task.tilled.take()
                && planet::home(cell.0, cell.1)
            {
                c.paving.0.insert(cell);
            }
            let Some(goal) = goal else {
                step.corners.clear();
                continue;
            };
            goal
        } else if let Some(b) = project
            && let Some((place, aim)) = workplace(b, at, area)
        {
            if at_site(b, at) {
                step.site = Some((b.blueprint.id, aim));
                step.corners.clear();
                continue;
            }
            place
        } else if role.armed()
            && let Some(enemy) = soldier_goal(state, sim, r, i, at, area)
        {
            enemy
        } else if let Some(post) = f.company.post(&e.id) {
            step.task.watch(role, post, at, area, i)
        } else {
            if f.company.haul(sim, &e.id) != Default::default() {
                f.company.deliver(sim, &e.id, (talk::REACH * 10.) as u32);
            }
            let reach = (talk::REACH * 10.) as i64;
            let gap = forage::distance(here, at);
            if (10 * 10..=reach.pow(2)).contains(&gap) {
                step.corners.clear();
                continue;
            }
            aim_at(here, at, FENCES, slot, area)
        };
        if goal == at {
            step.corners.clear();
            continue;
        }
        // Drop an old detour after a turn or a change of assignment.
        if step.corners.first().is_some_and(|old| {
            old.distance_squared(goal) > i128::from((talk::REACH * 10.) as i32).pow(2)
        }) {
            step.corners.clear();
        }
        let pace = f.walking_pace(i, true, false);
        let speed = |to| {
            c.occupants
                .get(&i)
                .map_or(pace, |a| a.stair_pace(at, to, pace))
        };
        let to = step.corners.last().copied().unwrap_or(goal);
        let moved = f.company.step(sim, &e.id, to, speed(to), area).or_else(|| {
            step.corners.clear();
            if routed || priority.is_some_and(|k| i != k) {
                step.waiting_for_route = true;
                return None;
            }
            field.route_cursor = i + 1;
            routed = true;
            let Some(path) = area.route(at, goal, 48) else {
                step.task.blocked(sim.tick());
                return None;
            };
            step.corners.extend(path.into_iter().rev());
            let corner = *step.corners.last()?;
            f.company.step(sim, &e.id, corner, speed(corner), area)
        });
        if let Some(s) = moved {
            if let Some(a) = c.occupants.get_mut(&i) {
                a.walked(s.from, s.to);
                if a.falling() {
                    step.corners.clear();
                }
            }
            step.last = Some((sim.tick(), s.from, s.to));
            if step.corners.last() == Some(&s.to) {
                step.corners.pop();
            }
        }
    }
    if !field.harvested.is_empty() {
        c.removed.extend(field.harvested.drain(..));
        c.area = direct::area_with_buildings(&c.removed, &c.earth, &c.water, &c.building_obstacles);
    }
    if !f.company.is_empty() {
        field.obstacles = outside.obstacles;
        f.escort = field;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_build::{HousePreset, Stock, bill, generate_house};
    use chronicles_sim::company::Order;

    pub(super) fn state() -> CompanyState<'static> {
        CompanyState {
            timber: None,
            duel: None,
            ailing: None,
            together: None,
        }
    }

    #[test]
    fn builders_walk_to_a_supplied_site_and_stop_when_the_leader_dies() {
        let (r, mut sim, mut c, _, mut f) = roster::build_procedural_world(4217, 4);
        r.activate();
        let mut v = build::Village::default();
        let bp = generate_house(
            7,
            r.era,
            r.culture,
            GroundPoint { x: 160, z: 100 },
            HousePreset::Cottage,
        );
        let id = v.ledger.stake(bp).unwrap();
        let edge = v.ledger.buildings[&id]
            .blueprint
            .footprint_rect(0)
            .unwrap()
            .min;
        let [leader, worker] = [0, 1].map(direct::actor);
        c.area.obstacles.clear();
        let here = GroundPoint {
            x: edge.x - 50,
            z: edge.z,
        };
        let start = GroundPoint {
            x: edge.x - 60,
            z: edge.z,
        };
        for (who, x) in [(&leader, here), (&worker, start)] {
            sim.relocate_debug(who, x, &c.area).unwrap();
        }
        let pos = |sim: &SimulationEngine| sim.world().spatial_state(&worker).unwrap().position();
        assert!(f.company.order(&sim, &leader, &worker, Order::Join, 22));
        assert!(
            f.company
                .order(&sim, &leader, &worker, Order::Assign(Role::Builder), 22)
        );
        let tick = |sim: &mut SimulationEngine,
                    f: &mut folk::Folk,
                    c: &mut direct::Control,
                    v: &mut build::Village| {
            sim.advance();
            advance(sim, &r, f, c, Some(v), 0, &state());
        };
        tick(&mut sim, &mut f, &mut c, &mut v);
        assert_eq!(pos(&sim), start);
        assert!(!f.escort.building());
        let site = v.ledger.buildings.get_mut(&id).unwrap();
        site.stock = Some(Stock {
            brought: bill(&site.blueprint),
            planks: 0,
        });
        tick(&mut sim, &mut f, &mut c, &mut v);
        assert_ne!(pos(&sim), start);
        assert_eq!(
            f.escort.previous(&worker, pos(&sim), sim.tick()),
            Some(start)
        );
        assert_eq!(f.escort.hands(&f, &sim, &v.ledger.buildings[&id]), 0);
        for _ in 0..12 {
            tick(&mut sim, &mut f, &mut c, &mut v);
        }
        assert!(f.escort.work(1, &c, 0.).is_some());
        assert_eq!(f.escort.hands(&f, &sim, &v.ledger.buildings[&id]), 1);
        let mut alone = v.ledger.clone();
        alone.advance(0.1);
        v.ledger
            .advance_with_labour(0.1, |b| 1 + f.escort.hands(&f, &sim, b));
        assert_eq!(
            v.ledger.buildings[&id].progress,
            2. * alone.buildings[&id].progress
        );
        sim.execute(SimulationCommand::KillCharacter(leader))
            .unwrap();
        tick(&mut sim, &mut f, &mut c, &mut v);
        assert!(f.company.is_empty() && !f.escort.building());
    }

    #[test]
    fn followers_detour_around_a_closed_wall_without_crossing_it() {
        let (r, mut sim, mut c, mut v, mut f) = roster::build_procedural_world(4217, 4);
        r.activate();
        let [me, a] = [0, 1].map(direct::actor);
        c.area.obstacles.clear();
        for (id, x) in [(&me, 10), (&a, 0)] {
            sim.relocate_debug(id, GroundPoint { x, z: 0 }, &c.area)
                .unwrap();
        }
        assert!(f.company.order(&sim, &me, &a, Order::Join, 22));
        let dest = GroundPoint { x: 85, z: 0 };
        let wall = direct::rect(35, 0, 5, 15);
        c.area.obstacles.push(wall);
        sim.relocate_debug(&me, dest, &c.area).unwrap();
        let mut past = false;
        let mut at = GroundPoint { x: 0, z: 0 };
        for _ in 0..24 {
            sim.advance();
            advance(&mut sim, &r, &mut f, &mut c, Some(&mut v), 0, &state());
            at = sim.world().spatial_state(&a).unwrap().position();
            assert!(!wall.contains(at));
            past |= at.z.abs() > 15;
        }
        assert!(
            past && at.distance_squared(dest) <= 22 * 22,
            "stopped at {at:?}"
        );
        f.disband(&mut sim, &c.area);
        assert!(!f.bound(1) && !f.along(1));
    }

    #[test]
    fn lighting_a_fire_brings_a_visitor_once_even_when_refuelled() {
        use crate::tests::{direct_app, keys};
        use chronicles_core::harvest::Source;
        let mut app = direct_app();
        app.edit_schedule(Update, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
        let seed = realm::begin(4217, None, None);
        terrain::elsewhere(Some(seed));
        let (r, mut sim, mut c, v, f) = roster::build_procedural_world(seed, 4);
        r.activate();
        let me = direct::actor(0);
        let tree = c
            .sites
            .iter()
            .copied()
            .find(|n| n.source == Source::Tree && !c.removed.contains(n))
            .unwrap();
        sim.relocate_debug(
            &me,
            GroundPoint {
                x: tree.x,
                z: tree.z,
            },
            &planet::bounds(),
        )
        .unwrap();
        sim.gather(&me, tree, &c.sites).unwrap();
        c.removed.insert(tree);
        let here = (0..200)
            .map(|n| GroundPoint {
                x: terrain::LIMIT + 200 + n * 20,
                z: 0,
            })
            .find(|&p| {
                let q = offset(p, Vec2::NEG_Y);
                let at = c.local(p);
                dry(&c, p)
                    && dry(&c, q)
                    && dry(&c, offset(q, Vec2::X * FENCES))
                    && (c.floor(at.x, at.y, false) - c.floor(at.x, at.y - 1., false)).abs() <= 0.5
            })
            .unwrap();
        sim.relocate_debug(&me, here, &planet::bounds()).unwrap();
        let n = r.entries.len();
        app.insert_resource(r)
            .insert_resource(SimulationSession(sim))
            .insert_resource(c)
            .insert_resource(v)
            .insert_resource(f);
        let fire = |a: &App| a.world().resource::<folk::Folk>().warmth.fire.unwrap();
        let light = |a: &mut App| keys(a, &[KeyCode::ControlLeft, KeyCode::Digit8], 16);
        light(&mut app);
        let first = fire(&app);
        let guests = app.world().resource::<roster::Roster>();
        assert_eq!(guests.entries.len(), n + 1);
        assert_eq!(guests.entries[n].hangout_spot, first.at);
        assert!(app.world().resource::<folk::Folk>().company.is_empty());
        light(&mut app);
        assert!(fire(&app).until > first.until);
        assert_eq!(
            app.world().resource::<roster::Roster>().entries.len(),
            n + 1
        );
    }

    #[test]
    fn wilderness_camp_has_one_real_visitor_and_they_can_follow_outside_the_valley() {
        let seed = realm::begin(4217, None, None);
        terrain::elsewhere(Some(seed));
        let (mut r, mut sim, mut c, mut v, mut f) = roster::build_procedural_world(seed, 4);
        r.activate();
        let fire = (0..100)
            .map(|n| GroundPoint {
                x: terrain::LIMIT + 200 + n * 20,
                z: 0,
            })
            .find(|&at| dry(&c, at) && dry(&c, offset(at, Vec2::X * FENCES)))
            .unwrap();
        let me = direct::actor(0);
        sim.relocate_debug(&me, fire, &planet::bounds()).unwrap();
        let n = r.entries.len();
        assert!(visitor(&mut sim, &mut r, &mut f, &c, &v, fire));
        assert!(!visitor(&mut sim, &mut r, &mut f, &c, &v, fire));
        assert_eq!(r.entries.len(), n + 1);
        assert!(r.valid(&sim));
        let guest = &r.entries[n].id;
        assert!(f.company.order(&sim, &me, guest, Order::Join, 22));
        let pos = |sim: &SimulationEngine| sim.world().spatial_state(guest).unwrap().position();
        let start = pos(&sim);
        let there = offset(fire, Vec2::X * 7.);
        sim.relocate_debug(&me, there, &planet::bounds()).unwrap();
        advance(&mut sim, &r, &mut f, &mut c, Some(&mut v), 0, &state());
        assert!(pos(&sim).distance_squared(there) < start.distance_squared(there));
        assert!(pos(&sim).distance_squared(start) <= 17 * 17);
        let json = serde_json::to_string(&f).unwrap();
        let again = serde_json::from_str::<folk::Folk>(&json)
            .unwrap()
            .restored(n + 1)
            .unwrap();
        assert_eq!(again.company, f.company);
    }
}
