//! Where a body can stand in a house: walls with room for shoulders beside
//! them, posts, and the furniture that is really in the way.
//!
//! Everything is in decimetres, and each rectangle is already wider than the
//! thing itself by the body of whoever walks past it.
use crate::blueprint::{Blueprint, Facing, Fixture, FixtureKind, RoomKind, WallAxis, WallEdge};
use chronicles_core::{GroundPoint, WalkRect};
use std::collections::BTreeMap;

/// From the middle of a wall to the middle of somebody who leans on it.
pub const BESIDE_WALL: i32 = 3;

impl Facing {
    /// The cell in front, as a step.
    pub fn step(self) -> (i8, i8) {
        match self {
            Facing::North => (0, -1),
            Facing::East => (1, 0),
            Facing::South => (0, 1),
            Facing::West => (-1, 0),
        }
    }
}

fn rect(x0: i32, z0: i32, x1: i32, z1: i32) -> WalkRect {
    WalkRect {
        min: GroundPoint { x: x0, z: z0 },
        max: GroundPoint { x: x1, z: z1 },
    }
}

fn holds(r: &WalkRect, x: i32, z: i32) -> bool {
    (r.min.x..=r.max.x).contains(&x) && (r.min.z..=r.max.z).contains(&z)
}

impl Blueprint {
    /// How long a bed is in decimetres: as long as a person if the cell in
    /// front is free, and else a short one.
    pub fn bed_length(&self, bed: &Fixture) -> i32 {
        let (dx, dz) = bed.facing.step();
        let next = (bed.cell.0 + dx, bed.cell.1 + dz);
        let edge = match bed.facing {
            Facing::North => WallEdge::north(bed.cell.0, bed.cell.1),
            Facing::East => WallEdge::east(bed.cell.0, bed.cell.1),
            Facing::South => WallEdge::south(bed.cell.0, bed.cell.1),
            Facing::West => WallEdge::west(bed.cell.0, bed.cell.1),
        };
        let free = self.cells.get(&next).is_some_and(|k| k.is_indoor())
            && !self.stair_reserved(next)
            && !self.walls.contains_key(&edge)
            && !self
                .fixtures
                .iter()
                .any(|f| f.cell == next && f.kind != FixtureKind::Rug)
            // Nobody sleeps across the way in.
            && !self
                .walls
                .iter()
                .any(|(e, k)| k.is_passable() && e.neighbors().contains(&next));
        if free { 18 } else { 9 }
    }

    /// The part of the floor a fixture takes, if one cannot walk over it.
    pub(crate) fn taken(&self, f: &Fixture) -> Option<WalkRect> {
        // Across, from the wall behind it, and how far out.
        let (side, near, far) = match f.kind {
            FixtureKind::Bed => (5, 0, self.bed_length(f) + 2),
            FixtureKind::Table | FixtureKind::Desk => (5, 0, 9),
            FixtureKind::Hearth => (5, 0, 10),
            FixtureKind::Shelf => (5, 0, 5),
            FixtureKind::Chest => (5, 0, 7),
            FixtureKind::Chair | FixtureKind::Planter => (3, 2, 8),
            FixtureKind::Bench => (5, 2, 8),
            FixtureKind::Rug
            | FixtureKind::Lantern
            | FixtureKind::Lamp
            | FixtureKind::PorchSteps
            | FixtureKind::Chimney => return None,
        };
        let x = self.origin.x + i32::from(f.cell.0) * 10 + 5;
        let z = self.origin.z + i32::from(f.cell.1) * 10 + 5;
        let (a, b) = (near - 5, far - 5);
        Some(match f.facing {
            Facing::South => rect(x - side, z + a, x + side, z + b),
            Facing::North => rect(x - side, z - b, x + side, z - a),
            Facing::East => rect(x + a, z - side, x + b, z + side),
            Facing::West => rect(x - b, z - side, x - a, z + side),
        })
    }

    /// Cells one cannot stand in the middle of.
    pub(crate) fn full_cells(&self) -> Vec<(i8, i8)> {
        if self.shaped() && self.floors > 1 {
            return self.local_plan().full_cells();
        }
        let mut boxes: Vec<_> = self
            .fixtures
            .iter()
            .filter(|f| !f.kind.is_exterior())
            .filter_map(|f| self.taken(f))
            .collect();
        if let Some(f) = self.flight() {
            boxes.extend(f.blockers(self));
        }
        boxes.extend(self.holy_boxes());
        self.cells
            .keys()
            .copied()
            .filter(|&(x, z)| {
                let a = self.origin.x + i32::from(x) * 10 + 5;
                let b = self.origin.z + i32::from(z) * 10 + 5;
                boxes.iter().any(|r| holds(r, a, b))
            })
            .collect()
    }

    /// Where one goes down to the ground: the last edge of floor in front of
    /// every way in, and the way down from there.
    pub fn stairs(&self) -> Vec<(WallEdge, Facing)> {
        let mut out = Vec::new();
        for entry in self.exterior_entries() {
            let (dx, dz) = (
                entry.outside.0 - entry.inside.0,
                entry.outside.1 - entry.inside.1,
            );
            let facing = match (dx, dz) {
                (0, 1) => Facing::South,
                (0, _) => Facing::North,
                (1, _) => Facing::East,
                _ => Facing::West,
            };
            let mut c = entry.outside;
            while self.cells.get(&c) == Some(&RoomKind::Porch) {
                c = (c.0 + dx, c.1 + dz);
            }
            if self.cells.contains_key(&c) {
                continue;
            }
            let edge = match facing {
                Facing::South => WallEdge::north(c.0, c.1),
                Facing::North => WallEdge::south(c.0, c.1),
                Facing::East => WallEdge::west(c.0, c.1),
                Facing::West => WallEdge::east(c.0, c.1),
            };
            if !out.contains(&(edge, facing)) {
                out.push((edge, facing));
            }
        }
        out
    }

    /// The open edges of a porch that nobody goes down from.
    pub fn rails(&self) -> Vec<WallEdge> {
        let deck = self.upper_view();
        let stairs = if deck { Vec::new() } else { self.stairs() };
        // Balconies have a rail even opposite their doorway.
        if !deck && stairs.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (&(x, z), &kind) in &self.cells {
            if kind != RoomKind::Porch {
                continue;
            }
            for (edge, next) in [
                (WallEdge::north(x, z), (x, z - 1)),
                (WallEdge::south(x, z), (x, z + 1)),
                (WallEdge::west(x, z), (x - 1, z)),
                (WallEdge::east(x, z), (x + 1, z)),
            ] {
                if !self.cells.contains_key(&next)
                    && !self.walls.contains_key(&edge)
                    && !stairs.iter().any(|s| s.0 == edge)
                {
                    out.push(edge);
                }
            }
        }
        if let Some((source, _)) = &self.view
            && !source.guards.is_empty()
        {
            out.retain(|edge| source.guards.get(edge) != Some(&false));
            out.extend(
                source
                    .guards
                    .iter()
                    .filter_map(|(&edge, &on)| on.then_some(edge)),
            );
        }
        out
    }

    /// The free posts of a porch, in cells, and whether each is at a corner.
    pub fn porch_posts(&self) -> Vec<((i8, i8), bool)> {
        let wall = |p: (i8, i8)| {
            self.walls.keys().any(|e| {
                let end = match e.axis {
                    WallAxis::Horizontal => (e.x + 1, e.z),
                    WallAxis::Vertical => (e.x, e.z + 1),
                };
                (e.x, e.z) == p || end == p
            })
        };
        let mut porch: BTreeMap<(i8, i8), bool> = BTreeMap::new();
        for (&(x, z), &kind) in &self.cells {
            if kind != RoomKind::Porch {
                continue;
            }
            for p in [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)] {
                let round = [(p.0 - 1, p.1 - 1), (p.0, p.1 - 1), (p.0 - 1, p.1), p];
                let held = round.iter().filter(|c| self.cells.contains_key(c)).count();
                if held < 4 && !wall(p) {
                    porch.insert(p, held != 2);
                }
            }
        }
        // Between two corners every other place is enough.
        porch
            .iter()
            .filter(|&(&p, &corner)| {
                let odd = (p.0 + p.1).rem_euclid(2) == 1;
                let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|d| porch.get(&(p.0 + d.0, p.1 + d.1)) == Some(&true));
                corner || !(odd || beside)
            })
            .map(|(&p, &corner)| (p, corner))
            .collect()
    }

    /// Walls alone, with a way through every door and arch.
    pub fn wall_obstacles(&self) -> Vec<WalkRect> {
        if self.shaped() {
            return self.turn_obstacles(self.local_plan().wall_obstacles());
        }
        let mut out = Vec::new();
        let r = BESIDE_WALL;
        for (&edge, &kind) in &self.walls {
            let x = self.origin.x + i32::from(edge.x) * 10;
            let z = self.origin.z + i32::from(edge.z) * 10;
            let parts: &[(i32, i32)] = if kind.is_passable() {
                &[(0, 3), (7, 10)]
            } else {
                &[(0, 10)]
            };
            for &(a, b) in parts {
                out.push(match edge.axis {
                    WallAxis::Horizontal => rect(x + a, z - r, x + b, z + r),
                    WallAxis::Vertical => rect(x - r, z + a, x + r, z + b),
                });
            }
        }
        for edge in self.rails() {
            let x = self.origin.x + i32::from(edge.x) * 10;
            let z = self.origin.z + i32::from(edge.z) * 10;
            out.push(match edge.axis {
                WallAxis::Horizontal => rect(x, z - 2, x + 10, z + 2),
                WallAxis::Vertical => rect(x - 2, z, x + 2, z + 10),
            });
        }
        out
    }

    /// Everything in the way in a finished house. A thing that would shut
    /// somebody in or out is left out: better to brush past a chest than to
    /// never leave the bedroom.
    pub fn walk_obstacles(&self) -> Vec<WalkRect> {
        if self.shaped() {
            return self.turn_obstacles(self.local_plan().walk_obstacles());
        }
        let mut out = self.wall_obstacles();
        let Some(all) = self.footprint_rect(12) else {
            return out;
        };
        let flight = self.flight();
        if let Some(f) = flight {
            out.extend(f.blockers(self));
        }
        self.column_obstacles(0, &mut out);
        out.extend(self.holy_boxes());
        let mut things: Vec<WalkRect> = self
            .porch_posts()
            .into_iter()
            .map(|((x, z), _)| {
                let x = self.origin.x + i32::from(x) * 10;
                let z = self.origin.z + i32::from(z) * 10;
                rect(x - 2, z - 2, x + 2, z + 2)
            })
            .collect();
        things.extend(self.fixtures.iter().filter_map(|f| self.taken(f)));
        if things.is_empty() {
            return out;
        }
        let mut wanted = self.interior_walk_points();
        wanted.extend(self.primary_interior_point());
        wanted.extend(self.porch_or_yard_point());
        wanted.extend(flight.map(|f| f.landings(self)[0]));
        for (&e, _) in self.walls.iter().filter(|(_, k)| k.is_passable()) {
            for (x, z) in e.neighbors() {
                // Before and behind every door there is room.
                let c = self.cell_center(x, z);
                let door = match e.axis {
                    WallAxis::Horizontal => GroundPoint {
                        x: c.x,
                        z: self.origin.z + i32::from(e.z) * 10,
                    },
                    WallAxis::Vertical => GroundPoint {
                        x: self.origin.x + i32::from(e.x) * 10,
                        z: c.z,
                    },
                };
                wanted.push(door);
            }
        }
        let mut floor = Floor::new(all, &out);
        for thing in things {
            if floor.still_open(&wanted, &thing) {
                floor.block(&thing);
                out.push(thing);
            }
        }
        out
    }
}

/// The plot, decimetre by decimetre.
pub(crate) struct Floor {
    all: WalkRect,
    from: GroundPoint,
    wide: usize,
    shut: Vec<bool>,
    // Reuse the traversal buffer for all placements on this floor.
    reached: Vec<bool>,
    todo: Vec<(i32, i32)>,
}

impl Floor {
    pub(crate) fn new(all: WalkRect, walls: &[WalkRect]) -> Self {
        let wide = (all.max.x - all.min.x + 1) as usize;
        let deep = (all.max.z - all.min.z + 1) as usize;
        let mut floor = Self {
            all,
            from: all.min,
            wide,
            shut: vec![false; wide * deep],
            reached: vec![false; wide * deep],
            todo: Vec::new(),
        };
        for r in walls {
            floor.block(r);
        }
        floor
    }

    /// Counted from another place than the open ground before the house.
    pub(crate) fn from(mut self, p: GroundPoint) -> Self {
        self.from = p;
        self
    }

    pub(crate) fn block(&mut self, r: &WalkRect) {
        for z in r.min.z.max(self.all.min.z)..=r.max.z.min(self.all.max.z) {
            for x in r.min.x.max(self.all.min.x)..=r.max.x.min(self.all.max.x) {
                let i = self.index(x, z);
                self.shut[i] = true;
            }
        }
    }

    fn index(&self, x: i32, z: i32) -> usize {
        (z - self.all.min.z) as usize * self.wide + (x - self.all.min.x) as usize
    }

    /// Whether all of `wanted` can still be reached from there with one
    /// more thing in the way.
    pub(crate) fn still_open(&mut self, wanted: &[GroundPoint], more: &WalkRect) -> bool {
        let from = self.from;
        if !holds(&self.all, from.x, from.z) {
            return false;
        }
        let start = self.index(from.x, from.z);
        if self.shut[start] || holds(more, from.x, from.z) {
            return false;
        }
        self.reached.fill(false);
        self.reached[start] = true;
        self.todo.clear();
        self.todo.push((from.x, from.z));
        while let Some((x, z)) = self.todo.pop() {
            for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if !holds(&self.all, nx, nz) || holds(more, nx, nz) {
                    continue;
                }
                let i = self.index(nx, nz);
                if !self.reached[i] && !self.shut[i] {
                    self.reached[i] = true;
                    self.todo.push((nx, nz));
                }
            }
        }
        wanted
            .iter()
            .all(|p| !holds(&self.all, p.x, p.z) || self.reached[self.index(p.x, p.z)])
    }
}
