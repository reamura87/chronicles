//! Floor, collision and drawing share one ordered path. Manual stairs
//! enter and leave along their runs. Old stairs use side landings.
use super::*;
type Cell = (i8, i8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StairShape {
    #[default]
    Wall,
    Straight,
    L,
    U,
}

#[derive(Clone, Copy, Debug)]
pub struct StairPath {
    cells: [Cell; 6],
    len: usize,
}
impl std::ops::Deref for StairPath {
    type Target = [Cell];
    fn deref(&self) -> &[Cell] {
        &self.cells[..self.len]
    }
}
impl IntoIterator for StairPath {
    type Item = Cell;
    type IntoIter = std::iter::Take<std::array::IntoIter<Cell, 6>>;
    fn into_iter(self) -> Self::IntoIter {
        self.cells.into_iter().take(self.len)
    }
}

pub(super) fn edge(c: Cell, d: Facing) -> WallEdge {
    match d {
        Facing::North => WallEdge::north(c.0, c.1),
        Facing::East => WallEdge::east(c.0, c.1),
        Facing::South => WallEdge::south(c.0, c.1),
        Facing::West => WallEdge::west(c.0, c.1),
    }
}

impl Flight {
    pub fn manual(cell: Cell, up: Facing, shape: StairShape, left: bool) -> Self {
        let aside = if left {
            up.turn().turn().turn()
        } else {
            up.turn()
        };
        Self {
            cell,
            up,
            aside,
            shape,
        }
    }
    fn tile(&self, s: i8, w: i8) -> Cell {
        let ((dx, dz), (ax, az)) = (self.up.step(), self.aside.step());
        (self.cell.0 + dx * s + ax * w, self.cell.1 + dz * s + az * w)
    }
    pub fn cells(&self) -> StairPath {
        let (end, len) = match self.shape {
            StairShape::Wall | StairShape::Straight => ([(3, 0), (0, 0), (0, 0)], 4),
            StairShape::L => ([(2, 1), (2, 2), (0, 0)], 5),
            StairShape::U => ([(2, 1), (1, 1), (0, 1)], 6),
        };
        let mut cells = [self.cell; 6];
        cells[1] = self.tile(1, 0);
        cells[2] = self.tile(2, 0);
        for (i, (s, w)) in end.into_iter().enumerate() {
            cells[3 + i] = self.tile(s, w);
        }
        StairPath { cells, len }
    }
    pub fn accesses(&self) -> [Cell; 2] {
        match self.shape {
            StairShape::Wall => [self.tile(0, 1), self.tile(3, 1)],
            StairShape::Straight => [self.tile(-1, 0), self.tile(4, 0)],
            StairShape::L => [self.tile(-1, 0), self.tile(2, 3)],
            StairShape::U => [self.tile(-1, 0), self.tile(-1, 1)],
        }
    }
    /// Lower and upper runs expressed as (start cell, uphill direction).
    pub fn runs(&self) -> [(Cell, Facing); 2] {
        let upper = match self.shape {
            StairShape::Wall | StairShape::Straight => (self.tile(2, 0), self.up),
            StairShape::L => (self.tile(2, 1), self.aside),
            StairShape::U => (self.tile(1, 1), self.up.turn().turn()),
        };
        [(self.cell, self.up), upper]
    }
    pub(super) fn manual_height(&self, s: f32, w: f32) -> Option<f32> {
        let within = |a: f32, end: f32| (0.0..=end).contains(&a);
        let t = if within(w, 1.) && within(s, 2.) {
            s
        } else {
            match self.shape {
                StairShape::Straight if within(w, 1.) && within(s, 4.) => s,
                StairShape::L if (2.0..=3.).contains(&s) && within(w, 3.) => 2. + (w - 1.).max(0.),
                StairShape::U if within(s, 3.) && within(w, 2.) && (s >= 2. || w >= 1.) => {
                    2. + (2. - s).max(0.)
                }
                _ => return None,
            }
        };
        Some((t * RISERS as f32 / 4.).ceil() / RISERS as f32)
    }
    pub(super) fn clear_passage(
        &self,
        walls: &std::collections::BTreeMap<WallEdge, WallKind>,
    ) -> bool {
        let path = self.cells();
        let [entry, exit] = self.accesses();
        let mut prev = entry;
        for next in path.into_iter().chain([exit]) {
            let e = if prev.0 == next.0 {
                WallEdge::north(prev.0, prev.1.max(next.1))
            } else {
                WallEdge::west(prev.0.max(next.0), prev.1)
            };
            if walls.contains_key(&e) {
                return false;
            }
            prev = next;
        }
        !path.iter().any(|&c| {
            [
                self.up,
                self.aside,
                self.up.turn().turn(),
                self.aside.turn().turn(),
            ]
            .iter()
            .any(|&d| walls.get(&edge(c, d)).is_some_and(|w| w.is_passable()))
        })
    }

    /// Guard the shaft, leaving an entrance only where another run exists.
    /// The common edge of the two parallel runs in a U is a divider.
    pub fn guards(&self, below: bool, above: bool, mut emit: impl FnMut(WallEdge, bool)) {
        let path = self.cells();
        let [foot, head] = self.accesses();
        for (i, &c) in path.iter().enumerate() {
            for d in [Facing::North, Facing::East, Facing::South, Facing::West] {
                let (dx, dz) = d.step();
                let n = (c.0 + dx, c.1 + dz);
                let divider = if let Some(j) = path.iter().position(|&p| p == n) {
                    if j <= i + 1 {
                        continue;
                    }
                    true
                } else {
                    false
                };
                if (above && i == 0 && n == foot) || (below && i + 1 == path.len() && n == head) {
                    continue;
                }
                emit(edge(c, d), divider);
            }
        }
    }
    pub(crate) fn blockers(&self, bp: &Blueprint) -> impl Iterator<Item = WalkRect> {
        let wall = self.shape == StairShape::Wall;
        self.cells()
            .into_iter()
            .take(if wall { 1 } else { 6 })
            .map(move |(x, z)| {
                if wall {
                    return self.body(bp);
                }
                let c = bp.cell_center(x, z);
                WalkRect {
                    min: GroundPoint {
                        x: c.x - 5,
                        z: c.z - 5,
                    },
                    max: GroundPoint {
                        x: c.x + 5,
                        z: c.z + 5,
                    },
                }
            })
    }
    pub(super) fn manual_rails(&self, bp: &Blueprint, below: bool, above: bool) -> Vec<WalkRect> {
        let mut out = Vec::new();
        self.guards(below, above, |e, _| {
            if below && bp.gap_at(e) {
                return;
            }
            let x = bp.origin.x + i32::from(e.x) * 10;
            let z = bp.origin.z + i32::from(e.z) * 10;
            let (dx, dz) = if e.axis == WallAxis::Horizontal {
                (10, 0)
            } else {
                (0, 10)
            };
            out.push(WalkRect {
                min: GroundPoint { x: x - 1, z: z - 1 },
                max: GroundPoint {
                    x: x + dx + 1,
                    z: z + dz + 1,
                },
            });
        });
        out
    }
}
