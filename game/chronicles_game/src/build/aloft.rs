//! Going up in a house: on which storey the player is, what is in their way
//! there, and the rooms they see. The world itself knows only places on the
//! ground, so the height is kept here, beside the controls.
use super::{
    frame::Make,
    kit::Kit,
    sight::Sight,
    stand::{land_of, mesh_pair},
    surface::{Materials, Surface::*},
    *,
};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use chronicles_build::Flight;
mod falls;
mod turns;
pub(crate) use falls::Saved;
mod company;
use chronicles_build::WallEdge;
use chronicles_build::storeys::{FOOT, RISERS, RUN};
use chronicles_core::WalkArea;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Each walker owns a height and shares the building's compiled floors.
#[derive(Clone)]
pub(crate) struct Aloft {
    house: BuildingId,
    player: usize,
    flight: Flight,
    next: [Option<Flight>; 2],
    origin: GroundPoint,
    inverse: Vec2,
    frontage: Option<chronicles_build::Frontage>,
    cells: Arc<[[u32; chronicles_build::MAX_GRID as usize]]>,
    gaps: Arc<[BTreeSet<WallEdge>]>,
    path: Arc<[Vec<GroundPoint>]>,
    last: Option<GroundPoint>,
    fall: Option<falls::Fall>,
    crossing: Option<company::Crossing>,
    /// The lowest floor in the heights of the world, and from one to the next.
    floor: f32,
    rise: f32,
    floors: u8,
    /// Storeys over the ground: half way up the stairs it is a half.
    high: f32,
    /// What is in the way on each of them, and how much was in the way
    /// outside when this was worked out.
    areas: Vec<Arc<WalkArea>>,
    known: usize,
}

impl Aloft {
    fn new(
        house: BuildingId,
        bp: &Blueprint,
        floor: f32,
        player: usize,
        outside: &WalkArea,
    ) -> Option<Self> {
        let flight = bp.flight()?;
        let mut areas = vec![Self::ground(bp, &flight, outside)];
        // A foot must be able to cross the outermost open edge.
        let bounds = bp.footprint_rect(10)?;
        areas.extend((1..bp.floors).map(|k| WalkArea {
            bounds,
            obstacles: bp.storey_obstacles(k),
        }));
        Some(Self {
            house,
            player,
            flight,
            next: [1, 2].map(|k| {
                if bp.upper.is_empty() {
                    (k + 1 < bp.floors).then_some(flight)
                } else {
                    bp.flight_from(k)
                }
            }),
            origin: bp.origin,
            inverse: inverse_axis(axis(bp)),
            frontage: bp.frontage.as_deref().copied(),
            last: None,
            fall: None,
            crossing: None,
            gaps: (0..bp.floors).map(|k| bp.gaps_on(k).collect()).collect(),
            path: (0..bp.floors - 1)
                .map(|k| {
                    let f = if bp.upper.is_empty() {
                        flight
                    } else {
                        bp.flight_from(k).unwrap_or(flight)
                    };
                    let [foot, head] = f.landings(bp);
                    std::iter::once(foot)
                        .chain(f.cells().into_iter().map(|(x, z)| bp.cell_center(x, z)))
                        .chain([head])
                        .collect()
                })
                .collect(),
            cells: (0..bp.floors)
                .map(|level| {
                    let mut rows = [0u32; chronicles_build::MAX_GRID as usize];
                    for &(x, z) in bp.level_cells(level).keys() {
                        rows[z as usize] |= 1u32 << x;
                    }
                    rows
                })
                .collect(),
            floor,
            rise: bp.rise(),
            floors: bp.floors,
            high: 0.,
            areas: areas.into_iter().map(Arc::new).collect(),
            known: outside.obstacles.len(),
        })
    }

    /// The whole world, but the stairs may be stepped on.
    fn ground(bp: &Blueprint, flight: &Flight, outside: &WalkArea) -> WalkArea {
        if let Some(bounds) = bp.footprint_rect(10)
            && (!outside.bounds.contains(bounds.min) || !outside.bounds.contains(bounds.max))
        {
            // Remote buildings lie beyond the town navigation rectangle.
            return WalkArea {
                bounds,
                obstacles: bp.storey_obstacles(0),
            };
        }
        let body = flight.body(bp);
        let mut obstacles = outside.obstacles.clone();
        if !bp.shaped() && flight.shape == chronicles_build::storeys::StairShape::Wall {
            obstacles.retain(|r| *r != body);
        } else {
            // Replace the compiled spans including the full stairs with
            // those for an actor who can climb this flight.
            exchange(&mut obstacles, &bp.walk_obstacles(), &[]);
        }
        obstacles.extend(bp.storey_obstacles(0));
        WalkArea {
            bounds: outside.bounds,
            obstacles,
        }
    }

    fn storey(&self) -> u8 {
        (self.high.round() as u8).min(self.floors - 1)
    }

    pub(crate) fn building(&self) -> BuildingId {
        self.house
    }
    pub(crate) fn using_floor(&self, p: GroundPoint) -> bool {
        self.storey() > 0
            || self
                .within(Vec2::new(scene_units(p.x), scene_units(p.z)))
                .is_some()
    }
    pub fn area(&self) -> &WalkArea {
        &self.areas[usize::from(self.storey())]
    }

    /// How high it is at a place, in storeys: the nearest to where they are
    /// of all that lie over each other there.
    fn storeys_at(&self, p: Vec2) -> f32 {
        let own = self.high;
        let level = self.storey();
        // Only adjacent runs can be reached from this landing. In
        // particular, a stair two floors below is ordinary floor here.
        let mut best = f32::from(level);
        let mut distance = f32::INFINITY;
        for k in level.saturating_sub(1)..=level.min(self.floors - 2) {
            let run = if k == 0 {
                Some(self.flight)
            } else {
                self.next[usize::from(k - 1)]
            };
            if let Some(h) = run
                .filter(|f| {
                    self.gaps[usize::from(level)].is_empty()
                        || f.cells().contains(&(p.x.floor() as i8, p.y.floor() as i8))
                })
                .and_then(|f| f.height(p.x, p.y))
            {
                let y = f32::from(k) + h;
                if (y - own).abs() < distance {
                    distance = (y - own).abs();
                    best = y;
                }
            }
        }
        best
    }

    fn on_plan(&self, world: Vec2) -> Vec2 {
        let p = self
            .inverse
            .rotate(world - Vec2::new(scene_units(self.origin.x), scene_units(self.origin.z)));
        self.frontage
            .as_ref()
            .map_or(p, |f| Vec2::from_array(f.map(p.x, p.y, true)))
    }

    fn within(&self, world: Vec2) -> Option<Vec2> {
        let p = self.on_plan(world);
        self.has_floor(self.storey(), p).then_some(p)
    }
    fn has_floor(&self, level: u8, p: Vec2) -> bool {
        let (x, z) = (p.x.floor() as i32, p.y.floor() as i32);
        self.cells
            .get(usize::from(level))
            .and_then(|c| c.get(z as usize))
            .is_some_and(|row| *row & 1u32.checked_shl(x as u32).unwrap_or(0) != 0)
    }

    /// They have taken a step to `p`.
    pub fn moved(&mut self, p: GroundPoint) {
        let from = self.last.unwrap_or(p);
        self.walked(from, p);
    }

    /// The height of what the player walks on at a place of the world.
    pub fn floor_at(&self, world: Vec2) -> Option<f32> {
        if let Some(f) = self.fall {
            return Some(f.height());
        }
        let p = self.within(world)?;
        Some(self.floor + self.rise * self.storeys_at(p))
    }
}

impl direct::Control {
    /// The ground under the feet of the player, on whichever storey they are.
    pub fn own_ground(&self, x: f32, z: f32) -> f32 {
        if let Some(c) = self.cave {
            return self.cavern(c, x, z).0;
        }
        let world = Vec2::new(x + self.origin.x as f32, z + self.origin.y as f32);
        self.aloft
            .as_deref()
            .and_then(|a| a.floor_at(world))
            .unwrap_or_else(|| self.ground_y(x, z))
    }

    /// The ground at a place for somebody who stands about as high as `y`.
    pub fn ground_near(&self, x: f32, z: f32, y: f32) -> f32 {
        if let Some(c) = self.cave {
            return self.cavern(c, x, z).0;
        }
        let low = self.ground_y(x, z);
        if self.aloft.is_none() {
            return low;
        }
        let own = self.own_ground(x, z);
        if (own - y).abs() < (low - y).abs() {
            own
        } else {
            low
        }
    }

    /// The house whose upper rooms the player is in, and the storey.
    pub fn storey(&self) -> Option<(BuildingId, u8)> {
        let a = self.aloft.as_deref()?;
        Some((a.house, a.storey()))
    }

    /// Whether it is resident `i` who is over the ground floor or on the way
    /// up from it.
    pub fn upstairs(&self, i: usize) -> bool {
        self.walker(i)
            .is_some_and(|a| a.high > 0. || a.fall.is_some())
    }
}

/// Knows of the house the player is in, and forgets it once they are out.
pub(super) fn tend(
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    roster: Option<Res<roster::Roster>>,
) {
    let swapped = control
        .aloft
        .as_ref()
        .is_some_and(|a| a.player != player.index)
        || control.occupants.contains_key(&player.index);
    if swapped || (control.aloft.is_some() && village.above.is_none()) {
        control.exchange_walker(player.index);
        village.above = control.aloft.as_ref().and_then(|a| {
            let bp = &village.ledger.buildings.get(&a.house)?.blueprint;
            Some((
                a.house,
                (1..bp.floors).map(|k| Sight::over(bp, k)).collect(),
            ))
        });
    }
    control.occupants.retain(|&i, a| {
        if !village.ledger.buildings.contains_key(&a.house) || village.wrecks.contains(&a.house) {
            return false;
        }
        if let Some(r) = roster.as_ref() {
            let Some(e) = r.entries.get(i) else {
                return false;
            };
            let Some(p) = session.0.world().spatial_state(&e.id).map(|s| s.position()) else {
                return false;
            };
            if !a.falling() && a.last != Some(p) {
                a.moved(p);
            }
        }
        a.high > 0. || a.falling() || a.crossing.is_some()
    });
    if village.ledger.is_empty() && control.aloft.is_none() {
        return;
    }
    let at = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position());
    let Some(p) = at else {
        control.aloft = None;
        return;
    };
    if let Some(a) = control.aloft.as_deref_mut()
        && !a.falling()
        && a.last != Some(p)
    {
        a.moved(p);
    }
    let same = |a: &Aloft| {
        a.player == player.index
            && village.ledger.buildings.contains_key(&a.house)
            && !village.wrecks.contains(&a.house)
            && (a.fall.is_some()
                || a.within(Vec2::new(scene_units(p.x), scene_units(p.z)))
                    .is_some())
    };
    if control.aloft.as_deref().is_some_and(|a| !same(a)) {
        control.aloft = None;
        village.above = None;
    }
    if control.aloft.is_none() {
        let found = village.ledger.buildings.iter().find(|(id, b)| {
            !village.wrecks.contains(id)
                && b.blueprint.floors > 1
                && b.is_complete()
                && b.blueprint.inside_indoor(p)
        });
        let made = found.and_then(|(&id, b)| {
            let bp = &b.blueprint;
            let base = village.base_y_for(id, bp, &control);
            let floor = base + style_for(bp.era, bp.culture).floor_height;
            let mut made = Aloft::new(id, bp, floor, player.index, &control.area)?;
            made.last = Some(p);
            let above = (1..bp.floors)
                .map(|k| Sight::over(bp, k))
                .collect::<Vec<_>>();
            Some((made, (id, above)))
        });
        if let Some((made, above)) = made {
            control.aloft = Some(Box::new(made));
            village.above = Some(above);
        }
        return;
    }
    // A tree has gone or a wall has come outside.
    let known = control.area.obstacles.len();
    let stale = control.aloft.as_deref().filter(|a| a.known != known);
    let fresh = stale.and_then(|a| {
        let bp = &village.ledger.buildings.get(&a.house)?.blueprint;
        Some(Aloft::ground(bp, &a.flight, &control.area))
    });
    if let Some(area) = fresh
        && let Some(a) = control.aloft.as_deref_mut()
    {
        a.areas[0] = Arc::new(area);
        a.known = known;
    }
}

/// The rooms over the ground floor as they are drawn while the player is in
/// the house, one mesh for each and the roof at last.
#[derive(Default)]
pub(super) struct Rooms {
    job: Option<Task<Vec<Mesh>>>,
    pub parts: Vec<Entity>,
}

pub(super) fn rooms(
    mut commands: Commands,
    mut village: ResMut<Village>,
    control: Res<direct::Control>,
    cinema: Option<Res<cinema::Cinema>>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut seen: Query<&mut Visibility>,
) {
    let Some(mats) = mats else { return };
    let inside = control.storey();
    let village = &mut *village;
    for (id, slot) in &mut village.visuals {
        let mine = inside.filter(|i| i.0 == *id);
        let Some((_, storey)) = mine else {
            if let Some(old) = slot.rooms.take() {
                for e in old.parts {
                    commands.entity(e).despawn();
                }
            }
            continue;
        };
        let Some(rec) = village.ledger.buildings.get(id) else {
            continue;
        };
        let rooms = slot.rooms.get_or_insert_with(|| {
            let bp = rec.blueprint.clone();
            let land = land_of(&bp, &control, slot.base_y);
            let job = async move { mesh::raise_rooms(&bp, &land) };
            Rooms {
                job: Some(AsyncComputeTaskPool::get().spawn(job)),
                parts: Vec::new(),
            }
        });
        if let Some(made) = rooms.job.as_mut().and_then(|t| block_on(poll_once(t))) {
            rooms.job = None;
            rooms.parts = made
                .into_iter()
                .map(|m| {
                    let pair = mesh_pair(meshes.add(m), &mats);
                    commands
                        .spawn((pair, Visibility::Hidden, ChildOf(slot.root)))
                        .id()
                })
                .collect();
            continue;
        }
        // From above one looks into the storey they are on.
        let all = cinema.as_deref().is_some_and(|c| c.on);
        for (i, &e) in rooms.parts.iter().enumerate() {
            if let Ok(mut v) = seen.get_mut(e) {
                v.set_if_neq(if all || i < usize::from(storey) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

/// A place on a flight: along it, away from its wall, and up from the floor
/// it stands on.
fn on(f: &Flight, floor: f32, s: f32, w: f32, y: f32) -> Vec3 {
    let way = |f: Facing| {
        let (x, z) = f.step();
        Vec3::new(f32::from(x), 0., f32::from(z))
    };
    Vec3::new(
        f32::from(f.cell.0) + 0.5,
        floor + y,
        f32::from(f.cell.1) + 0.5,
    ) + way(f.up) * (s - 0.5)
        + way(f.aside) * (w - 0.5)
}

/// The steps from the floor at hand to the next one.
pub(super) fn stairs(k: &mut Kit, site: &mesh::Site, f: &Flight, continues: bool) {
    if f.shape != StairShape::Wall {
        return turns::stairs(k, site, f, continues);
    }
    let rise = site.bp.rise();
    let half = site.f.half;
    let at = |s: f32, w: f32, y: f32| on(f, site.f.floor, s, w, y);
    let (up, run) = (rise / RISERS as f32, RUN / (RISERS - 1) as f32);
    let (near, far) = (half + 0.01, 0.95);
    let sky = std::mem::replace(&mut k.sky, 0.6);
    for i in 0..RISERS - 1 {
        let s = FOOT + run * i as f32;
        let y = up * (i + 1) as f32;
        let tone = site.wood(i + 640) * (0.95 + 0.1 * site.roll(i, 641));
        let mut plank = |a: Vec3, b: Vec3| k.block(a.min(b), a.max(b), Timber, tone);
        plank(at(s - 0.03, near, y - 0.045), at(s + run + 0.01, far, y));
        // The board that closes it from the front.
        plank(
            at(s + 0.01, near, y - up),
            at(s + 0.035, far - 0.02, y - 0.045),
        );
    }
    let across = (at(0., 1., 0.) - at(0., 0., 0.)).normalize();
    let lean = (at(1., 0., 0.) - at(0., 0., 0.)) * -up + Vec3::Y * run;
    for w in [near + 0.02, far - 0.02] {
        let (a, b) = (at(FOOT, w, 0.04), at(FOOT + RUN, w, rise - up + 0.04));
        k.beam(a, b, 0.05, 0.26, lean, Timber, site.wood(660));
    }
    // A rail on the side of the room.
    let rail = far + 0.01;
    let post = |k: &mut Kit, s: f32, i: i32| {
        let y = (s - FOOT) / RUN * (rise - up) + up;
        k.beam(
            at(s, rail, y - 0.30),
            at(s, rail, y + 0.86),
            0.06,
            0.06,
            across,
            Timber,
            site.wood(i + 670),
        );
    };
    for i in 0..5 {
        post(k, FOOT + 0.12 + (RUN - 0.24) * i as f32 / 4., i);
    }
    k.beam(
        at(FOOT, rail, up + 0.84),
        at(FOOT + RUN, rail, rise + 0.84),
        0.075,
        0.06,
        lean,
        Timber,
        site.wood(680),
    );
    k.sky = sky;
}

/// The hole one comes up through: its edges, the boards before the last step
/// and a rail round it. `last` is the floor nothing goes on from.
pub(super) fn well(k: &mut Kit, site: &mesh::Site, f: &Flight, up: &mesh::Site, last: bool) {
    if f.shape != StairShape::Wall || up.bp.open_well(f, !last) {
        return turns::well(k, site, f, up.bp, last);
    }
    let up = &up.f;
    let at = |s: f32, w: f32, y: f32| on(f, site.f.floor, s, w, y);
    let end = FOOT + RUN;
    let tint = site.wood(690);
    let mut plank = |a: Vec3, b: Vec3, tone: f32| k.block(a.min(b), a.max(b), Timber, tint * tone);
    plank(at(end, 0., -0.11), at(4., 1., 0.), 1.0);
    plank(at(0., 0.97, -0.11), at(4., 1.03, 0.004), 0.9);
    plank(at(-0.03, 0., -0.11), at(0.03, 1., 0.004), 0.9);
    let across = (at(0., 1., 0.) - at(0., 0., 0.)).normalize();
    let along = (at(1., 0., 0.) - at(0., 0., 0.)).normalize();
    let high = if up.make == Make::Classic { 0.84 } else { 0.90 };
    let mut fence = |a: Vec3, b: Vec3, side: Vec3, salt: i32| {
        let n = (a.distance(b) / 0.32).round().max(1.) as i32;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            let w = if i == 0 || i == n { 0.075 } else { 0.04 };
            k.beam(
                p,
                p + Vec3::Y * high,
                w,
                w,
                side,
                Timber,
                site.wood(salt + i),
            );
        }
        let lift = Vec3::Y * (high + 0.02);
        k.beam(
            a + lift,
            b + lift,
            0.08,
            0.06,
            Vec3::Y,
            Timber,
            site.wood(salt + 20),
        );
    };
    let from = if last { 0.06 } else { 0.95 };
    fence(at(from, 1., 0.), at(3.05, 1., 0.), across, 700);
    if last {
        fence(at(0.03, 0.1, 0.), at(0.03, 0.96, 0.), along, 730);
    }
    // Upstairs there may be no wall behind it.
    let behind = |c: (i8, i8)| {
        let (dx, dz) = f.aside.step();
        up.cells.contains_key(&(c.0 - dx, c.1 - dz))
    };
    if f.cells().iter().any(|c| behind(*c)) {
        fence(at(0.06, 0., 0.), at(3.94, 0., 0.), across, 760);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_mind::culture::CultureKey;

    /// A way over the ground by single steps, as the keys would lead it.
    fn walk(a: &mut Aloft, from: GroundPoint, to: GroundPoint) -> Option<GroundPoint> {
        let area = a.area();
        let way = area.route(from, to, 48)?;
        let mut p = from;
        for goal in way {
            while p != goal {
                p.x += (goal.x - p.x).signum();
                if p.x == goal.x {
                    p.z += (goal.z - p.z).signum();
                }
                if !a.area().open(p) {
                    return None;
                }
                a.moved(p);
            }
        }
        Some(p)
    }

    #[test]
    fn walk_between_separate_stairwells_in_both_directions() {
        let mut bp = Blueprint::blank(
            GroundPoint { x: 0, z: 0 },
            Era::Medieval,
            CultureKey::RiverCurrent,
            5,
        );
        for x in 1..=12 {
            for z in 1..=12 {
                bp.paint_cell(x, z, RoomKind::Hall);
            }
        }
        bp.walls.insert(WallEdge::south(4, 12), WallKind::Doorway);
        let runs = [
            Flight::manual((3, 3), Facing::East, StairShape::Straight, false),
            Flight::manual((8, 6), Facing::South, StairShape::L, false),
            Flight::manual((3, 9), Facing::East, StairShape::U, false),
        ];
        for (i, &run) in runs.iter().enumerate() {
            if i > 0 {
                bp.add_storey().unwrap();
            }
            bp.place_stair_from(i as u8, run).unwrap();
        }
        bp.validate().unwrap();
        let outside = WalkArea {
            bounds: bp.footprint_rect(30).unwrap(),
            obstacles: bp.walk_obstacles(),
        };
        let mut a = Aloft::new(BuildingId(8), &bp, 0.4, 0, &outside).unwrap();
        let mut p = runs[0].landings(&bp)[0];
        for (i, f) in runs.iter().enumerate() {
            let [foot, head] = f.landings(&bp);
            p = walk(&mut a, p, foot).unwrap();
            assert_eq!(a.storey(), i as u8);
            for &(x, z) in f.cells().iter() {
                p = walk(&mut a, p, bp.cell_center(x, z)).unwrap();
            }
            p = walk(&mut a, p, head).unwrap();
            assert_eq!(a.storey(), i as u8 + 1);
        }
        for (i, f) in runs.iter().enumerate().rev() {
            let [foot, head] = f.landings(&bp);
            p = walk(&mut a, p, head).unwrap();
            assert_eq!(a.storey(), i as u8 + 1);
            for &(x, z) in f.cells().iter().rev() {
                p = walk(&mut a, p, bp.cell_center(x, z)).unwrap();
            }
            p = walk(&mut a, p, foot).unwrap();
            assert_eq!(a.storey(), i as u8);
        }
        let land = frame::Land::flat();
        let rooms = mesh::raise_rooms(&bp, &land);
        for level in 1..bp.floors {
            let cut = mesh::cutaway(&bp, &land, level);
            assert!(cut.shell.count_vertices() > 0);
            assert!(rooms[usize::from(level - 1)].count_vertices() > 0);
        }
    }

    #[test]
    fn walk_both_ways_around_turns_and_onto_a_balcony() {
        for shape in [StairShape::Straight, StairShape::L, StairShape::U] {
            for left in [false, true] {
                let mut bp = Blueprint::blank(
                    GroundPoint { x: 0, z: 0 },
                    Era::Medieval,
                    CultureKey::RiverCurrent,
                    5,
                );
                for x in 0..12 {
                    for z in 0..12 {
                        bp.paint_cell(x, z, RoomKind::Hall);
                    }
                }
                bp.walls.insert(WallEdge::north(3, 0), WallKind::Doorway);
                let f = Flight::manual((5, 5), Facing::North, shape, left);
                bp.place_stair(f).unwrap();
                let at = |x, z| draft::Spot::at(Vec2::new(x, z)).unwrap();
                Planner::on_floor(
                    &mut bp,
                    1,
                    Tool::Room(RoomKind::Porch),
                    at(12.5, 4.5),
                    at(14.5, 7.5),
                    Facing::North,
                )
                .unwrap();
                bp.validate().unwrap();
                let outside = WalkArea {
                    bounds: bp.footprint_rect(30).unwrap(),
                    obstacles: bp.walk_obstacles(),
                };
                let mut a = Aloft::new(BuildingId(8), &bp, 0.4, 0, &outside).unwrap();
                let [foot, head] = f.landings(&bp);
                let mut p = foot;
                let cells = f.cells();
                let mut prev = 0.;
                for &(x, z) in cells.iter() {
                    p = walk(&mut a, p, bp.cell_center(x, z)).unwrap();
                    assert!(a.high >= prev);
                    prev = a.high;
                }
                p = walk(&mut a, p, head).unwrap();
                assert_eq!(a.storey(), 1);
                let edge = bp.cell_center(14, 4);
                p = walk(&mut a, p, edge).unwrap();
                assert_eq!(a.storey(), 1);
                assert!(!a.area().open(bp.world_point(150, 45)));
                p = walk(&mut a, p, head).unwrap();
                for &(x, z) in cells.iter().rev() {
                    p = walk(&mut a, p, bp.cell_center(x, z)).unwrap();
                }
                walk(&mut a, p, foot).unwrap();
                assert_eq!(a.storey(), 0);
                let land = frame::Land::flat();
                let rooms = mesh::raise_rooms(&bp, &land);
                let street = mesh::raise_far(&bp, &land);
                let cut = mesh::cutaway(&bp, &land, 1);
                for m in [&rooms[0], &street.roof, &street.shell, &cut.shell] {
                    let pts = m
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .unwrap()
                        .as_float3()
                        .unwrap();
                    assert!(pts.iter().flatten().all(|v| v.is_finite()));
                    assert!(pts.iter().any(|p| p[0] >= 14.9));
                }
            }
        }
    }

    #[test]
    fn player_can_climb_different_setbacks_and_return() {
        let mut bp = Blueprint::blank(
            GroundPoint { x: 10, z: -40 },
            Era::Medieval,
            CultureKey::RiverCurrent,
            7,
        );
        for x in 0..14 {
            for z in 0..12 {
                bp.paint_cell(x, z, RoomKind::Hall);
            }
        }
        bp.walls.insert(WallEdge::south(7, 11), WallKind::Doorway);
        for k in 1..4 {
            bp.add_storey().unwrap();
            let mut up = bp.storey(k);
            for z in 0..12 {
                up.erase_cell(14 - k as i8, z);
            }
            up.fixtures.push(Fixture {
                cell: (7, k as i8 + 1),
                kind: FixtureKind::Chair,
                facing: Facing::East,
            });
            bp.replace_storey(k, up).unwrap();
            bp.validate().unwrap();
        }
        let outside = WalkArea {
            bounds: bp.footprint_rect(30).unwrap(),
            obstacles: bp.walk_obstacles(),
        };
        let mut a = Aloft::new(BuildingId(4), &bp, 0.4, 0, &outside).unwrap();
        let [foot, head] = a.flight.landings(&bp);
        let c = bp.cell_center(a.flight.cell.0, a.flight.cell.1);
        let (dx, dz) = a.flight.up.step();
        let on = |s: i32| GroundPoint {
            x: c.x + i32::from(dx) * (s - 5),
            z: c.z + i32::from(dz) * (s - 5),
        };
        let mut p = foot;
        for k in 1..4 {
            for target in [on(6), on(20), on(34), head] {
                p = walk(&mut a, p, target).unwrap();
            }
            assert_eq!(a.storey(), k);
            let edge = bp.cell_center(14 - k as i8, 5);
            assert!(
                a.floor_at(Vec2::new(scene_units(edge.x), scene_units(edge.z)))
                    .is_none()
            );
            if k < 3 {
                p = walk(&mut a, p, foot).unwrap();
            }
        }
        for k in (0..3).rev() {
            for target in [on(34), on(20), on(6), foot] {
                p = walk(&mut a, p, target).unwrap();
            }
            assert_eq!(a.storey(), k);
            if k > 0 {
                p = walk(&mut a, p, head).unwrap();
            }
        }
        let flat = frame::Land::flat();
        let rooms = mesh::raise_rooms(&bp, &flat);
        assert_eq!(rooms.len(), 4);
        for (i, m) in rooms[..3].iter().enumerate() {
            let points = m
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let edge = points.iter().map(|p| p[0]).fold(0., f32::max);
            assert!(
                (edge - (13 - i) as f32).abs() < 0.5,
                "level {i} extends to {edge}"
            );
            assert!(points.iter().all(|p| Vec3::from(*p).is_finite()));
        }
        let cut = mesh::cutaway(&bp, &flat, 2);
        let top = cut
            .shell
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(top.iter().any(|p| p[1] > bp.rise() * 2.));
        let far = mesh::raise_far(&bp, &flat);
        assert!(far.roof.count_vertices() > 3);
        assert!(far.roof.count_vertices() < rooms.iter().map(Mesh::count_vertices).sum());
    }

    #[test]
    fn a_player_goes_up_through_the_whole_house_and_comes_down() {
        let town = chronicles_build::town::lay_out(
            41,
            Era::Medieval,
            CultureKey::RiverCurrent,
            &|_, _| Some(2.),
        );
        let mut done = 0;
        for bp in town
            .houses
            .iter()
            .filter(|h| h.floors > 1 && !h.purpose.sacred())
            .take(12)
        {
            let outside = WalkArea {
                bounds: bp.footprint_rect(30).unwrap(),
                obstacles: bp.walk_obstacles(),
            };
            let mut a = Aloft::new(BuildingId(1), bp, 0.4, 0, &outside).unwrap();
            let [foot, head] = a.flight.landings(bp);
            let c = bp.cell_center(a.flight.cell.0, a.flight.cell.1);
            let (dx, dz) = a.flight.up.step();
            let on = |s: i32| GroundPoint {
                x: c.x + i32::from(dx) * (s - 5),
                z: c.z + i32::from(dz) * (s - 5),
            };
            let mut p = foot;
            let mut heights = Vec::new();
            let top = bp.floors - 1;
            for k in 0..top {
                for to in [on(6), on(20), on(34), head] {
                    p = walk(&mut a, p, to).unwrap_or_else(|| panic!("{} at {k}", bp.name));
                }
                assert_eq!(a.storey(), k + 1);
                heights.push(a.high);
                if k + 1 < top {
                    p = walk(&mut a, p, foot).expect("round to the next flight");
                }
            }
            assert_eq!(a.high, f32::from(top));
            let world = Vec2::new(scene_units(head.x), scene_units(head.z));
            let y = a.floor_at(world).unwrap();
            assert!((y - 0.4 - bp.rise() * f32::from(top)).abs() < 1e-3);
            for to in [on(34), on(20), on(6), foot] {
                p = walk(&mut a, p, to).expect("down again");
            }
            assert_eq!(a.storey(), top - 1, "{heights:?}");
            done += 1;
        }
        assert!(done >= 8);
    }
}
