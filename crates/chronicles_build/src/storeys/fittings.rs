//! Per-floor access and sparse manual overrides. All coordinates stay
//! local to the house even when the street curves or the house turns.
use super::*;
use crate::{BlueprintError as Error, MAX_GRID};
use std::sync::Arc;
type Cell = (i8, i8);

impl Blueprint {
    /// The run from zero-based level k to level k+1.
    pub fn flight_from(&self, k: u8) -> Option<Flight> {
        if k >= self.floors.saturating_sub(1) {
            return None;
        }
        if k > 0
            && let Some(f) = *self.additional_stairs.get(usize::from(k - 1))?
        {
            return Some(f);
        }
        self.flight()
    }

    pub fn flights_on(&self, k: u8) -> impl Iterator<Item = Flight> {
        let down = k.checked_sub(1).and_then(|k| self.flight_from(k));
        let up = self.flight_from(k);
        [down, up.filter(|f| Some(*f) != down)]
            .into_iter()
            .flatten()
    }

    pub(crate) fn stair_reserved(&self, c: Cell) -> bool {
        self.stair.is_some_and(|f| f.reserved(c))
            || self
                .view
                .as_ref()
                .and_then(|v| v.1)
                .is_some_and(|f| f.reserved(c))
    }

    /// Changing the first run must not move the runs that inherited it.
    pub fn place_stair_from(&mut self, k: u8, flight: Flight) -> Result<(), Error> {
        if k == 0 && self.floors == 1 {
            return self.place_stair(flight);
        }
        if k >= self.floors.saturating_sub(1) || self.floors > MAX_FLOORS {
            return Err(Error::BlockedStairs);
        }
        if self.upper.is_empty() {
            let mut next = self.clone();
            next.independent_levels()?;
            next.place_stair_from(k, flight)?;
            *self = next;
            return Ok(());
        }
        let before = (self.stair, self.additional_stairs);
        if k == 0 {
            for old in self
                .additional_stairs
                .iter_mut()
                .take(usize::from(self.floors - 2))
            {
                *old = old.or(self.stair).filter(|f| *f != flight);
            }
            self.stair = Some(flight);
        } else {
            self.additional_stairs[usize::from(k - 1)] =
                Some(flight).filter(|f| Some(*f) != self.stair);
        }
        // Restore the default guard where moving a flight erased its opening.
        let old_plans = self.trim_openings();
        if let Err(err) = self.validate_storeys() {
            if let Some(levels) = old_plans {
                self.upper = levels;
            }
            (self.stair, self.additional_stairs) = before;
            return Err(err);
        }
        Ok(())
    }

    pub(super) fn trim_openings(&mut self) -> Option<Vec<Arc<StoreyPlan>>> {
        let mut saved = None;
        for i in 0..self.upper.len() {
            let well = self.well_at(i as u8 + 1);
            let old = &self.upper[i];
            if old
                .guards
                .iter()
                .all(|(&e, &on)| old.guard_site(e, well) == Some(!on))
            {
                continue;
            }
            saved.get_or_insert_with(|| self.upper.clone());
            let new = Arc::make_mut(&mut self.upper[i]);
            let mut guards = std::mem::take(&mut new.guards);
            guards.retain(|&e, on| new.guard_site(e, well) == Some(!*on));
            new.guards = guards;
        }
        saved
    }

    /// An indoor wall immediately below replaces a post. The full height
    /// down to the next bearing is only needed when emitting the column.
    fn post_site(&self, k: u8, p: Cell) -> Option<bool> {
        let level = self.upper.get(usize::from(k.checked_sub(1)?))?;
        let auto = level.post_default(p)?;
        let (x, z) = p;
        let around = [p, (x - 1, z), (x, z - 1), (x - 1, z - 1)];
        let below = self.level_cells(k - 1);
        let wall = around
            .iter()
            .any(|c| below.get(c).is_some_and(|r| r.is_indoor()));
        (!wall).then_some(auto)
    }

    pub fn flip_post(&mut self, k: u8, p: Cell) -> Result<(), Error> {
        let auto = self.post_site(k, p).ok_or(Error::UnsupportedFloor)?;
        let i = usize::from(k - 1);
        let slot = self.upper.get_mut(i).ok_or(Error::UnsupportedFloor)?;
        let plan = Arc::make_mut(slot);
        let old = plan.posts.remove(&p);
        if old.is_none() {
            plan.posts.insert(p, !auto);
        }
        // Allow relocation by placing the replacement first. Every
        // projecting bay must still be within a span of a bearing.
        if !self.supported(k) {
            let plan = Arc::make_mut(&mut self.upper[i]);
            plan.posts.remove(&p);
            if let Some(on) = old {
                plan.posts.insert(p, on);
            }
            return Err(Error::UnsupportedDeck);
        }
        Ok(())
    }

    pub(super) fn supported(&self, k: u8) -> bool {
        let Some(level) = self.upper.get(usize::from(k - 1)) else {
            return false;
        };
        // Inspect only the neighbours of removed posts, without generating
        // all the columns in the building for every floor being checked.
        level.posts.iter().all(|(&(x, z), &on)| {
            on || self.post_site(k, (x, z)).is_none()
                || [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .any(|(dx, dz)| {
                        let n = (x + dx, z + dz);
                        let Some(auto) = self.post_site(k, n) else {
                            return false;
                        };
                        if !level.posts.get(&n).copied().unwrap_or(auto) {
                            return false;
                        }
                        let (a, b) = (x.min(n.0), z.min(n.1));
                        let edge = if dx == 0 {
                            WallEdge::west(a, b)
                        } else {
                            WallEdge::north(a, b)
                        };
                        edge.neighbors().iter().any(|c| level.cells.contains_key(c))
                    })
        })
    }

    pub(super) fn well_at(&self, k: u8) -> Option<(Flight, bool)> {
        let arrival = self.flight_from(k.checked_sub(1)?)?;
        Some((arrival, self.flight_from(k) == Some(arrival)))
    }

    /// Local edges deliberately left open. Used once when compiling walking data.
    pub fn gaps_on(&self, k: u8) -> impl Iterator<Item = WallEdge> + '_ {
        self.upper
            .get(usize::from(k.wrapping_sub(1)))
            .into_iter()
            .flat_map(|s| {
                s.guards
                    .iter()
                    .filter_map(|(&edge, &on)| (!on).then_some(edge))
            })
    }
    pub fn open_well(&self, f: &Flight, continues: bool) -> bool {
        if self.view.as_ref().is_none_or(|(s, _)| s.guards.is_empty()) {
            return false;
        }
        let mut gap = false;
        f.guards(true, continues, |edge, divider| {
            gap |= !divider && self.gap_at(edge)
        });
        gap
    }
    pub fn gap_at(&self, e: WallEdge) -> bool {
        self.view
            .as_ref()
            .is_some_and(|(s, _)| s.guards.get(&e) == Some(&false))
    }

    /// A drag paints a consistent state across mixed automatic and manual edges.
    pub fn flip_guards(
        &mut self,
        k: u8,
        edges: impl IntoIterator<Item = WallEdge, IntoIter: Clone>,
    ) -> Result<(), Error> {
        let well = self.well_at(k);
        let edges = edges.into_iter();
        let Some(first) = edges.clone().next() else {
            return Err(Error::UpperExit);
        };
        let slot = self
            .upper
            .get_mut(usize::from(k.checked_sub(1).ok_or(Error::UpperExit)?))
            .ok_or(Error::UpperExit)?;
        if !edges.clone().all(|e| slot.guard_site(e, well).is_some()) {
            return Err(Error::UpperExit);
        }
        let on = !slot
            .guards
            .get(&first)
            .copied()
            .unwrap_or_else(|| slot.guard_site(first, well) == Some(true));
        let plan = Arc::make_mut(slot);
        for edge in edges {
            if plan.guard_site(edge, well) == Some(on) {
                plan.guards.remove(&edge);
            } else {
                plan.guards.insert(edge, on);
            }
        }
        Ok(())
    }

    pub fn reset_fittings(&mut self, k: u8) -> Result<(), Error> {
        let slot = self
            .upper
            .get_mut(usize::from(k.checked_sub(1).ok_or(Error::UpperExit)?))
            .ok_or(Error::UpperExit)?;
        let plan = Arc::make_mut(slot);
        plan.guards.clear();
        plan.posts.clear();
        Ok(())
    }
}

fn corner((x, z): Cell) -> bool {
    (0..=MAX_GRID).contains(&x) && (0..=MAX_GRID).contains(&z)
}
pub(super) fn auto_post(mask: u8, x: usize, z: usize) -> bool {
    match mask {
        3 | 12 => x % 2 == 0,
        5 | 10 => z % 2 == 0,
        15 => x % 2 == 0 && z % 2 == 0,
        _ => true,
    }
}
impl StoreyPlan {
    fn guard_site(&self, e: WallEdge, well: Option<(Flight, bool)>) -> Option<bool> {
        if !corner((e.x, e.z)) || self.walls.contains_key(&e) {
            return None;
        }
        let [a, b] = e.neighbors().map(|c| self.cells.get(&c));
        match (a, b) {
            (Some(RoomKind::Porch), None) | (None, Some(RoomKind::Porch)) => Some(true),
            (Some(RoomKind::Porch), Some(RoomKind::Porch)) => Some(false),
            (Some(a), Some(b)) if a.is_indoor() && b.is_indoor() => {
                let (f, continues) = well?;
                let mut found = false;
                f.guards(true, continues, |edge, divider| {
                    found |= edge == e && !divider
                });
                found.then_some(true)
            }
            _ => None,
        }
    }
    fn post_default(&self, (x, z): Cell) -> Option<bool> {
        if !corner((x, z)) {
            return None;
        }
        let around = [(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)];
        let mask = around.iter().enumerate().fold(0u8, |mask, (i, c)| {
            mask | (u8::from(self.cells.contains_key(c)) << i)
        });
        (mask != 0).then(|| auto_post(mask, x as usize, z as usize))
    }
    pub(super) fn fittings_valid(&self, well: Option<(Flight, bool)>) -> bool {
        self.posts
            .iter()
            .all(|(&p, &on)| self.post_default(p) == Some(!on))
            && self
                .guards
                .iter()
                .all(|(&e, &v)| self.guard_site(e, well) == Some(!v))
    }
    pub(super) fn copy_fittings(&mut self, old: &Self, well: Option<(Flight, bool)>) {
        for (&p, &on) in &old.posts {
            if self.post_default(p) == Some(!on) {
                self.posts.insert(p, on);
            }
        }
        for (&e, &on) in &old.guards {
            if self.guard_site(e, well) == Some(!on) {
                self.guards.insert(e, on);
            }
        }
    }
}
