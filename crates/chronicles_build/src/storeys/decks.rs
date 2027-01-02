//! Upper balconies use the existing open porch material. Their columns
//! are derived from the plan so moving or undoing a wing cannot leave
//! orphaned posts. Coordinates are in the house's unturned frame.
use super::*;
use crate::MAX_GRID;
const SIDE: usize = MAX_GRID as usize;
type Corner = (i8, i8);

impl Blueprint {
    /// Keep ground bays first so their order in older damage records stays stable.
    pub fn projected_cells(&self) -> impl Iterator<Item = &(i8, i8)> {
        let mut seen = [0u32; SIDE];
        self.cells
            .keys()
            .chain(self.upper.iter().flat_map(|s| s.cells.keys()))
            .filter(move |&&(x, z)| {
                if self.upper.is_empty() {
                    return true;
                }
                if !(0..MAX_GRID).contains(&x) || !(0..MAX_GRID).contains(&z) {
                    return false;
                }
                let row = &mut seen[z as usize];
                let bit = 1 << x;
                let new = *row & bit == 0;
                *row |= bit;
                new
            })
    }

    /// An upper storey viewed in isolation has no further plans attached.
    pub fn upper_view(&self) -> bool {
        self.floors > 1 && self.stair.is_some() && self.upper.is_empty()
    }

    /// Restore access only on decks affected by a footprint edit. A
    /// deliberate door or wall edit stays under the player's control.
    pub fn connect_decks(&mut self, from: Corner, to: Corner) {
        if !self.upper_view() {
            return;
        }
        let xs = from.0.min(to.0)..=from.0.max(to.0);
        let zs = from.1.min(to.1)..=from.1.max(to.1);
        let touched = |(x, z)| xs.contains(&x) && zs.contains(&z);
        let mut seen = [0u32; SIDE];
        let mut queue = [(0i8, 0i8); SIDE * SIDE];
        let mut blocked = [0u32; SIDE];
        for item in &self.fixtures {
            let (x, z) = item.cell;
            if self.in_canvas(x, z) {
                blocked[z as usize] |= 1 << x;
            }
        }
        let runs = [self.stair, self.view.as_ref().and_then(|v| v.1)];
        let free = |(x, z): Corner| {
            blocked[z as usize] & (1 << x) == 0
                && !runs.iter().flatten().any(|f| f.reserved((x, z)))
        };
        for (&start, &room) in &self.cells {
            if room != RoomKind::Porch || seen[start.1 as usize] & (1 << start.0) != 0 {
                continue;
            }
            let mut entry = None;
            let mut connected = false;
            let mut changed = false;
            queue[0] = start;
            seen[start.1 as usize] |= 1 << start.0;
            let (mut first, mut tail) = (0, 1);
            while first < tail {
                let p = queue[first];
                first += 1;
                changed |= touched(p);
                for dir in [Facing::North, Facing::East, Facing::South, Facing::West] {
                    let (dx, dz) = dir.step();
                    let next = (p.0 + dx, p.1 + dz);
                    changed |= touched(next);
                    let Some(room) = self.cells.get(&next) else {
                        continue;
                    };
                    let e = path::edge(p, dir);
                    let wall = self.walls.get(&e);
                    let open = wall.is_some_and(|w| w.is_passable());
                    if room.is_indoor() {
                        connected |= open;
                        if !connected && entry.is_none() && free(p) && free(next) {
                            entry = Some(e);
                        }
                    } else if (open || wall.is_none()) && seen[next.1 as usize] & (1 << next.0) == 0
                    {
                        queue[tail] = next;
                        tail += 1;
                        seen[next.1 as usize] |= 1 << next.0;
                    }
                }
            }
            if changed
                && !connected
                && let Some(e) = entry
            {
                self.walls.insert(e, WallKind::Doorway);
            }
        }
    }

    /// Emit each free-standing post once, at corners and every second bay
    /// along long spans. A wall below already bears the load at its edge.
    /// The span starts on the ground (0), or on a lower terrace.
    pub fn columns(&self, mut emit: impl FnMut(Corner, u8, u8)) {
        if !self.upper.iter().any(|s| s.on_posts || !s.posts.is_empty()) {
            return;
        }
        let mut under = [[0u8; SIDE + 1]; SIDE + 1];

        for k in 0..self.floors.min(MAX_FLOORS).min(self.upper.len() as u8 + 1) {
            let mut corners = [[0u8; SIDE + 1]; SIDE + 1];
            let mut walls = [0u32; SIDE + 1];
            for (&(x, z), kind) in self.level_cells(k) {
                if !(0..MAX_GRID).contains(&x) || !(0..MAX_GRID).contains(&z) {
                    continue;
                }
                let (x, z) = (x as usize, z as usize);
                for (i, j, bit) in [(x, z, 1), (x + 1, z, 2), (x, z + 1, 4), (x + 1, z + 1, 8)] {
                    corners[j][i] |= bit;
                    if kind.is_indoor() {
                        walls[j] |= 1 << i;
                    }
                }
            }
            for (z, row) in corners.iter().enumerate() {
                for (x, &mask) in row.iter().enumerate() {
                    if mask == 0 {
                        continue;
                    }
                    let base = under[z][x];

                    let take = k > 0
                        && self.upper[usize::from(k - 1)]
                            .posts
                            .get(&(x as i8, z as i8))
                            .copied()
                            .unwrap_or_else(|| fittings::auto_post(mask, x, z));
                    if k > base && take {
                        emit((x as i8, z as i8), base, k);
                    }
                    under[z][x] = if walls[z] & (1 << x) != 0 { k + 1 } else { k };
                }
            }
        }
    }

    pub(crate) fn column_obstacles(&self, level: u8, out: &mut Vec<WalkRect>) {
        self.columns(|(x, z), low, high| {
            if level < low || level >= high {
                return;
            }
            let (x, z) = (
                self.origin.x + i32::from(x) * 10,
                self.origin.z + i32::from(z) * 10,
            );
            out.push(WalkRect {
                min: GroundPoint { x: x - 2, z: z - 2 },
                max: GroundPoint { x: x + 2, z: z + 2 },
            });
        });
    }
}
