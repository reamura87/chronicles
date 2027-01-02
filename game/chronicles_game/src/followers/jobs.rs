//! Site work, field trips and watches share the ordinary follower movement
//! and the world's resource ledger. Only orders and cargo survive a reload.
use super::*;
use build::materials::{GRID, REST, ROUND, WORK, patch};
use chronicles_build::{Blueprint, HousePreset, generate_house};
use chronicles_core::farm::{self, Crop, Task as Chore};
use chronicles_core::harvest::{
    NodeId, Source,
    load::{Load, Loose, Patch},
};
use chronicles_motion::act::Act;
use chronicles_sim::company::{Company, Haul, Pasture};
mod fieldwork;

pub(super) const WORK_RADIUS: i32 = GRID * ROUND * 10;
const REACH: u32 = (talk::REACH * 10.) as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Node(NodeId),
    Loose(Patch),
    Bed((i32, i32)),
    Herd(u64, GroundPoint),
    Fence(u64, GroundPoint),
}

impl Target {
    fn point(self) -> GroundPoint {
        match self {
            Self::Node(n) => n.position(),
            Self::Loose(p) => p.position(),
            Self::Bed(at) => farm::spot(at),
            Self::Herd(_, p) | Self::Fence(_, p) => p,
        }
    }

    fn near(self, at: GroundPoint) -> bool {
        match self {
            Self::Node(n) => n.in_reach(at),
            Self::Loose(p) => p.in_reach(at),
            Self::Bed(_) | Self::Herd(..) | Self::Fence(..) => {
                self.point().distance_squared(at) <= i128::from(farm::REACH).pow(2)
            }
        }
    }

    fn duration(self) -> (f32, u8) {
        match self {
            Self::Node(n) => timber::work_seconds(n.source),
            Self::Loose(_) => (WORK, 1),
            Self::Bed(_) | Self::Herd(..) | Self::Fence(..) => (build::farm::TOIL, 1),
        }
    }
}

#[derive(Default, Clone, Debug)]
pub(super) struct Task {
    pub cargo: Option<build::chores::Load>,
    pub target: Option<Target>,
    pub active: bool,
    pub returning: bool,
    pub started: Option<u64>,
    retry: u64,
    blocked: Option<Target>,
    scan: usize,
    next: usize,
    waypoint: Option<GroundPoint>,
    probe: Option<Box<Blueprint>>,
    field: Option<Box<Field>>,
    pub digging: bool,
    pub tilled: Option<(i32, i32)>,
    plot: usize,
    layout_epoch: u64,
}

/// Only remote work orders need a catalogue once the player walks away.
/// Fill at most one tile per turn of the shared search budget.
#[derive(Default, Clone, Debug)]
struct Field {
    sites: gathering::Sites,
    tile: usize,
    growth: u64,
}

impl Field {
    fn extend(&mut self, c: &direct::Control, post: GroundPoint) {
        let growth = c.water.epoch().growth;
        if growth != self.growth {
            self.sites.clear();
            self.tile = 0;
            self.growth = growth;
        }
        let radius = (WORK_RADIUS + 159) / 160;
        if self.tile >= (2 * radius + 1).pow(2) as usize {
            return;
        }
        let (x, z) = square(self.tile);
        self.tile += 1;
        let corner = IVec2::new(post.x.div_euclid(160) + x, post.z.div_euclid(160) + z) * 16;
        self.sites.extend(c.work_sites(corner).filter(|n| {
            (n.x - post.x).abs() <= WORK_RADIUS
                && (n.z - post.z).abs() <= WORK_RADIUS
                && !planet::home(n.x.div_euclid(10), n.z.div_euclid(10))
                && !c.removed.contains(n)
        }));
    }
}

impl Task {
    pub fn ready(&self, tick: u64) -> bool {
        self.target.is_none() && !self.returning && tick >= self.retry
    }

    pub fn pause(&mut self) {
        self.target = None;
        self.started = None;
        self.active = false;
        self.digging = false;
    }

    pub fn blocked(&mut self, tick: u64) {
        self.blocked = self.target;
        self.pause();
        self.next = self.next.wrapping_add(1);
        self.waypoint = None;
        self.retry = tick.saturating_add((WORK / TICK_SECONDS).ceil() as u64);
    }

    pub fn hammer(&self) -> bool {
        self.active && matches!(self.target, Some(Target::Fence(..)))
    }

    pub fn tool(&self) -> Option<Source> {
        match self.target {
            Some(Target::Node(n)) if self.active => Some(n.source),
            _ => None,
        }
    }

    pub fn work(
        &self,
        c: &direct::Control,
        clock: f32,
        gallery: Option<cave::Cave>,
    ) -> Option<build::chores::Work> {
        if let Some(load) = self.cargo {
            return Some(build::chores::Work {
                act: if load == build::chores::Load::Basket {
                    Act::Carry
                } else {
                    Act::Shoulder
                },
                age: clock,
                turn: 0,
                at: Vec3::ZERO,
                turns: false,
            });
        }
        let target = self.target.filter(|_| self.active)?;
        let p = c.local(target.point());
        let (act, height) = match self.tool() {
            Some(Source::Tree) => (Act::ChopTree, 0.9),
            Some(Source::Boulder) => (Act::Mine, 0.25),
            None if self.hammer() => (Act::Mine, 0.7),
            None if self.digging => (Act::Mine, 0.),
            None => (Act::Browse, 0.15),
        };
        let swing = if self.digging || self.hammer() {
            build::chores::BLOW
        } else {
            target.duration().0
        };
        let floor = gallery.map_or_else(|| c.ground_y(p.x, p.y), |v| c.cavern(v, p.x, p.y).0);
        Some(build::chores::Work {
            act,
            age: clock % swing,
            turn: (clock / swing) as u32,
            at: Vec3::new(p.x, floor + height, p.y),
            turns: true,
        })
    }

    pub fn watch(
        &mut self,
        role: Role,
        post: GroundPoint,
        at: GroundPoint,
        area: &WalkArea,
        index: usize,
    ) -> GroundPoint {
        if role == Role::Guard {
            if at.distance_squared(post) <= i128::from((FENCES * 10.) as i32).pow(2) {
                return at;
            }
            return if area.open(post) {
                post
            } else {
                aim_at(post, at, FENCES, index, area)
            };
        }
        if let Some(p) = self.waypoint {
            if at != p && area.open(p) {
                return p;
            }
            self.next = self.next.wrapping_add(1);
            self.waypoint = None;
        }
        // Stagger the circuit so a group doesn't converge on one corner.
        for _ in 0..8 {
            let angle = ((self.next + index) % 8) as f32 * std::f32::consts::FRAC_PI_4;
            let p = offset(post, Vec2::from_angle(angle) * talk::duel::LOOKS);
            if p != at && area.open(p) {
                self.waypoint = Some(p);
                return p;
            }
            self.next = self.next.wrapping_add(1);
        }
        if area.open(post) { post } else { at }
    }
}

pub(super) struct Job<'a> {
    pub timber: Option<&'a timber::Timber>,
    pub sim: &'a mut SimulationEngine,
    pub company: &'a mut Company,
    pub r: &'a roster::Roster,
    pub c: &'a direct::Control,
    pub who: &'a CharacterId,
    pub at: GroundPoint,
    pub here: GroundPoint,
    pub role: Role,
    pub area: &'a WalkArea,
    pub can_search: bool,
    pub claims: &'a mut Vec<Target>,
    pub harvested: &'a mut Vec<NodeId>,
}

/// Near to far in square rings. No grid allocation or per-worker sorting.
fn square(n: usize) -> (i32, i32) {
    if n == 0 {
        return (0, 0);
    }
    let r = (n.isqrt() as i32 + 1) / 2;
    let k = n as i32 - (2 * r - 1).pow(2);
    let d = k % (2 * r);
    match k / (2 * r) {
        0 => (r, d - r),
        1 => (r - d, r),
        2 => (-r, r - d),
        _ => (d - r, -r),
    }
}

impl Job<'_> {
    /// A single explicit order may stake one cottage. Existing plans always
    /// take precedence. Try one of the planner's locations at a time.
    fn found(&mut self, t: &mut Task, v: &mut build::Village, post: GroundPoint) {
        if !self.can_search {
            return;
        }
        let bp = t.probe.get_or_insert_with(|| {
            Box::new(generate_house(
                self.r.world_seed,
                self.r.era,
                self.r.culture,
                post,
                HousePreset::Cottage,
            ))
        });
        let (x, z) = square(t.next);
        // The first cottage doubles as a store for a newly founded village.
        if t.next == 0
            && !bp
                .cells
                .values()
                .any(|&r| r == chronicles_build::RoomKind::Storage)
            && let Some(room) = bp.cells.values_mut().find(|r| r.is_indoor())
        {
            *room = chronicles_build::RoomKind::Storage;
        }
        t.next += 1;
        bp.origin = GroundPoint {
            x: post.x / 10 * 10 + x * 20 - 50,
            z: post.z / 10 * 10 + z * 20 - 50,
        };
        let clear = bp.footprint_rect(4).is_some_and(|rect| {
            !rect.contains(post)
                && !rect.contains(self.at)
                && !self.c.building_obstacles.iter().any(|b| {
                    rect.min.x <= b.max.x
                        && rect.max.x >= b.min.x
                        && rect.min.z <= b.max.z
                        && rect.max.z >= b.min.z
                })
                && !bp.cells.keys().any(|&(i, j)| {
                    self.c.paving.0.contains(&(
                        bp.origin.x / 10 + i32::from(i),
                        bp.origin.z / 10 + i32::from(j),
                    ))
                })
        });
        if clear
            && !build::farm::occupied(self.sim, bp)
            && build::site_clear(bp, self.c, v).is_ok()
            && v.ledger.stake(*t.probe.take().unwrap()).is_ok()
        {
            v.area_dirty = true;
            self.company.assigned_site(self.who);
        } else if t.next >= 31 * 31 {
            t.probe = None;
            self.company.assigned_site(self.who);
        }
    }

    fn available(&self, target: Target, t: &Task) -> bool {
        match target {
            Target::Bed(at) => self.bed_task(at).is_some(),
            Target::Herd(id, at) => {
                self.sim.herd_alive(id)
                    && self.sim.pasture(id).is_none_or(|pen| {
                        pen.at == at
                            && if self.company.haul(self.sim, self.who).materials.fibre > 0 {
                                pen.wants_feed(self.sim.tick())
                            } else {
                                pen.ready.is_some_and(|tick| tick <= self.sim.tick())
                            }
                    })
            }
            Target::Fence(id, at) => self
                .sim
                .pasture(id)
                .is_some_and(|pen| (!pen.plotted || pen.at == at) && !pen.fenced()),
            Target::Node(n) => {
                (self.c.sites.contains(&n)
                    || t.field.as_ref().is_some_and(|f| f.sites.contains(&n)))
                    && !self.c.removed.contains(&n)
                    && !self.c.roofs.covers(n.position())
                    && !self.sim.world().harvest.removed().contains(&n)
                    && !self.c.water.ecology.sprouted(n)
                    && self.c.action.target() != Some(n)
                    && !self.timber.is_some_and(|t| t.reserves(n))
            }
            Target::Loose(p) => {
                !self.sim.world().harvest.is_picked(p, self.sim.tick())
                    && !self.c.roofs.covers(p.position())
                    && (!p.in_reach(self.at)
                        || patch(self.c, p.x.div_euclid(GRID * 10), p.z.div_euclid(GRID * 10))
                            == Some(p))
            }
        }
    }

    fn search(&self, t: &mut Task, post: GroundPoint, want: Load) -> Option<Target> {
        let free = |target| t.blocked != Some(target) && !self.claims.contains(&target);
        if self.role != Role::Herder && (want.wood > 0 || want.stone > 0) {
            if !self.c.area.bounds.contains(post) {
                t.field
                    .get_or_insert_with(Default::default)
                    .extend(self.c, post);
            }
            let edge = |x| NodeId {
                seed: terrain::land().0,
                x,
                z: i32::MIN,
                source: Source::Tree,
            };
            let start = edge(post.x - WORK_RADIUS);
            let end = edge(post.x + WORK_RADIUS + 1);
            let tree = self
                .c
                .sites
                .range(start..end)
                .chain(t.field.iter().flat_map(|f| f.sites.range(start..end)))
                .copied()
                .filter(|n| {
                    (n.z - post.z).abs() <= WORK_RADIUS
                        && match n.source {
                            Source::Tree => want.wood > 0,
                            Source::Boulder => want.stone > 0,
                        }
                })
                .map(Target::Node)
                .filter(|&n| free(n) && self.available(n, t))
                .min_by_key(|n| n.point().distance_squared(self.at));
            if tree.is_some() {
                return tree;
            }
        }
        if matches!(self.role, Role::Settler | Role::Forager | Role::Herder) {
            // At most a row's worth of terrain queries per search, even
            // for rare river clay. Expand to the existing loose-item radius.
            let radius = if self.role == Role::Settler {
                30
            } else {
                ROUND
            };
            let cells = (2 * radius + 1).pow(2) as usize;
            for _ in 0..2 * ROUND + 1 {
                let (i, j) = square(t.scan);
                t.scan += 1;
                if t.scan == cells {
                    t.scan = 0;
                }
                if let Some(p) = patch(
                    self.c,
                    post.x.div_euclid(GRID * 10) + i,
                    post.z.div_euclid(GRID * 10) + j,
                ) && (self.role == Role::Forager && p.kind == Loose::Fruit
                    || !p.kind.yields().least(want).is_empty())
                    && free(Target::Loose(p))
                    && !self.c.roofs.covers(p.position())
                    && !self.sim.world().harvest.is_picked(p, self.sim.tick())
                {
                    t.scan = 0;
                    return Some(Target::Loose(p));
                }
                if t.scan == 0 {
                    break;
                }
            }
            if t.scan != 0 {
                return None;
            }
        }
        t.blocked = None;
        t.retry = self
            .sim
            .tick()
            .saturating_add((WORK / TICK_SECONDS).ceil() as u64);
        None
    }

    fn harvest(&mut self, t: &mut Task, target: Target) -> Option<GroundPoint> {
        if !self.available(target, t) {
            t.pause();
            return None;
        }
        if !target.near(self.at) {
            t.started = None;
            let center = target.point();
            if !matches!(target, Target::Node(_)) {
                return Some(center);
            }
            let p = aim_at(center, self.at, 1.2, 0, self.area);
            if p != self.at {
                return Some(p);
            }
            t.blocked(self.sim.tick());
            return None;
        }
        t.active = true;
        t.digging =
            matches!(target,Target::Bed(at) if self.bed_task(at).is_some_and(build::farm::act));
        let tick = self.sim.tick();
        let began = *t.started.get_or_insert(tick);
        let (duration, hits) = target.duration();
        if (tick - began) as f32 * TICK_SECONDS < duration * f32::from(hits) {
            return None;
        }
        match target {
            Target::Bed(at) => self.cultivate(t, at),
            Target::Herd(id, at) => {
                self.company.tend_herd(self.sim, self.who, id, at);
            }
            Target::Fence(id, at) => {
                self.company.build_pen(self.sim, self.who, id, at);
            }
            Target::Node(n) => {
                let sites = t
                    .field
                    .as_ref()
                    .filter(|f| f.sites.contains(&n))
                    .map_or(&self.c.sites, |f| &f.sites);
                if self.company.fell_or_quarry(self.sim, self.who, n, sites) {
                    self.harvested.push(n);
                }
            }
            Target::Loose(p) => {
                self.company.collect(self.sim, self.who, p, REST);
            }
        }
        t.pause();
        None
    }

    pub fn advance(
        &mut self,
        step: &mut Step,
        village: Option<&mut build::Village>,
    ) -> Option<GroundPoint> {
        let post = self.company.post(self.who)?;
        let t = &mut step.task;
        // An unstarted bed or pen may now be a street, or another field
        // may have been assigned. Keep carried goods and reselect the site.
        if matches!(self.role, Role::Farmer | Role::Herder)
            && let Some(v) = village.as_deref()
            && t.layout_epoch != v.layout_epoch
        {
            t.layout_epoch = v.layout_epoch;
            t.plot = 0;
            t.retry = 0;
            t.blocked = None;
            t.pause();
        }
        let pack = self.company.haul(self.sim, self.who);
        if self.role == Role::Farmer && pack == Haul::default() {
            return self.farm(t, post, village.as_deref());
        }
        if self.role == Role::Herder
            && pack.food == 0
            && pack.ore.is_none()
            && (pack.materials.total() == u64::from(pack.materials.fibre)
                || pack.materials.total() == u64::from(pack.materials.wood))
        {
            let v = village?;
            let closing = match t.target {
                Some(Target::Fence(id, _)) => {
                    self.sim.pasture(id).filter(|p| !p.fenced()).map(|_| id)
                }
                _ => None,
            };
            let goal = self.herd(t, post, pack, v);
            if let Some(pen) = closing
                .and_then(|id| self.sim.pasture(id))
                .filter(|p| p.fenced())
            {
                v.rails.extend(build::farm::yard_walls(pen));
                v.area_dirty = true;
            }
            return goal;
        }
        let builder = self.role == Role::Settler;
        let mut want = Load::default();
        let mut building = false;
        t.returning = false;
        let cargo = if pack.food > 0 {
            build::chores::Load::Basket
        } else if pack.materials.wood > 0 {
            build::chores::Load::Wood
        } else {
            build::chores::Load::Sack
        };
        if let Some(v) = village.as_deref()
            && pack != Haul::default()
            && (!builder
                || !v.ledger.buildings.values().any(|b| {
                    b.stock.is_some()
                        && !b.is_complete()
                        && !b.lacks().least(pack.materials).is_empty()
                        && build::beside(&b.blueprint, post).is_some_and(|d| d <= WORK_RADIUS)
                }))
            && let Some((b, place)) =
                build::warehouse::nearest(&v.ledger, post, country::FAR * 10, |_| true)
        {
            t.pause();
            if place.access.contains(self.at) {
                self.company.deposit(self.sim, self.who, place);
                return None;
            }
            t.cargo = Some(cargo);
            t.returning = true;
            return workplace(b, self.at, self.area).map(|p| p.0);
        }
        if let Some(v) = village.filter(|_| builder || !pack.materials.is_empty()) {
            let site = v
                .ledger
                .buildings
                .values()
                .filter(|b| {
                    b.stock.is_some()
                        && !b.is_complete()
                        && (builder || !b.lacks().least(pack.materials).is_empty())
                })
                .filter_map(|b| Some((build::beside(&b.blueprint, post)?, b)))
                .filter(|(d, _)| *d <= WORK_RADIUS)
                .min_by_key(|(d, _)| *d);
            if let Some((_, b)) = site {
                building = true;
                self.company.assigned_site(self.who);
                t.probe = None;
                want = b.lacks();
                if builder
                    && t.target.is_none()
                    && pack.materials.least(want).is_empty()
                    && !want.is_empty()
                    && let Some((store, place)) =
                        build::warehouse::nearest(&v.ledger, post, country::FAR * 10, |id| {
                            !self
                                .sim
                                .world()
                                .harvest
                                .stored(id)
                                .materials
                                .least(want)
                                .is_empty()
                        })
                {
                    if place.access.contains(self.at) {
                        self.company.fetch(self.sim, self.who, place, want);
                        return None;
                    }
                    return workplace(store, self.at, self.area).map(|p| p.0);
                }
                if !pack.materials.least(want).is_empty() || builder && want.is_empty() {
                    t.pause();
                    let (place, aim) = workplace(b, self.at, self.area)?;
                    if !at_site(b, self.at) {
                        t.cargo = (pack != Haul::default()).then_some(cargo);
                        return Some(place);
                    }
                    let given = self.company.supply(self.sim, self.who, want);
                    let id = b.blueprint.id;
                    let b = v.ledger.buildings.get_mut(&id)?;
                    if let Some(stock) = b.stock.as_mut() {
                        stock.brought = stock.brought.plus(given);
                    }
                    if builder && b.progress < b.reach() {
                        step.site = Some((b.blueprint.id, aim));
                    }
                    return None;
                }
            } else if builder && self.company.may_stake(self.who) {
                self.found(t, v, post);
                return None;
            }
        }
        if !building && pack != Haul::default() {
            t.pause();
            if self.c.cave.is_some() || self.company.deliver(self.sim, self.who, REACH) {
                return None;
            }
            t.returning = true;
            t.cargo = Some(cargo);
            return Some(aim_at(self.here, self.at, FENCES, 0, self.area));
        }
        match self.role {
            Role::CaveMiner => return entrance(post).map(|v| v.point(0., 0.)),
            Role::Woodcutter => want.wood = 1,
            Role::Miner => want.stone = 1,
            Role::Settler if !building => {
                t.pause();
                return (self.at.distance_squared(post) > i128::from(REACH).pow(2)).then_some(post);
            }
            _ => {}
        }
        if t.target.is_none()
            && self.can_search
            && let Some(target) = self.search(t, post, want)
        {
            t.target = Some(target);
            self.claims.push(target);
        }
        self.harvest(t, t.target?)
    }
}
