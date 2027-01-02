//! Upper rooms share unchanged plans across history snapshots. Every
//! landing must connect its incoming and outgoing runs.
#[cfg(test)]
mod tests;
use super::*;
use crate::{BlueprintError as Error, MAX_GRID, blueprint::map_entries};
use std::{collections::BTreeMap, sync::Arc};

pub const MAX_FLOORS: u8 = 4;
type Cell = (i8, i8);
type Rooms = BTreeMap<Cell, RoomKind>;
type Walls = BTreeMap<WallEdge, WallKind>;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreyPlan {
    #[serde(with = "map_entries")]
    pub cells: Rooms,
    #[serde(with = "map_entries")]
    pub walls: Walls,
    pub fixtures: Vec<Fixture>,
    #[serde(default)]
    pub on_posts: bool,
    #[serde(
        default,
        with = "map_entries",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub(crate) posts: BTreeMap<Cell, bool>,
    #[serde(
        default,
        with = "map_entries",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub(crate) guards: BTreeMap<WallEdge, bool>,
}
impl From<Blueprint> for StoreyPlan {
    fn from(bp: Blueprint) -> Self {
        Self {
            cells: bp.cells,
            walls: bp.walls,
            fixtures: bp.fixtures,
            on_posts: false,
            posts: BTreeMap::new(),
            guards: BTreeMap::new(),
        }
    }
}

impl Flight {
    pub fn reserved(&self, c: Cell) -> bool {
        self.cells().contains(&c) || self.accesses().contains(&c)
    }
    fn clear(&self, cells: &Rooms, walls: &Walls, fixtures: &[Fixture], ground: bool) -> bool {
        self.clear_pair(cells, walls, fixtures, ground, None, None)
    }
    fn fits(&self, cells: &Rooms, walls: &Walls, fixtures: &[Fixture], ground: bool) -> bool {
        let steps = self.cells();
        let [foot, head] = self.accesses();
        let inside = |p: &Cell| cells.get(p).is_some_and(|r| r.is_indoor());
        if !steps.iter().all(inside)
            || !inside(&foot)
            || !inside(&head)
            || fixtures
                .iter()
                .any(|f| !f.kind.is_exterior() && self.reserved(f.cell))
        {
            return false;
        }
        let side = |c: Cell, d: Facing| match d {
            Facing::North => WallEdge::north(c.0, c.1),
            Facing::South => WallEdge::south(c.0, c.1),
            Facing::West => WallEdge::west(c.0, c.1),
            Facing::East => WallEdge::east(c.0, c.1),
        };
        let back = self.aside.turn().turn();
        if self.shape != StairShape::Wall {
            if !self.clear_passage(walls) {
                return false;
            }
        } else if steps[..3]
            .iter()
            .any(|&c| walls.contains_key(&side(c, self.up)))
            || walls.contains_key(&side(steps[0], self.aside))
            || (!ground && walls.contains_key(&side(steps[3], self.aside)))
            || steps.iter().any(|&c| {
                (ground && !walls.contains_key(&side(c, back)))
                    || [self.up, self.up.turn().turn(), self.aside, back]
                        .iter()
                        .any(|&d| walls.get(&side(c, d)).is_some_and(|w| w.is_passable()))
            })
        {
            return false;
        }
        true
    }

    fn clear_pair(
        &self,
        cells: &Rooms,
        walls: &Walls,
        fixtures: &[Fixture],
        ground: bool,
        other: Option<Flight>,
        level: Option<&StoreyPlan>,
    ) -> bool {
        if !self.fits(cells, walls, fixtures, ground) {
            return false;
        }
        let steps = self.cells();
        let [foot, head] = self.accesses();
        let second = other.map(|f| f.cells());
        if let Some(f) = other
            && (!f.fits(cells, walls, fixtures, false)
                || steps.iter().any(|&p| f.reserved(p))
                || f.cells().iter().any(|&p| self.reserved(p)))
        {
            return false;
        }
        // Every room must be reachable around the stairwell without using
        // the open shaft as a corridor. Arrays are bounded by the editor.
        const N: usize = MAX_GRID as usize;
        let mut seen = [0u32; N];
        let mut q = [(0, 0); N * N];
        q[0] = if ground { foot } else { head };
        let side = path::edge;
        seen[q[0].1 as usize] |= 1 << q[0].0;
        let (mut first, mut tail) = (0, 1);
        while first < tail {
            let p = q[first];
            first += 1;
            for d in [Facing::North, Facing::East, Facing::South, Facing::West] {
                let (dx, dz) = d.step();
                let c = (p.0 + dx, p.1 + dz);
                if !cells.get(&c).is_some_and(|r| !ground || r.is_indoor())
                    || steps.contains(&c)
                    || second.as_ref().is_some_and(|s| s.contains(&c))
                    || level.is_some_and(|l| l.guards.get(&side(p, d)) == Some(&true))
                    || seen[c.1 as usize] & (1 << c.0) != 0
                    || walls.get(&side(p, d)).is_some_and(|k| !k.is_passable())
                {
                    continue;
                }
                seen[c.1 as usize] |= 1 << c.0;
                q[tail] = c;
                tail += 1;
            }
        }
        tail + steps.len() + second.map_or(0, |s| s.len())
            == cells.values().filter(|r| !ground || r.is_indoor()).count()
    }
}

impl Blueprint {
    /// View only the requested floor. Other floors are never recursively cloned.
    pub(super) fn view_of(&self, plan: &Arc<StoreyPlan>, k: u8) -> Self {
        let mut bp = Self::blank(self.origin, self.era, self.culture, self.seed);
        bp.origin = self.origin;
        bp.id = self.id;
        bp.width = self.width;
        bp.depth = self.depth;
        bp.bearing = self.bearing;
        bp.frontage = self.frontage.clone();
        bp.purpose = self.purpose;
        bp.roof = self.roof;
        bp.floors = self.floors;
        bp.stair = self.flight_from(k - 1);
        bp.view = Some((plan.clone(), self.flight_from(k)));
        bp.cells = plan.cells.clone();
        bp.walls = plan.walls.clone();
        bp.fixtures = plan.fixtures.clone();
        bp
    }

    pub fn level_cells(&self, k: u8) -> &Rooms {
        if k > 0
            && let Some(up) = self.upper.get(usize::from(k - 1))
        {
            return &up.cells;
        }
        &self.cells
    }

    /// Materialize legacy generated storeys only when a player edits them.
    pub fn independent_levels(&mut self) -> Result<(), Error> {
        if self.floors > MAX_FLOORS {
            return Err(Error::TooManyFloors);
        }
        if self.floors > 1 && self.upper.is_empty() {
            let f = self.flight().ok_or(Error::BlockedStairs)?;
            let plans = (1..self.floors)
                .map(|k| Arc::new(self.storey(k).into()))
                .collect();
            self.upper = plans;
            self.stair = Some(f);
        }
        Ok(())
    }

    /// Start with an empty hall over the indoor part below. Nothing
    /// already placed is silently removed to make space for stairs.
    pub fn add_storey(&mut self) -> Result<(), Error> {
        self.add_with(None)
    }

    /// Place the shaft on all levels atomically. On a single-storey
    /// house this also creates the first upper hall.
    pub fn place_stair(&mut self, flight: Flight) -> Result<(), Error> {
        if !self.in_canvas(flight.cell.0, flight.cell.1)
            || (flight.aside != flight.up.turn() && flight.aside.turn() != flight.up)
        {
            return Err(Error::BlockedStairs);
        }
        if self.floors == 1 {
            return self.add_with(Some(flight));
        }
        self.independent_levels()?;
        let old = self.stair.replace(flight);
        let overrides = std::mem::take(&mut self.additional_stairs);
        let old_plans = self.trim_openings();
        if let Err(e) = self.validate_storeys() {
            if let Some(levels) = old_plans {
                self.upper = levels;
            }
            self.stair = old;
            self.additional_stairs = overrides;
            return Err(e);
        }
        Ok(())
    }

    fn add_with(&mut self, manual: Option<Flight>) -> Result<(), Error> {
        if self.floors >= MAX_FLOORS {
            return Err(Error::TooManyFloors);
        }
        if self.purpose.sacred()
            || self.era == chronicles_mind::era::Era::Paleolithic
            || style_for(self.era, self.culture).resolve_roof(self.roof)
                == crate::RoofProfile::DomedYurt
        {
            return Err(Error::BlockedStairs);
        }
        self.validate()?;
        self.independent_levels()?;
        let previous = self.floors.checked_sub(2).and_then(|k| self.flight_from(k));
        let stair = if let Some(f) = manual.or(previous) {
            if self.floors == 1 && !f.clear(&self.cells, &self.walls, &self.fixtures, true) {
                return Err(Error::BlockedStairs);
            }
            f
        } else {
            let base = self.local_plan();
            base.flights()
                .into_iter()
                .find(|f| {
                    f.clear(&base.cells, &base.walls, &base.fixtures, true)
                        && base.in_the_way(f).is_empty()
                })
                .ok_or(Error::BlockedStairs)?
        };
        let mut next = Self::blank(self.origin, self.era, self.culture, self.seed);
        for (&(x, z), room) in self.level_cells(self.floors - 1) {
            if room.is_indoor() {
                next.paint_cell(x, z, RoomKind::Hall);
            }
        }
        for (edge, kind) in &mut next.walls {
            if !edge.neighbors().iter().any(|c| stair.cells().contains(c))
                && (i16::from(edge.x) + i16::from(edge.z)) % 2 == 0
            {
                *kind = WallKind::Window;
            }
        }
        if !stair.clear(&next.cells, &next.walls, &next.fixtures, false) {
            return Err(Error::BlockedStairs);
        }
        if self.floors == 1 {
            self.stair = Some(stair);
        } else if self.stair != Some(stair) {
            self.additional_stairs[usize::from(self.floors - 2)] = Some(stair);
        }
        self.upper.push(Arc::new(next.into()));
        self.floors += 1;
        self.trim_openings();
        Ok(())
    }

    pub fn remove_top(&mut self) -> Result<(), Error> {
        if self.floors <= 1 {
            return Err(Error::TooManyFloors);
        }
        self.independent_levels()?;
        self.upper.pop();
        self.floors -= 1;
        if self.floors > 1 {
            self.additional_stairs[usize::from(self.floors - 2)] = None;
        }
        if self.floors == 1 {
            self.stair = None;
        }
        Ok(())
    }

    /// Allow unfinished partitions while editing. Final checks run at stake time.
    pub fn replace_storey(&mut self, k: u8, plan: Self) -> Result<(), Error> {
        if k == 0 || k >= self.floors {
            return Err(Error::GridOutOfBounds);
        }
        self.independent_levels()?;
        let well = self.well_at(k);
        let slot = self
            .upper
            .get_mut(usize::from(k - 1))
            .ok_or(Error::GridOutOfBounds)?;
        let mut next = StoreyPlan::from(plan);
        next.on_posts = slot.on_posts;
        next.copy_fittings(slot, well);
        *slot = Arc::new(next);
        Ok(())
    }

    /// Authorize support columns explicitly for an extended plan.
    pub fn project_storey(&mut self, k: u8, plan: Self) -> Result<(), Error> {
        self.replace_storey(k, plan)?;
        Arc::make_mut(&mut self.upper[usize::from(k - 1)]).on_posts = true;
        Ok(())
    }

    pub(crate) fn validate_storeys(&self) -> Result<(), Error> {
        if !(1..=MAX_FLOORS).contains(&self.floors) {
            return Err(Error::TooManyFloors);
        }
        for (i, override_run) in self.additional_stairs.iter().enumerate() {
            if let Some(f) = override_run
                && (i + 2 >= usize::from(self.floors)
                    || self.upper.is_empty()
                    || !self.in_canvas(f.cell.0, f.cell.1)
                    || (f.aside != f.up.turn() && f.aside.turn() != f.up))
            {
                return Err(Error::BlockedStairs);
            }
        }
        if self.upper.is_empty() && self.stair.is_none() {
            return Ok(());
        }
        if self.upper.len() + 1 != usize::from(self.floors) || self.floors == 1 {
            return Err(Error::TooManyFloors);
        }
        let f = self.stair.ok_or(Error::BlockedStairs)?;
        if !self.in_canvas(f.cell.0, f.cell.1)
            || (f.aside != f.up.turn() && f.aside.turn() != f.up)
            || self.purpose.sacred()
            || self.era == chronicles_mind::era::Era::Paleolithic
            || style_for(self.era, self.culture).resolve_roof(self.roof)
                == crate::RoofProfile::DomedYurt
            || !f.clear(&self.cells, &self.walls, &self.fixtures, true)
        {
            return Err(Error::BlockedStairs);
        }
        let mut below = &self.cells;
        for (i, level) in self.upper.iter().enumerate() {
            let f = self.flight_from(i as u8).ok_or(Error::BlockedStairs)?;
            let outgoing = self.flight_from(i as u8 + 1).filter(|next| *next != f);
            let cells = &level.cells;
            if cells.iter().any(|(&(x, z), _)| {
                !self.in_canvas(x, z) || (!level.on_posts && !below.contains_key(&(x, z)))
            }) {
                return Err(Error::UnsupportedFloor);
            }
            for (&e, w) in &level.walls {
                if !(0..=MAX_GRID).contains(&e.x) || !(0..=MAX_GRID).contains(&e.z) {
                    return Err(Error::GridOutOfBounds);
                }
                let [a, b] = e.neighbors().map(|c| cells.contains_key(&c));
                if !a && !b {
                    return Err(Error::GridOutOfBounds);
                }
                if a != b && w.is_passable() {
                    return Err(Error::UpperExit);
                }
            }
            for &(x, z) in cells.keys() {
                for e in [
                    WallEdge::north(x, z),
                    WallEdge::east(x, z),
                    WallEdge::south(x, z),
                    WallEdge::west(x, z),
                ] {
                    if cells[&(x, z)].is_indoor()
                        && !level.walls.contains_key(&e)
                        && e.neighbors()
                            .iter()
                            .any(|c| !cells.get(c).is_some_and(|r| r.is_indoor()))
                    {
                        return Err(Error::UpperExit);
                    }
                }
            }
            if level.fixtures.iter().any(|item| {
                !cells.get(&item.cell).is_some_and(|r| {
                    if r.is_indoor() {
                        !item.kind.is_exterior()
                    } else {
                        matches!(
                            item.kind,
                            FixtureKind::Planter
                                | FixtureKind::Bench
                                | FixtureKind::Lantern
                                | FixtureKind::Chair
                                | FixtureKind::Table
                                | FixtureKind::Lamp
                        )
                    }
                })
            }) {
                return Err(Error::UnsupportedFloor);
            }
            if !level.fittings_valid(self.well_at(i as u8 + 1)) {
                return Err(Error::UnsupportedDeck);
            }
            if !f.clear_pair(
                cells,
                &level.walls,
                &level.fixtures,
                false,
                outgoing,
                Some(level),
            ) {
                if level.guards.values().any(|&on| on)
                    || cells.values().any(|r| !r.is_indoor())
                        && !level.walls.iter().any(|(e, w)| {
                            let [a, b] = e
                                .neighbors()
                                .map(|c| cells.get(&c).is_some_and(|r| r.is_indoor()));
                            w.is_passable() && a != b
                        })
                {
                    return Err(Error::UnreachableDeck);
                }
                return Err(if outgoing.is_some() {
                    Error::StairConflict
                } else {
                    Error::BlockedStairs
                });
            }
            below = cells;
        }
        // Validate support after every footprint has passed bounds checks.
        if (1..self.floors).any(|k| !self.supported(k)) {
            return Err(Error::UnsupportedDeck);
        }
        Ok(())
    }
}
