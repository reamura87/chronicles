//! The rooms over the ground floor, and the stairs that go up to them.
//!
//! Each adjacent pair can share a shaft or use a different run.
mod decks;
mod fittings;
mod path;
#[cfg(test)]
mod project_tests;
use crate::blueprint::{
    Blueprint, Facing, Fixture, FixtureKind, RoomKind, WallAxis, WallEdge, WallKind,
};
pub use path::{StairPath, StairShape};
mod plans;
use crate::mix;
use crate::style::style_for;
use crate::walk::Floor;
use chronicles_core::{GroundPoint, WalkRect};
pub use plans::{MAX_FLOORS, StoreyPlan};

/// Cells a flight takes.
const LONG: i8 = 4;
/// Where the first step begins, in metres from the start of the flight, and
/// how far the steps go from there.
pub const FOOT: f32 = 0.45;
pub const RUN: f32 = 3.10;
/// How many times one lifts a foot from one floor to the next.
pub const RISERS: i32 = 14;
/// Beams and boards between two storeys.
pub const BETWEEN: f32 = 0.26;

/// The aligned stairwell shared by the storeys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Flight {
    /// The cell its foot is in.
    pub cell: (i8, i8),
    /// The way up.
    pub up: Facing,
    /// The way into the room beside it.
    pub aside: Facing,
    #[serde(default)]
    pub shape: StairShape,
}

impl Flight {
    /// How far along the flight a place is and how far from its wall, in
    /// metres. `x` and `z` count from the corner of the plot.
    pub fn along(&self, x: f32, z: f32) -> (f32, f32) {
        let middle = (f32::from(self.cell.0) + 0.5, f32::from(self.cell.1) + 0.5);
        let (x, z) = (x - middle.0, z - middle.1);
        let dot = |f: Facing| {
            let (a, b) = f.step();
            x * f32::from(a) + z * f32::from(b) + 0.5
        };
        (dot(self.up), dot(self.aside))
    }

    /// The share of a storey one has gone up at a place, if that is on it.
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        let (s, w) = self.along(x, z);
        if self.shape != StairShape::Wall {
            return self.manual_height(s, w);
        }
        let on = (0.0..=f32::from(LONG)).contains(&s) && (0.0..=1.0).contains(&w);
        on.then(|| climbed(s))
    }

    /// A rectangle of it in decimetres of the world: from and to along the
    /// flight, and from and to away from its wall.
    fn rect(&self, bp: &Blueprint, s: [i32; 2], w: [i32; 2]) -> WalkRect {
        let c = bp.cell_center(self.cell.0, self.cell.1);
        let ((ux, uz), (ax, az)) = (self.up.step(), self.aside.step());
        let at = |s: i32, w: i32| GroundPoint {
            x: c.x + i32::from(ux) * (s - 5) + i32::from(ax) * (w - 5),
            z: c.z + i32::from(uz) * (s - 5) + i32::from(az) * (w - 5),
        };
        let (p, q) = (at(s[0], w[0]), at(s[1], w[1]));
        WalkRect {
            min: GroundPoint {
                x: p.x.min(q.x),
                z: p.z.min(q.z),
            },
            max: GroundPoint {
                x: p.x.max(q.x),
                z: p.z.max(q.z),
            },
        }
    }

    /// For whoever does not go up it is simply in the way.
    pub fn body(&self, bp: &Blueprint) -> WalkRect {
        self.rect(bp, [0, 40], [0, 12])
    }

    /// Where one stands beside its foot, and beside its head a storey higher.
    pub fn landings(&self, bp: &Blueprint) -> [GroundPoint; 2] {
        let ((ux, uz), (ax, az)) = (self.up.step(), self.aside.step());
        if self.shape != StairShape::Wall {
            return self.accesses().map(|(x, z)| bp.cell_center(x, z));
        }
        [6, 34].map(|s| {
            bp.world_point(
                i32::from(self.cell.0) * 10 + 5 + i32::from(ux) * (s - 5) + i32::from(ax) * 10,
                i32::from(self.cell.1) * 10 + 5 + i32::from(uz) * (s - 5) + i32::from(az) * 10,
            )
        })
    }

    /// What keeps one from falling off it, on the way from storey `k`.
    fn rails(&self, bp: &Blueprint, below: bool, above: bool) -> Vec<WalkRect> {
        if self.shape != StairShape::Wall || (below && bp.open_well(self, above)) {
            return self.manual_rails(bp, below, above);
        }
        let mut out = vec![self.rect(bp, [9, 31], [8, 12])];
        if !below {
            // Nobody walks in under the steps.
            out.push(self.rect(bp, [31, 40], [8, 12]));
            out.push(self.rect(bp, [38, 42], [0, 12]));
        } else {
            // What is a wall below may be the middle of the room up here.
            out.push(self.rect(bp, [0, 40], [-2, 2]));
        }
        if !above {
            // Nothing goes on from the last floor, there is only the hole.
            out.push(self.rect(bp, [0, 9], [8, 12]));
            out.push(self.rect(bp, [-2, 2], [0, 12]));
        }
        out
    }
}

/// How much of a storey one has gone up `s` metres along a flight.
pub fn climbed(s: f32) -> f32 {
    let i = ((s - FOOT) / RUN * (RISERS - 1) as f32).floor() as i32 + 1;
    i.clamp(0, RISERS) as f32 / RISERS as f32
}

impl Blueprint {
    /// From one floor to the next, in metres.
    pub fn rise(&self) -> f32 {
        style_for(self.era, self.culture).wall_height + BETWEEN
    }

    /// The stairs to the rooms above, if it has some and there is a place for
    /// them that nothing stands in.
    pub fn flight(&self) -> Option<Flight> {
        if self.floors < 2 || self.purpose.sacred() {
            return None;
        }
        if let Some(f) = self.stair {
            return self.in_canvas(f.cell.0, f.cell.1).then_some(f);
        }
        if self.shaped() {
            return self.local_plan().flight();
        }
        self.flights()
            .into_iter()
            .find(|f| self.in_the_way(f).is_empty() && self.leaves_ways(f))
    }

    /// Every place stairs could go, the best first.
    fn flights(&self) -> Vec<Flight> {
        let mut out: Vec<(i32, Flight)> = Vec::new();
        let indoor = |c: &(i8, i8)| self.cells.get(c).is_some_and(|k| k.is_indoor());
        let edge = |c: (i8, i8), f: Facing| match f {
            Facing::North => WallEdge::north(c.0, c.1),
            Facing::East => WallEdge::east(c.0, c.1),
            Facing::South => WallEdge::south(c.0, c.1),
            Facing::West => WallEdge::west(c.0, c.1),
        };
        for &cell in self.cells.keys() {
            for up in [Facing::North, Facing::East, Facing::South, Facing::West] {
                for aside in [up.turn(), up.turn().turn().turn()] {
                    let f = Flight {
                        cell,
                        up,
                        aside,
                        shape: StairShape::Wall,
                    };
                    let back = aside.turn().turn();
                    let cells = f.cells();
                    if !cells.iter().all(indoor)
                        || cells[..3]
                            .iter()
                            .any(|&c| self.walls.contains_key(&edge(c, up)))
                    {
                        continue;
                    }
                    let (dx, dz) = aside.step();
                    let beside = |c: (i8, i8)| (c.0 + dx, c.1 + dz);
                    let opens = indoor(&beside(cells[0]))
                        && !self.walls.contains_key(&edge(cells[0], aside))
                        && self.cells.contains_key(&beside(cells[3]));
                    let walls =
                        [0, 1, 2, 3].map(|i| self.walls.get(&edge(cells[i], back)).copied());
                    let door = cells.iter().any(|&c| {
                        [up, aside, back, up.turn().turn()]
                            .iter()
                            .any(|&d| self.walls.get(&edge(c, d)).is_some_and(|k| k.is_passable()))
                    });
                    if !opens || door || walls.contains(&None) {
                        continue;
                    }
                    let panes = walls
                        .iter()
                        .filter(|w| **w == Some(WallKind::Window))
                        .count() as i32;
                    let things = self.in_the_way(&f);
                    let fire = things
                        .iter()
                        .any(|&i| self.fixtures[i].kind == FixtureKind::Hearth);
                    let hidden = !self.walls.contains_key(&edge(cells[3], up));
                    let score = 9 * i32::from(fire)
                        + 2 * things.len() as i32
                        + 3 * panes
                        + i32::from(hidden);
                    out.push((score, f));
                }
            }
        }
        out.sort_by_key(|&(score, f)| (score, f.cell, f.up as u8, f.aside as u8));
        out.into_iter().map(|f| f.1).collect()
    }

    /// Whether one still gets everywhere with stairs there.
    fn leaves_ways(&self, f: &Flight) -> bool {
        let Some(all) = self.footprint_rect(12) else {
            return false;
        };
        let cells = f.cells();
        let mut wanted: Vec<GroundPoint> = self
            .cells
            .iter()
            .filter(|(c, k)| k.is_indoor() && !cells.contains(c))
            .map(|(c, _)| self.cell_center(c.0, c.1))
            .collect();
        wanted.push(f.landings(self)[0]);
        Floor::new(all, &self.wall_obstacles()).still_open(&wanted, &f.body(self))
    }

    /// Which of its fixtures would stand in stairs.
    fn in_the_way(&self, f: &Flight) -> Vec<usize> {
        let body = f.body(self);
        let foot = f.landings(self)[0];
        self.fixtures
            .iter()
            .enumerate()
            .filter(|(_, x)| {
                !x.kind.is_exterior()
                    && (f.cells().contains(&x.cell)
                        || self.taken(x).is_some_and(|r| {
                            let apart = r.min.x > body.max.x
                                || r.max.x < body.min.x
                                || r.min.z > body.max.z
                                || r.max.z < body.min.z;
                            !apart || r.contains(foot)
                        }))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Clears the best place for stairs. A house that has none stays low.
    pub fn make_stairs(&mut self) {
        if self.floors < 2 || self.purpose.sacred() || self.flight().is_some() {
            return;
        }
        let Some(f) = self.flights().into_iter().find(|f| self.leaves_ways(f)) else {
            self.floors = 1;
            return;
        };
        let gone = self.in_the_way(&f);
        let mut i = 0;
        let mut fire = false;
        self.fixtures.retain(|x| {
            i += 1;
            let stays = !gone.contains(&(i - 1));
            fire |= !stays && x.kind == FixtureKind::Hearth;
            stays
        });
        if fire {
            self.fixtures.retain(|x| x.kind != FixtureKind::Chimney);
        }
    }

    /// The storey `k` over the ground as a plan of its own: one room under
    /// the roof beams, with windows in turn and what people keep up there.
    #[must_use]
    pub fn storey(&self, k: u8) -> Self {
        if k == 0 {
            return self.clone();
        }
        if let Some(level) = self.upper.get(usize::from(k - 1)) {
            return self.view_of(level, k);
        }
        if self.shaped() {
            let mut up = self.local_plan().storey(k);
            up.bearing = self.bearing;
            up.frontage = self.frontage.clone();
            return up;
        }
        let mut up = self.clone();
        up.walls.clear();
        up.fixtures.clear();
        up.cells.clear();
        for &(x, z) in self.cells.keys() {
            up.paint_cell(x, z, RoomKind::Hall);
        }
        let shell: Vec<_> = up.walls.keys().copied().collect();
        for e in shell {
            let (at, side) = match e.axis {
                WallAxis::Horizontal => (e.x, [e.x - 1, e.x + 1].map(|x| WallEdge { x, ..e })),
                WallAxis::Vertical => (e.z, [e.z - 1, e.z + 1].map(|z| WallEdge { z, ..e })),
            };
            let within = side.iter().all(|s| up.walls.contains_key(s));
            if within && (i64::from(at) + self.seed as i64 % 2) % 2 == 0 {
                up.walls.insert(e, WallKind::Window);
            }
        }
        if let Some(f) = self.flight() {
            up.furnish_storey(&f, k);
        }
        up
    }

    fn furnish_storey(&mut self, f: &Flight, k: u8) {
        use FixtureKind::*;
        let salt = |c: (i8, i8), n: u64| {
            mix(
                self.seed ^ (u64::from(k) << 40),
                i64::from(c.0),
                i64::from(c.1),
                n,
            )
        };
        let steps = f.cells();
        let mut spots: Vec<(f32, (i8, i8), Facing)> = Vec::new();
        for &c in self.cells.keys().filter(|c| !steps.contains(c)) {
            // Its back to a wall, and rather to one without a window.
            for (edge, facing) in [
                (WallEdge::north(c.0, c.1), Facing::South),
                (WallEdge::south(c.0, c.1), Facing::North),
                (WallEdge::west(c.0, c.1), Facing::East),
                (WallEdge::east(c.0, c.1), Facing::West),
            ] {
                if let Some(&w) = self.walls.get(&edge) {
                    let pane = f32::from(u8::from(w == WallKind::Window));
                    spots.push((salt(c, 0x57 + facing as u64) + pane, c, facing));
                    break;
                }
            }
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        let most = (self.cells.len() / 5).clamp(2, 9);
        let kinds = [Bed, Chest, Shelf, Bed, Desk, Chair, Table, Chest, Bed];
        let turn = (self.seed as usize + usize::from(k)) % 3;
        let next = (k + 1 < self.floors).then_some(*f);
        let mut blocked = self.storey_barriers(f, next);
        let walls = blocked.len();
        let mut have = 0;
        for &(_, cell, facing) in &spots {
            if self.fixtures.len() >= most {
                break;
            }
            self.fixtures.push(Fixture {
                kind: kinds[(self.fixtures.len() + turn) % kinds.len()],
                cell,
                facing,
            });
            // Only what leaves the way to the stairs free.
            blocked.truncate(walls);
            self.add_storey_things(f, next, &mut blocked);
            let count = blocked.len() - walls;
            if count == have {
                self.fixtures.pop();
            } else {
                have = count;
            }
        }
        let busy = |c: &(i8, i8)| steps.contains(c) || self.fixtures.iter().any(|x| x.cell == *c);
        let free: Vec<(i8, i8)> = self.cells.keys().copied().filter(|c| !busy(c)).collect();
        for (kind, at) in [(Rug, free.len() / 2), (Lamp, 0)] {
            if let Some(&cell) = free.get(at) {
                self.fixtures.push(Fixture {
                    kind,
                    cell,
                    facing: Facing::South,
                });
            }
        }
    }

    fn storey_barriers(&self, f: &Flight, next: Option<Flight>) -> Vec<WalkRect> {
        let mut walls = self.wall_obstacles();
        walls.extend(f.rails(self, true, next == Some(*f)));
        if let Some(other) = next.filter(|other| other != f) {
            walls.extend(other.rails(self, false, true));
        }
        walls
    }

    /// Test furniture against the same barriers the player walks around.
    fn add_storey_things(&self, f: &Flight, next: Option<Flight>, out: &mut Vec<WalkRect>) {
        if self.fixtures.is_empty() {
            return;
        }
        let Some(all) = self.footprint_rect(0) else {
            return;
        };
        let head = f.landings(self)[1];
        let wanted = [
            head,
            self.cell_center(f.cell.0, f.cell.1),
            next.map_or(head, |f| f.landings(self)[0]),
        ];
        let mut floor = Floor::new(all, out).from(head);
        for thing in self.fixtures.iter().filter_map(|x| self.taken(x)) {
            if floor.still_open(&wanted, &thing) {
                floor.block(&thing);
                out.push(thing);
            }
        }
    }

    /// Everything in the way for somebody who is `k` storeys up, or half way
    /// there. On the ground that is what the house has anyway, but for the
    /// stairs themselves.
    pub fn storey_obstacles(&self, k: u8) -> Vec<WalkRect> {
        if self.shaped() {
            return self.turn_obstacles(self.local_plan().storey_obstacles(k));
        }
        let Some(f) = self.flight() else {
            return self.walk_obstacles();
        };
        if k == 0 {
            let mut out = self.walk_obstacles();
            for body in f.blockers(self) {
                out.retain(|r| *r != body);
            }
            out.extend(f.rails(self, false, true));
            return out;
        }
        let up = self.storey(k);
        let f = up.stair.unwrap_or(f);
        let next = if self.upper.is_empty() {
            (k + 1 < self.floors).then_some(f)
        } else {
            self.flight_from(k)
        };
        let mut out = up.storey_barriers(&f, next);
        self.column_obstacles(k, &mut out);
        up.add_storey_things(&f, next, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::{Pattern, lay_out};
    use chronicles_core::WalkArea;
    use chronicles_mind::culture::CultureKey;
    use chronicles_mind::era::Era;
    use std::collections::BTreeSet;

    #[test]
    fn one_climbs_to_every_floor_and_down_again() {
        for era in [Era::Classical, Era::Medieval] {
            let mut high = 0;
            for seed in [3, 77, 901] {
                let town = lay_out(seed, era, CultureKey::RiverCurrent, &|_, _| Some(2.));
                assert_ne!(town.pattern, Pattern::Camp);
                for bp in town
                    .houses
                    .iter()
                    .filter(|h| h.floors > 1 && !h.purpose.sacred())
                {
                    high += 1;
                    let f = bp.flight().expect("a high house has stairs");
                    let [foot, head] = f.landings(bp);
                    // Beyond the towers of a castle too.
                    let bounds = bp.footprint_rect(20).unwrap();
                    // On the ground one gets from the door to the foot.
                    let ground = WalkArea {
                        bounds,
                        obstacles: bp.storey_obstacles(0),
                    };
                    let out = bounds.min;
                    assert!(reaches(&ground, out, foot), "{era:?} {seed} {}", bp.name);
                    // From the foot along the steps to the head.
                    for k in 0..bp.floors - 1 {
                        for (level, from, to) in [(k, foot, 20), (k + 1, head, 20)] {
                            let area = WalkArea {
                                bounds,
                                obstacles: bp.storey_obstacles(level),
                            };
                            let mid = f.rect(bp, [to, to], [5, 5]).min;
                            assert!(
                                reaches(&area, from, mid),
                                "{era:?} {seed} {}: storey {level} of {f:?}",
                                bp.name
                            );
                        }
                    }
                    // The last floor does not let one fall into the hole.
                    let last = WalkArea {
                        bounds,
                        obstacles: bp.storey_obstacles(bp.floors - 1),
                    };
                    assert!(!last.open(f.rect(bp, [4, 4], [10, 10]).min));
                    assert!(!reaches(&last, head, out), "{} is open above", bp.name);
                    let up = bp.storey(1);
                    assert!(up.fixtures.len() >= 2, "{} is empty above", bp.name);
                }
            }
            assert!(high >= 30, "{era:?}: only {high} high houses");
        }
    }

    #[test]
    fn steps_go_all_the_way() {
        assert_eq!(climbed(0.), 0.);
        assert_eq!(climbed(FOOT + RUN + 0.01), 1.);
        let mut last = 0.;
        for i in 0..400 {
            let h = climbed(i as f32 * 0.01);
            assert!(h - last < 1.01 / RISERS as f32 && h >= last);
            last = h;
        }
    }

    fn reaches(area: &WalkArea, from: GroundPoint, to: GroundPoint) -> bool {
        let mut seen = BTreeSet::from([(from.x, from.z)]);
        let mut todo = vec![from];
        while let Some(p) = todo.pop() {
            if p == to {
                return true;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let q = GroundPoint {
                    x: p.x + dx,
                    z: p.z + dz,
                };
                if area.open(q) && seen.insert((q.x, q.z)) {
                    todo.push(q);
                }
            }
        }
        false
    }
}
