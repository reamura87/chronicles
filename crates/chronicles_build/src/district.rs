//! Survey in world metres. Houses become ordinary, editable blueprints.
//! Only the uses of open ground remain in the village ledger.
use super::*;
mod parcels;
mod rooms;
use chronicles_mind::{culture::CultureKey, era::Era};
use parcels::{Frame, Plot};
use std::collections::BTreeSet;

pub type Cell = (i32, i32);
/// Existing blueprint site limit, expressed in millimetres for integer
/// comparisons when selecting the footprint on sloping ground.
pub const MAX_RELIEF_MM: i32 = 1600;
pub const YARD_RADIUS: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Land {
    Road,
    Wall,
    Gate,
    ClosedGate,
    Field,
    Pen(Cell),
    // Draft only. None of these may survive in the open-ground ledger.
    House,
    Store,
    Clear,
}

impl Land {
    pub fn street(self) -> bool {
        matches!(self, Self::Road | Self::Gate)
    }
    pub fn gate(self) -> bool {
        matches!(self, Self::Gate | Self::ClosedGate)
    }
    pub fn solid(self) -> bool {
        matches!(self, Self::Wall | Self::ClosedGate)
    }
    pub fn barrier(self) -> bool {
        self == Self::Wall || self.gate()
    }
}

pub fn yard((x, z): Cell) -> impl Iterator<Item = Cell> {
    let r = YARD_RADIUS;
    (x - r..=x + r).flat_map(move |i| (z - r..=z + r).map(move |j| (i, j)))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct District(#[serde(with = "crate::blueprint::map_entries")] BTreeMap<Cell, Land>);

impl District {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn at(&self, cell: Cell) -> Option<Land> {
        self.0.get(&cell).copied()
    }
    pub fn cells(&self) -> impl Iterator<Item = (Cell, Land)> + '_ {
        self.0.iter().map(|(&k, &v)| (k, v))
    }
    pub fn near(&self, (x, z): Cell, r: i32) -> impl Iterator<Item = (Cell, Land)> + '_ {
        self.0
            .range((x - r, i32::MIN)..=(x + r, i32::MAX))
            .filter(move |((_, j), _)| j.abs_diff(z) <= r as u32)
            .map(|(&p, &use_)| (p, use_))
    }
    pub fn conflicts(&self, bp: &Blueprint) -> bool {
        if bp.shaped() || !bp.upper.is_empty() {
            return !self.is_empty() && bp.tiles().any(|p| self.at(p).is_some());
        }
        !self.is_empty()
            && bp.cells.keys().any(|&(x, z)| {
                let at = bp.cell_center(x, z);
                self.at((at.x.div_euclid(10), at.z.div_euclid(10)))
                    .is_some()
            })
    }
    /// Merge solid runs once when rebuilding navigation. A straight
    /// curtain wall then costs one obstacle check, regardless of its length.
    pub fn walls(&self) -> impl Iterator<Item = WalkRect> {
        let mut left: BTreeSet<_> = self
            .cells()
            .filter_map(|(cell, kind)| kind.solid().then_some(cell))
            .collect();
        std::iter::from_fn(move || {
            let (x, z) = left.pop_first()?;
            let mut end = x + 1;
            while left.remove(&(end, z)) {
                end += 1;
            }
            let mut bottom = z + 1;
            while (x..end).all(|i| left.contains(&(i, bottom))) {
                for i in x..end {
                    left.remove(&(i, bottom));
                }
                bottom += 1;
            }
            Some(WalkRect {
                min: GroundPoint {
                    x: x * 10,
                    z: z * 10,
                },
                max: GroundPoint {
                    x: end * 10,
                    z: bottom * 10,
                },
            })
        })
    }
    pub fn valid(&self) -> bool {
        self.cells().all(|(p, use_)| {
            let safe =
                |(x, z): Cell| x.unsigned_abs().max(z.unsigned_abs()) < (i32::MAX / 10 - 10) as u32;
            safe(p)
                && match use_ {
                    Land::Pen(c) => {
                        safe(c)
                            && yard(c).any(|q| q == p)
                            && yard(c).all(|q| self.at(q) == Some(use_))
                    }
                    Land::House | Land::Store | Land::Clear => false,
                    _ => true,
                }
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sketch {
    pub paint: BTreeMap<Cell, Land>,
    frames: BTreeMap<Cell, Frame>,
    /// Signed quarter-metre steps. Digging and filling share one soil supply.
    pub elevation: BTreeMap<Cell, i8>,
}

impl Sketch {
    pub fn empty(&self) -> bool {
        self.paint.is_empty() && self.elevation.is_empty()
    }

    /// Remember the survey frame with the paint, including in undo/redo.
    pub fn zone(&mut self, at: Cell, kind: Land, centre: Cell, degrees: i32) {
        self.put(at, kind);
        let bearing = Bearing::new(degrees);
        if matches!(kind, Land::House | Land::Store) && !bearing.straight() {
            self.frames.insert(
                at,
                Frame {
                    origin: GroundPoint {
                        x: centre.0 * 10,
                        z: centre.1 * 10,
                    },
                    bearing,
                },
            );
        }
    }

    pub fn put(&mut self, at: Cell, use_: Land) {
        self.frames.remove(&at);
        if let Some(Land::Pen(c)) = self.paint.get(&at).copied() {
            if use_ == Land::Pen(c) {
                return;
            }
            for q in yard(c) {
                self.paint.remove(&q);
            }
        }
        if use_ == Land::Clear {
            self.elevation.remove(&at);
        }
        self.paint.insert(at, use_);
    }

    /// Painting pens as a single stamp prevents half a yard surviving undo.
    pub fn pen(&mut self, center: Cell) {
        for p in yard(center) {
            self.put(p, Land::Pen(center));
        }
    }

    pub fn raise(&mut self, at: Cell, step: i8) {
        let h = self.elevation.entry(at).or_default();
        *h = h.saturating_add(step).clamp(-12, 12);
        if *h == 0 {
            self.elevation.remove(&at);
        }
    }

    pub fn compose(
        &self,
        current: &District,
        era: Era,
        culture: CultureKey,
        seed: u64,
    ) -> Result<Proposal, &'static str> {
        self.compose_on(current, era, culture, seed, |_| Some(0))
    }

    /// Measure each proposed house tile once. Water, existing streets and
    /// other unavailable land are excluded before cutting any new alleys.
    pub fn compose_on(
        &self,
        current: &District,
        era: Era,
        culture: CultureKey,
        seed: u64,
        mut level: impl FnMut(Cell) -> Option<i32>,
    ) -> Result<Proposal, &'static str> {
        use Land::*;
        let mut heights = BTreeMap::new();
        let mut unused = BTreeSet::new();
        let mut residential = false;
        if self
            .paint
            .keys()
            .any(|&(x, z)| x.unsigned_abs().max(z.unsigned_abs()) >= (i32::MAX / 10 - 10) as u32)
        {
            return Err("Di luar batas dunia");
        }
        let mut ground = current.clone();
        let mut sites = BTreeSet::new();
        for (&p, &kind) in &self.paint {
            if matches!(kind, House | Store) {
                residential = true;
                if current.at(p).is_some() {
                    unused.insert(p);
                    continue;
                }
                let Some(mm) = level(p) else {
                    unused.insert(p);
                    continue;
                };
                heights.insert(p, mm);
            }
            if let Some(Pen(c)) = current.at(p) {
                if kind == Clear {
                    for q in yard(c) {
                        ground.0.remove(&q);
                    }
                } else if kind != Pen(c) {
                    return Err("Hapus seluruh petak kandang dahulu");
                }
            }
            match kind {
                House | Store => {
                    sites.insert(p);
                    ground.0.remove(&p);
                }
                Clear => {
                    ground.0.remove(&p);
                }
                _ => {
                    ground.0.insert(p, kind);
                }
            }
        }
        let mut plots = Vec::new();
        while let Some(start) = sites.pop_first() {
            let use_ = self.paint[&start];
            let frame = self.frames.get(&start);
            let mut cells = vec![start];
            let mut i = 0;
            while i < cells.len() {
                let (x, z) = cells[i];
                i += 1;
                for p in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                    if self.paint.get(&p) == Some(&use_)
                        && self.frames.get(&p) == frame
                        && sites.remove(&p)
                    {
                        cells.push(p);
                    }
                }
            }
            if let Some(&frame) = frame {
                frame.fit(&cells, use_, &heights, &mut ground, &mut unused, &mut plots);
                continue;
            }
            let (x, z, w, h) = bounds(&cells);
            let max = i32::from(MAX_GRID);
            if w <= max && h <= max {
                let fit = terrace(x, z, w, h, |p| {
                    if !cells.contains(&p) {
                        return None;
                    }
                    let y = heights[&p];
                    Some((y, y))
                });
                unused.extend(cells.into_iter().filter(|p| !fit.contains(p)));
                if !fit.is_empty() {
                    plots.push(Plot::plain(fit, use_));
                }
            } else {
                // Cut two-metre alleys through the painted shape only.
                // Flood-fill the remaining parcels again. This preserves
                // notches, holes and disjoint wings inside each small lot.
                for p in cells {
                    let interior = lots(x, w).any(|(i, n)| (i..i + n).contains(&p.0))
                        && lots(z, h).any(|(j, n)| (j..j + n).contains(&p.1));
                    if interior {
                        sites.insert(p);
                    } else {
                        ground.0.insert(p, Road);
                    }
                }
            }
        }
        if residential && plots.is_empty() {
            return Err(
                "Tidak ada tapak yang cukup luas. Sisakan ruang 2 × 2 m pada satu ketinggian.",
            );
        }
        if !ground.valid() {
            return Err("Bentuk kandang belum lengkap");
        }
        let buildings = plots
            .into_iter()
            .map(|plot| house(plot, &ground, era, culture, seed))
            .collect::<Result<Vec<_>, _>>()?;
        let mut walls = 0;
        let mut gates = 0;
        for (&p, &kind) in &self.paint {
            if current.at(p) != Some(kind) {
                walls += usize::from(kind == Wall);
                gates += usize::from(kind.gate() && !current.at(p).is_some_and(Land::gate));
            }
        }
        Ok(Proposal {
            unused,
            ground,
            buildings,
            materials: bill::enclosure(era, walls, gates),
        })
    }
}

pub struct Proposal {
    pub unused: BTreeSet<Cell>,
    pub ground: District,
    pub buildings: Vec<Blueprint>,
    pub materials: chronicles_core::harvest::load::Load,
}

/// One bit per bay in a row mask lets the same search
/// handle a flat valley, a stepped hillside and a rotated plot with each
/// bay resting on several terrain tiles. Heights are measured only once.
fn terrace(
    x: i32,
    z: i32,
    w: i32,
    h: i32,
    mut sample: impl FnMut(Cell) -> Option<(i32, i32)>,
) -> Vec<Cell> {
    const N: usize = MAX_GRID as usize;
    if w < 2 || h < 2 {
        return Vec::new();
    }
    let mut levels = [None; N * N];
    let mut bases = [0; N * N];
    let mut n = 0;
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    let mut all = [0u32; N];
    for i in 0..w {
        for j in 0..h {
            let Some((l, r)) = sample((x + i, z + j)) else {
                continue;
            };
            if r.saturating_sub(l) > MAX_RELIEF_MM {
                continue;
            }
            let k = i as usize * N + j as usize;
            all[i as usize] |= 1u32 << j;
            levels[k] = Some((l, r));
            bases[n] = l;
            n += 1;
            low = low.min(l);
            high = high.max(r);
        }
    }
    if n < 4 {
        return Vec::new();
    }
    let mut best = [0u32; N];
    let mut size = 0;
    let mut consider = |mut left: [u32; N]| {
        // A bounded queue visits each available bay once for this elevation.
        let mut q = [(0usize, 0usize); N * N];
        if left.iter().map(|r| r.count_ones() as usize).sum::<usize>() <= size {
            return;
        }
        for a in 0..N {
            while left[a] != 0 {
                let mut part = [0u32; N];
                let b = left[a].trailing_zeros() as usize;
                q[0] = (a, b);
                left[a] &= !(1 << b);
                let (mut head, mut tail) = (0, 1);
                while head < tail {
                    let (i, j) = q[head];
                    head += 1;
                    part[i] |= 1 << j;
                    for (u, v) in [
                        (i.wrapping_sub(1), j),
                        (i + 1, j),
                        (i, j.wrapping_sub(1)),
                        (i, j + 1),
                    ] {
                        if u < N && v < N && left[u] & (1 << v) != 0 {
                            q[tail] = (u, v);
                            tail += 1;
                            left[u] &= !(1 << v);
                        }
                    }
                }
                if tail > size
                    && part.windows(2).any(|r| {
                        let common = r[0] & r[1];
                        common & (common >> 1) != 0
                    })
                {
                    size = tail;
                    best = part;
                }
            }
        }
    };
    if high.saturating_sub(low) <= MAX_RELIEF_MM {
        consider(all);
    } else {
        bases[..n].sort_unstable();
        for i in 0..n {
            if i > 0 && bases[i] == bases[i - 1] {
                continue;
            }
            let base = bases[i];
            let mut left = [0u32; N];
            for (k, level) in levels.iter().enumerate() {
                if level.is_some_and(|(l, r)| l >= base && r <= base.saturating_add(MAX_RELIEF_MM))
                {
                    left[k / N] |= 1u32 << (k % N);
                }
            }
            consider(left);
        }
    }
    let mut cells = Vec::with_capacity(size);
    for (i, mut row) in best.into_iter().enumerate() {
        while row != 0 {
            let j = row.trailing_zeros();
            cells.push((x + i as i32, z + j as i32));
            row &= row - 1;
        }
    }
    cells
}

fn bounds(cells: &[Cell]) -> (i32, i32, i32, i32) {
    let (mut x, mut z) = cells[0];
    let (mut right, mut bottom) = (x, z);
    for &(i, j) in cells {
        x = x.min(i);
        z = z.min(j);
        right = right.max(i);
        bottom = bottom.max(j);
    }
    (x, z, right - x + 1, bottom - z + 1)
}

fn lots(from: i32, len: i32) -> impl Iterator<Item = (i32, i32)> {
    let max = i32::from(MAX_GRID);
    let n = (len + max + 3) / (max + 2);
    let inner = len - 2 * (n - 1);
    (0..n).map(move |i| {
        let edge = |lot: i32| (i64::from(inner) * i64::from(lot) / i64::from(n)) as i32;
        (from + 2 * i + edge(i), edge(i + 1) - edge(i))
    })
}

fn house(
    plot: Plot,
    district: &District,
    era: Era,
    culture: CultureKey,
    seed: u64,
) -> Result<Blueprint, &'static str> {
    let Plot { frame, cells, kind } = plot;
    let frontage = Frontage::fit(&cells);
    let cells = if let Some(f) = frontage {
        f.bays().collect()
    } else {
        cells
    };
    let cells = cells.as_slice();
    let (x, z, w, h) = bounds(cells);
    if w < 2 || h < 2 {
        return Err("Tapak rumah perlu bagian dalam selebar dua petak");
    }
    let (u, v) = frame.tile(0, 0);
    let mut bp = Blueprint::blank(
        frame.origin,
        era,
        culture,
        seed ^ (u as u64).rotate_left(32) ^ u64::from(v as u32),
    );
    bp.origin = frame.origin;
    bp.bearing = frame.bearing;
    let store = kind == Land::Store;
    bp.name = if store { "Gudang desa" } else { "Rumah warga" }.into();
    bp.frontage = frontage.map(Box::new);
    let at = |(i, j): Cell| {
        let p = bp.world_point(i * 10 + 5, j * 10 + 5);
        district.at((p.x.div_euclid(10), p.z.div_euclid(10)))
    };
    // Require the threshold to face open ground. Straight rays to the
    // boundary exclude enclosed courtyards and the insides of holes.
    let mut door = None;
    for &(i, j) in cells {
        let (a, b) = (i as i8, j as i8);
        for (dir, (dx, dz, edge)) in [
            (0, 1, WallEdge::south(a, b)),
            (1, 0, WallEdge::east(a, b)),
            (-1, 0, WallEdge::west(a, b)),
            (0, -1, WallEdge::north(a, b)),
        ]
        .into_iter()
        .enumerate()
        {
            let p = (i + dx, j + dz);
            if cells.contains(&p)
                || (!at(p).is_some_and(Land::street)
                    && (2..=w.max(h)).any(|t| cells.contains(&(i + dx * t, j + dz * t))))
            {
                continue;
            }
            let road = match at(p) {
                Some(land) if land.street() => 0,
                None => (2..=i32::from(MAX_GRID))
                    .find_map(|t| {
                        at((i + dx * t, j + dz * t)).map(|k| if k.street() { t } else { i32::MAX })
                    })
                    .unwrap_or(i32::MAX),
                _ => continue,
            };
            let score = (
                road,
                (2 * (i - x) + 1 - w).abs() + (2 * (j - z) + 1 - h).abs(),
                dir,
                i,
                j,
            );
            if door.is_none_or(|(best, _, _)| score < best) {
                door = Some((score, edge, (i, j)));
            }
        }
    }
    let (_, entry, front) = door.ok_or("Sisakan jalan masuk ke bangunan")?;
    bp.walls.insert(entry, WallKind::Doorway);
    rooms::furnish_plan(&mut bp, cells, front, store);
    bp.validate()
        .map_err(|_| "Periksa jalur ke semua ruangan")?;
    Ok(bp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_street_grid_is_a_local_rectangle_not_a_stepped_outline() {
        let mut sketch = Sketch::default();
        let center = (-500, 290);
        let mut size = 0;
        for i in -7..7 {
            for j in -7..7 {
                let p = (center.0 + i, center.1 + j);
                if (-6..=5).contains(&(i + j + 1)) && (-4..=4).contains(&(j - i)) {
                    sketch.zone(p, Land::House, center, 45);
                    size += 1;
                } else if (5..=6).contains(&(j - i)) {
                    sketch.put(p, Land::Road);
                }
            }
        }
        let plan = design(&sketch);
        assert_eq!(plan.buildings.len(), 1);
        let bp = &plan.buildings[0];
        assert_eq!(bp.bearing.degrees(), 45);
        let (x, z, a, b) = bp.indoor_cell_bounds().unwrap();
        assert_eq!(bp.cells.len(), (a - x + 1) as usize * (b - z + 1) as usize);
        assert!(bp.cells.len() >= 15);
        assert!(plan.unused.len() < size);
        assert!(
            bp.tiles()
                .all(|p| sketch.paint.get(&p) == Some(&Land::House))
        );
        assert!(!plan.ground.conflicts(bp));
        let entry = bp.exterior_entries()[0];
        assert_eq!(entry.outside.1, entry.inside.1 + 1);
        let mut ledger = VillageLedger {
            district: plan.ground,
            ..Default::default()
        };
        ledger.stake_block(plan.buildings).unwrap();
        assert!(ledger.valid());
        let json = serde_json::to_string(&ledger).unwrap();
        let copy: VillageLedger = serde_json::from_str(&json).unwrap();
        assert!(copy.valid());
        assert_eq!(
            copy.buildings
                .values()
                .next()
                .unwrap()
                .blueprint
                .bearing
                .degrees(),
            45
        );
    }
    fn design(sketch: &Sketch) -> Proposal {
        sketch
            .compose(
                &District::default(),
                Era::Medieval,
                CultureKey::RiverCurrent,
                41,
            )
            .unwrap()
    }
    #[test]
    fn curved_frontage_keeps_both_sides_of_the_street_buildable() {
        let mut sketch = Sketch::default();
        for x in 0..10 {
            for z in 0..10 {
                // A connected two-metre bend. The two bounding boxes overlap
                // while no actual pair of floor cells touches.
                let left = [2, 2, 3, 4, 5, 5, 5, 4, 3, 2][z as usize];
                let kind = if (left..left + 2).contains(&x) {
                    Land::Road
                } else {
                    Land::House
                };
                sketch.put((x, z), kind);
            }
        }
        let p = design(&sketch);
        assert_eq!(p.buildings.len(), 2);
        assert!(p.unused.is_empty());
        for bp in &p.buildings {
            let (i, j) = bp.exterior_entries()[0].outside;
            let out = bp.cell_center(i, j);
            assert_eq!(
                p.ground.at((out.x.div_euclid(10), out.z.div_euclid(10))),
                Some(Land::Road)
            );
        }
        let mut ledger = VillageLedger {
            district: p.ground,
            ..Default::default()
        };
        ledger.stake_block(p.buildings).unwrap();
        assert!(ledger.valid());
    }
    #[test]
    fn courtyard_wings_keep_their_rooms_and_open_sky_after_a_turn() {
        for turn in [0, 90] {
            let mut s = Sketch::default();
            for x in 0..9 {
                for z in 0..8 {
                    if !(3..6).contains(&x) || z < 3 {
                        s.zone((x, z), Land::House, (4, 4), turn);
                    }
                }
            }
            s.put((4, -1), Land::Road);
            let p = design(&s);
            let bp = &p.buildings[0];
            assert_eq!(bp.cells.len(), 57);
            assert!(bp.frontage.is_none());
            assert!(bp.tiles().all(|t| s.paint[&t] == Land::House));
            assert!(bp.validate().is_ok());
            for room in [RoomKind::Bedroom, RoomKind::Kitchen, RoomKind::Hall] {
                assert!(bp.cells.values().any(|&r| r == room));
            }
            let at = |x, z| {
                bp.cell_at(GroundPoint {
                    x: x * 10 + 5,
                    z: z * 10 + 5,
                })
            };
            let room = |x, z| {
                let (i, j) = at(x, z);
                bp.cells.get(&(i as i8, j as i8))
            };
            assert!(room(4, 6).is_none());
            let site = BuildingRecord::new(bp.clone());
            let fence = site.walk_obstacles();
            assert!(
                !fence
                    .iter()
                    .any(|r| r.contains(GroundPoint { x: 45, z: 65 }))
            );
            assert!(
                fence
                    .iter()
                    .any(|r| r.contains(GroundPoint { x: 15, z: 65 }))
            );
            assert_ne!(room(1, 7), room(7, 7));
        }
    }
    #[test]
    fn oblique_wings_follow_a_painted_notch_without_crossing_the_boundary() {
        let mut s = Sketch::default();
        let bearing = Bearing::new(30);
        let origin = GroundPoint { x: 0, z: 0 };
        for x in -6..12 {
            for z in -2..15 {
                let (u, v) = bearing.cell(
                    origin,
                    GroundPoint {
                        x: x * 10 + 5,
                        z: z * 10 + 5,
                    },
                );
                if (0..10).contains(&u) && (0..10).contains(&v) && (u < 5 || v < 5) {
                    s.zone((x, z), Land::House, (0, 0), 30);
                }
            }
        }
        let p = design(&s);
        assert_eq!(p.buildings.len(), 1);
        let bp = &p.buildings[0];
        assert_eq!(bp.bearing, bearing);
        assert!(
            bp.tiles()
                .all(|cell| s.paint.get(&cell) == Some(&Land::House))
        );
        assert!(bp.contains_point(bearing.world(origin, 25, 75)));
        assert!(bp.contains_point(bearing.world(origin, 75, 25)));
        assert!(!bp.contains_point(bearing.world(origin, 75, 75)));
    }

    #[test]
    fn taper_and_bend_keep_the_editor_and_road_aligned() {
        for shift in [[0, 1, 1, 2, 2, 3, 3, 4], [0, 1, 2, 3, 3, 2, 1, 0]] {
            for swap in [false, true] {
                let mut s = Sketch::default();
                let xy = |x, z| if swap { (z, x) } else { (x, z) };
                for (z, left) in shift.into_iter().enumerate() {
                    let z = z as i32;
                    let end = if shift[7] == 4 { 9 } else { left + 5 };
                    for x in left..end {
                        s.put(xy(x, z), Land::House);
                    }
                    s.put(xy(left - 1, z), Land::Road);
                }
                let p = design(&s);
                let mut bp = p.buildings[0].clone();
                assert!(bp.frontage.is_some());
                assert!(bp.tiles().all(|t| s.paint[&t] == Land::House));
                let (a, b) = bp.exterior_entries()[0].outside;
                let q = bp.cell_center(a, b);
                assert_eq!(
                    s.paint.get(&(q.x.div_euclid(10), q.z.div_euclid(10))),
                    Some(&Land::Road)
                );
                for turn in [0, 31, 90, 211] {
                    bp.turn_to(turn);
                    for &(x, z) in bp.cells.keys() {
                        let q = bp.cell_center(x, z);
                        assert_eq!(bp.cell_at(q), (i32::from(x), i32::from(z)));
                    }
                    assert!(bp.validate().is_ok());
                }
                let json = serde_json::to_string(&bp).unwrap();
                assert_eq!(serde_json::from_str::<Blueprint>(&json).unwrap(), bp);
            }
        }
    }
    #[test]
    fn coast_and_steep_bank_leave_the_largest_connected_foundation() {
        let mut lots = Sketch::default();
        for x in 0..9 {
            for z in 0..6 {
                lots.put((x, z), Land::Store);
            }
        }
        let p = lots
            .compose_on(
                &District::default(),
                Era::Medieval,
                CultureKey::RiverCurrent,
                4,
                |(x, z)| {
                    if x == 0 && z < 3 {
                        None
                    } else if x > 5 {
                        Some(MAX_RELIEF_MM + 1)
                    } else {
                        Some(0)
                    }
                },
            )
            .unwrap();
        assert_eq!(p.buildings.len(), 1);
        let bp = &p.buildings[0];
        assert_eq!(bp.cells.len(), 33);
        assert_eq!(p.unused.len(), 21);
        assert!(!bp.cells.contains_key(&(0, 0)));
        assert!(bp.validate().is_ok());
    }
    #[test]
    fn freeform_lot_keeps_its_notch_and_threshold_faces_the_road() {
        let mut s = Sketch::default();
        for x in -9..-2 {
            for z in 2..9 {
                if x < -6 || z >= 6 {
                    s.put((x, z), Land::House);
                }
            }
        }
        s.put((-10, 4), Land::Road);
        let p = design(&s);
        let b = &p.buildings[0];
        assert_eq!(b.cells.len(), s.paint.len() - 1);
        assert!(!b.cells.contains_key(&(6, 0)));
        assert_eq!(b.exterior_entries()[0].outside, (-1, 2));
        assert!(!b.fixtures.is_empty());
        assert_eq!(p.buildings, design(&s).buildings);
        assert!(b.validate().is_ok());
    }
    #[test]
    fn a_large_bent_block_does_not_fill_in_the_missing_corner() {
        let mut s = Sketch::default();
        for x in 0..22 {
            for z in 0..22 {
                if x < 10 || z < 10 {
                    s.put((x, z), Land::House);
                }
            }
        }
        let p = design(&s);
        assert_eq!(p.buildings.len(), 3);
        let mut covered: BTreeSet<Cell> = p.ground.cells().map(|(q, _)| q).collect();
        for b in p.buildings {
            for &(i, j) in b.cells.keys() {
                let at = b.cell_center(i, j);
                assert!(covered.insert((at.x / 10, at.z / 10)));
            }
        }
        assert_eq!(covered, s.paint.keys().copied().collect());
    }
    #[test]
    fn pens_are_one_reservation_and_gates_are_gaps_in_the_walk_obstacles() {
        let mut s = Sketch::default();
        s.pen((8, -6));
        for x in 0..5 {
            s.put((x, 0), Land::Wall);
        }
        s.put((2, 0), Land::Gate);
        let p = design(&s);
        assert!(!p.materials.is_empty());
        assert_eq!(p.ground.walls().count(), 2);
        assert!(
            !p.ground
                .walls()
                .any(|r| r.contains(GroundPoint { x: 25, z: 5 }))
        );
        assert!(p.ground.at((2, 0)).unwrap().street());
        let mut erase = Sketch::default();
        erase.put((7, -5), Land::Clear);
        let next = erase
            .compose(&p.ground, Era::Medieval, CultureKey::RiverCurrent, 41)
            .unwrap();
        assert_eq!(next.ground.cells().count(), 5);
        assert!(next.materials.is_empty());
    }
    #[test]
    fn a_thick_wall_merges_into_rectangles_without_plugging_its_gate() {
        let mut s = Sketch::default();
        for x in -20..20 {
            for z in 0..5 {
                s.put((x, z), if x == 0 { Land::Gate } else { Land::Wall });
            }
        }
        let p = design(&s);
        let walls: Vec<_> = p.ground.walls().collect();
        assert_eq!(walls.len(), 2);
        for ((x, z), kind) in p.ground.cells() {
            assert_eq!(
                walls.iter().any(|r| r.contains(GroundPoint {
                    x: x * 10 + 5,
                    z: z * 10 + 5
                })),
                kind.solid()
            );
        }
    }
    #[test]
    fn conflicting_sites_restore_the_whole_ledger_and_next_id() {
        let mut ledger = VillageLedger::default();
        let mut s = Sketch::default();
        for x in 0..5 {
            for z in 0..4 {
                s.put((x, z), Land::House);
            }
        }
        let b = design(&s).buildings.pop().unwrap();
        let old = ledger.clone();
        assert!(ledger.stake_block(vec![b.clone(), b]).is_err());
        assert_eq!(ledger, old);
        let legacy = serde_json::to_string(&old).unwrap();
        assert!(!legacy.contains("district"));
        assert_eq!(ledger, serde_json::from_str(&legacy).unwrap());
    }
    #[test]
    fn a_block_becomes_editable_sites_and_passable_alleys_without_lost_tiles() {
        let mut s = Sketch::default();
        for x in 0..23 {
            for z in 0..14 {
                s.put((x, z), Land::Store);
            }
        }
        let p = design(&s);
        let mut ledger = VillageLedger {
            district: p.ground,
            ..Default::default()
        };
        // Only the 23 m side exceeds the canvas. One 2 m alley leaves
        // two intact, full-depth storehouses.
        assert_eq!(p.buildings.len(), 2);
        assert_eq!(ledger.district.cells().count(), 2 * 14);
        assert!(p.buildings.iter().all(|bp| bp.cells.len() >= 10 * 14));
        let mut total = ledger.district.cells().count();
        for b in p.buildings {
            total += b.cells.len();
            assert!(b.cells.values().all(|k| *k == RoomKind::Storage));
            ledger.stake(b).unwrap();
        }
        assert_eq!(total, 23 * 14);
        assert!(ledger.valid());
        let text = serde_json::to_string(&ledger).unwrap();
        assert_eq!(ledger, serde_json::from_str(&text).unwrap());
    }
}
