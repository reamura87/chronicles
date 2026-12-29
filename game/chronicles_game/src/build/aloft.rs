//! Going up in a house: on which storey the player is, what is in their way
//! there, and the rooms they see. The world itself knows only places on the
//! ground, so the height is kept here, beside the controls.
use super::{
    frame::{Frame, Make},
    kit::Kit,
    sight::Sight,
    stand::{land_of, mesh_pair},
    surface::{Materials, Surface::*},
    *,
};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use chronicles_build::Flight;
use chronicles_build::storeys::{FOOT, RISERS, RUN};
use chronicles_core::WalkArea;

/// Where the player is in a house of more than one storey.
pub(crate) struct Aloft {
    house: BuildingId,
    player: usize,
    flight: Flight,
    origin: GroundPoint,
    cells: BTreeMap<(i8, i8), RoomKind>,
    /// The lowest floor in the heights of the world, and from one to the next.
    floor: f32,
    rise: f32,
    floors: u8,
    /// Storeys over the ground: half way up the stairs it is a half.
    high: f32,
    /// What is in the way on each of them, and how much was in the way
    /// outside when this was worked out.
    areas: Vec<WalkArea>,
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
        let bounds = bp.footprint_rect(0)?;
        areas.extend((1..bp.floors).map(|k| WalkArea {
            bounds,
            obstacles: bp.storey_obstacles(k),
        }));
        Some(Self {
            house,
            player,
            flight,
            origin: bp.origin,
            cells: bp.cells.clone(),
            floor,
            rise: bp.rise(),
            floors: bp.floors,
            high: 0.,
            areas,
            known: outside.obstacles.len(),
        })
    }

    /// The whole world, but the stairs may be stepped on.
    fn ground(bp: &Blueprint, flight: &Flight, outside: &WalkArea) -> WalkArea {
        let body = flight.body(bp);
        let mut obstacles = outside.obstacles.clone();
        obstacles.retain(|r| *r != body);
        obstacles.extend(bp.storey_obstacles(0));
        WalkArea {
            bounds: outside.bounds,
            obstacles,
        }
    }

    fn storey(&self) -> u8 {
        (self.high.round() as u8).min(self.floors - 1)
    }

    pub fn area(&self) -> &WalkArea {
        &self.areas[usize::from(self.storey())]
    }

    /// How high it is at a place, in storeys: the nearest to where they are
    /// of all that lie over each other there.
    fn storeys_at(&self, p: Vec2) -> f32 {
        let own = self.high;
        match self.flight.height(p.x, p.y) {
            Some(h) => (0..self.floors - 1)
                .map(|n| f32::from(n) + h)
                .min_by(|a, b| (a - own).abs().total_cmp(&(b - own).abs()))
                .unwrap_or(0.),
            None => f32::from(self.storey()),
        }
    }

    fn within(&self, world: Vec2) -> Option<Vec2> {
        let p = world - Vec2::new(scene_units(self.origin.x), scene_units(self.origin.z));
        let cell = (p.x.floor() as i32, p.y.floor() as i32);
        let cell = (i8::try_from(cell.0).ok()?, i8::try_from(cell.1).ok()?);
        self.cells.contains_key(&cell).then_some(p)
    }

    /// They have taken a step to `p`.
    pub fn moved(&mut self, p: GroundPoint) {
        let at = Vec2::new(scene_units(p.x), scene_units(p.z));
        self.high = self.within(at).map_or(0., |p| self.storeys_at(p));
    }

    /// The height of what the player walks on at a place of the world.
    pub fn floor_at(&self, world: Vec2) -> Option<f32> {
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
        self.aloft
            .as_deref()
            .is_some_and(|a| a.player == i && a.high > 0.)
    }
}

/// Knows of the house the player is in, and forgets it once they are out.
pub(super) fn tend(
    mut village: ResMut<Village>,
    mut control: ResMut<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
) {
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
    let same = |a: &Aloft| {
        a.player == player.index
            && village.ledger.buildings.contains_key(&a.house)
            && !village.wrecks.contains(&a.house)
            && a.within(Vec2::new(scene_units(p.x), scene_units(p.z)))
                .is_some()
    };
    if control.aloft.as_deref().is_some_and(|a| !same(a)) {
        control.aloft = None;
        village.above = None;
    }
    if control.aloft.is_none() {
        let found = village.ledger.buildings.iter().find(|(id, b)| {
            !village.wrecks.contains(id)
                && b.blueprint.floors > 1 && b.is_complete() && b.blueprint.inside_indoor(p)
        });
        let made = found.and_then(|(&id, b)| {
            let bp = &b.blueprint;
            let base = village.base_y_for(id, bp, &control);
            let floor = base + style_for(bp.era, bp.culture).floor_height;
            let made = Aloft::new(id, bp, floor, player.index, &control.area)?;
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
        a.areas[0] = area;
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
pub(super) fn stairs(k: &mut Kit, site: &mesh::Site, f: &Flight) {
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
pub(super) fn well(k: &mut Kit, site: &mesh::Site, f: &Flight, up: &Frame, last: bool) {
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
