//! What becomes of a house in a war: which of its parts still carry which,
//! what comes down when one is knocked out, and how fire eats its way
//! through them.
//!
//! A house is seen as parts of one metre by one metre and half a storey, each
//! with a weight, with something it can carry and something that burns. A
//! part stands as long as a chain of others leads from it down to the ground:
//! straight down through a wall, or a few metres sideways along beams. What
//! hangs on nothing falls, and so does what has to carry too much. Whatever
//! stands below a hole keeps standing.
//!
//! Nothing here is random but the shape of the pieces, and that follows from
//! the seed of the house.
use crate::{
    Blueprint, FoundationKind, Purpose, RoofProfile, RoomKind, WallAxis, WallEdge, WallKind, mix,
    storeys::BETWEEN, style_for,
};
use chronicles_mind::era::Era;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// What the walls are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuff {
    /// Poles and hides.
    Hide,
    /// Posts with clay or boards between them.
    Timber,
    /// Brick or rubble under plaster.
    Masonry,
    /// Dressed blocks.
    Ashlar,
}

impl Stuff {
    pub fn of(bp: &Blueprint) -> Self {
        let style = style_for(bp.era, bp.culture);
        if bp.era == Era::Paleolithic || style.resolve_roof(bp.roof) == RoofProfile::DomedYurt {
            return Self::Hide;
        }
        if matches!(
            bp.purpose,
            Purpose::Church | Purpose::Temple | Purpose::Keep
        ) {
            return Self::Ashlar;
        }
        match bp.era {
            Era::Classical | Era::Renaissance | Era::Industrial | Era::Modern => Self::Masonry,
            _ => Self::Timber,
        }
    }

    /// Kilograms in a square metre of wall.
    fn heavy(self) -> f32 {
        match self {
            Self::Hide => 25.,
            Self::Timber => 210.,
            Self::Masonry => 520.,
            Self::Ashlar => 900.,
        }
    }

    /// Joules it takes to knock a square metre out of a wall.
    fn tough(self) -> f32 {
        match self {
            Self::Hide => 1_500.,
            Self::Timber => 11_000.,
            Self::Masonry => 21_000.,
            Self::Ashlar => 42_000.,
        }
    }

    /// Kilograms of it that burn, in a square metre.
    fn burns(self) -> f32 {
        match self {
            Self::Hide => 14.,
            Self::Timber => 60.,
            Self::Masonry => 5.,
            Self::Ashlar => 2.,
        }
    }

    /// Kilograms in a cubic metre of what it breaks into.
    pub fn dense(self) -> f32 {
        match self {
            Self::Hide => 420.,
            Self::Timber => 900.,
            Self::Masonry => 1_800.,
            Self::Ashlar => 2_300.,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Wall,
    /// Floors, and what stands in the rooms.
    Room,
    Roof,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub cell: (i8, i8),
    /// Which half storey it is in, from the ground up.
    pub band: u8,
    pub sort: Sort,
    /// The point it lies round. A place of the house belongs to the part
    /// whose heart is nearest.
    pub heart: Vec3,
    pub mass: f32,
    /// 1 for sound, 0 for fallen.
    pub whole: f32,
    /// Kilograms that could burn, and that are left of them.
    pub wood: f32,
    pub left: f32,
    /// How near it is to catching fire, or how high the flames are over 1.
    pub heat: f32,
    /// What it had to bear when the house was sound.
    bore: f32,
    /// Metres it can reach sideways to what carries it.
    reach: u8,
}

impl Part {
    pub fn stands(&self) -> bool {
        self.whole > 0.
    }

    pub fn burns(&self) -> bool {
        self.stands() && self.heat >= 1. && self.left > 0.
    }

    /// How high the flames are, from 0 to 1.
    pub fn flame(&self) -> f32 {
        if self.burns() {
            let share = self.left / self.wood.max(1.);
            (self.heat - 1.).clamp(0., 1.) * (share * 5.).min(1.)
        } else {
            0.
        }
    }

    /// How black it is.
    pub fn char(&self) -> f32 {
        if self.wood <= 0. {
            return 0.;
        }
        (1. - self.left / self.wood).clamp(0., 1.)
    }
}

/// A part that has come loose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub part: usize,
    /// How many others had to go first.
    pub after: u8,
    /// How fast it is knocked away, in metres a second.
    pub push: Vec3,
}

/// How a stone went through a house.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blow {
    pub falls: Vec<Fall>,
    /// Where it hit first, and where it came to rest or left the house.
    pub at: Vec3,
    pub end: Vec3,
    /// Joules it still has.
    pub left: f32,
}

/// Each footprint cell owns a contiguous stack, including its roof. The
/// stack order is the blueprint's sorted cell order. Damage changes neither
/// that order nor the wall plan, so snapshots can share both.
#[derive(Debug, Clone, PartialEq)]
struct Stacks {
    min: (i8, i8),
    width: usize,
    first: Vec<(u32, u8)>,
    bands: u8,
}

impl Stacks {
    fn new(bp: &Blueprint, bands: u8) -> Self {
        let mut min = (0, 0);
        let mut max = (0, 0);
        if let Some((&cell, _)) = bp.cells.first_key_value() {
            min = cell;
            max = cell;
        }
        for &(x, z) in bp.projected_cells() {
            min = (min.0.min(x), min.1.min(z));
            max = (max.0.max(x), max.1.max(z));
        }
        let width = usize::from(max.0.abs_diff(min.0)) + 1;
        let height = usize::from(max.1.abs_diff(min.1)) + 1;
        // Two i8 coordinates and at most nine bands fit comfortably in u32.
        let mut first = vec![(u32::MAX, 0); width * height];
        let mut next = 0;
        for &(x, z) in bp.projected_cells() {
            let i = usize::from(x.abs_diff(min.0)) + width * usize::from(z.abs_diff(min.1));
            let top = if bp.upper.is_empty() {
                bands
            } else {
                bp.upper
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, level)| {
                        let room = level.cells.get(&(x, z))?;
                        Some((i as u8 + 1) * 2 + 2 * u8::from(room.is_indoor()))
                    })
                    .unwrap_or(2)
            };
            first[i] = (next, top);
            next += u32::from(top) + 1;
        }
        Self {
            min,
            width,
            first,
            bands,
        }
    }

    fn get(&self, (x, z, band): (i8, i8, u8)) -> Option<usize> {
        if band > self.bands || x < self.min.0 || z < self.min.1 {
            return None;
        }
        let col = usize::from(x.abs_diff(self.min.0));
        if col >= self.width {
            return None;
        }
        let row = usize::from(z.abs_diff(self.min.1));
        let &(base, top) = self.first.get(row * self.width + col)?;
        (base != u32::MAX && band <= top).then(|| base as usize + usize::from(band))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ruin {
    pub stuff: Stuff,
    pub parts: Vec<Part>,
    index: Arc<Stacks>,
    /// Damage and support chains use the editable bays. Only incoming
    /// impacts and the rendered fragments cross the curved frontage.
    pub frontage: Option<crate::Frontage>,
    walls: Arc<BTreeMap<WallEdge, WallKind>>,
    upper: Vec<Arc<crate::storeys::StoreyPlan>>,
    /// The height of the lowest floor, half a storey, and how thick walls are.
    pub floor: f32,
    pub half_rise: f32,
    pub thick: f32,
    /// How many half storeys there are under the roof.
    pub bands: u8,
    /// Goes up whenever it looks different.
    pub changed: u32,
    /// What its floors take before something falls through, in joules.
    vault: f32,
}

/// Buildings were made to carry this many times what lay on them.
const SAFETY: f32 = 2.8;
/// How far from the middle of a cell the heart of a part may be.
const LOOSE: f32 = 0.24;
/// How fast fire eats what burns: a wall of oak in under a minute. That is
/// about twenty times as fast as a real one.
const EATS: f32 = 0.11;

impl Ruin {
    pub fn new(bp: &Blueprint) -> Self {
        let style = style_for(bp.era, bp.culture);
        let stuff = Stuff::of(bp);
        let floors = bp.floors.clamp(1, 4);
        let half_rise = bp.rise() * 0.5;
        let bands = floors * 2;
        let thatch = matches!(
            style.resolve_roof(bp.roof),
            RoofProfile::SteepThatch | RoofProfile::DomedYurt
        ) || stuff == Stuff::Hide;
        let hollow = bp.purpose.sacred();
        let mut out = Self {
            stuff,
            parts: Vec::new(),
            index: Arc::new(Stacks::new(bp, bands)),
            frontage: bp.frontage.as_deref().copied(),
            walls: Arc::new(bp.walls.clone()),
            upper: bp.upper.clone(),
            floor: style.floor_height,
            half_rise,
            thick: style.wall_thickness.max(0.2),
            bands,
            changed: 0,
            vault: match stuff {
                Stuff::Hide => 500.,
                Stuff::Timber | Stuff::Masonry => 9_000.,
                Stuff::Ashlar => 26_000.,
            },
        };
        for &(x, z) in bp.projected_cells() {
            let edges = [
                WallEdge::north(x, z),
                WallEdge::south(x, z),
                WallEdge::west(x, z),
                WallEdge::east(x, z),
            ];
            // Every wall has a room on either side, or the open air, where
            // nobody else counts it.
            let weight = |level: u8| -> f32 {
                edges
                    .iter()
                    .filter_map(|e| {
                        let walls = if level == 0 {
                            &bp.walls
                        } else {
                            &bp.upper[usize::from(level - 1)].walls
                        };
                        let full = match walls.get(e)? {
                            WallKind::Solid => 1.,
                            WallKind::Window => 0.7,
                            WallKind::Doorway | WallKind::Arch => 0.45,
                        };
                        let shared = e
                            .neighbors()
                            .iter()
                            .all(|c| bp.level_cells(level).contains_key(c));
                        Some(if shared { full * 0.5 } else { full })
                    })
                    .sum()
            };
            // Stop at the local roof, including each setback. No walls,
            // rubble or fuel are created in the air above a lower wing.
            let mut wall = weight(0);
            for band in 0..=bands {
                if out.index.get((x, z, band)).is_none() {
                    break;
                }
                let kind = bp.level_cells(band / 2).get(&(x, z));
                let deck = !bp.upper.is_empty()
                    && band >= 2
                    && band < bands
                    && kind == Some(&RoomKind::Porch);
                let roof = !deck && (band == bands || out.index.get((x, z, band + 1)).is_none());
                if band > 0 && !roof && band % 2 == 0 && !bp.upper.is_empty() {
                    wall = weight(band / 2);
                }
                let porch = kind.is_none() || kind == Some(&RoomKind::Porch);
                let bears = wall > 0. || porch;
                let floor_here = kind.is_some() && band % 2 == 0 && !roof && !(hollow && band > 0);
                let sort = if roof {
                    Sort::Roof
                } else if bears {
                    Sort::Wall
                } else {
                    Sort::Room
                };
                // Storeys go up over the porch as well, but its own part is open.
                let wall = if porch && (band < 2 || !bp.upper.is_empty()) {
                    wall.max(0.25)
                } else {
                    wall
                };
                let (mass, wood) = if roof {
                    if thatch { (38., 24.) } else { (105., 30.) }
                } else {
                    let slab = if floor_here { (85., 26.) } else { (3., 1.) };
                    (
                        slab.0 + wall * half_rise * stuff.heavy(),
                        slab.1 + wall * half_rise * stuff.burns(),
                    )
                };
                let k = i64::from(band);
                let (i, j) = (i64::from(x), i64::from(z));
                let jit = |salt: u64| (mix(bp.seed, i * 31 + k, j, salt) - 0.5) * 2.;
                let y = if roof {
                    out.floor + f32::from(band) * half_rise - BETWEEN + 0.55
                } else {
                    out.floor + (f32::from(band) + 0.5) * half_rise + jit(0x43) * 0.16
                };
                debug_assert_eq!(out.index.get((x, z, band)), Some(out.parts.len()));
                out.parts.push(Part {
                    cell: (x, z),
                    band,
                    sort,
                    heart: Vec3::new(
                        f32::from(x) + 0.5 + jit(0x41) * LOOSE,
                        y,
                        f32::from(z) + 0.5 + jit(0x42) * LOOSE,
                    ),
                    mass,
                    whole: 1.,
                    wood,
                    left: wood,
                    heat: 0.,
                    bore: 0.,
                    reach: 0,
                });
            }
        }
        // What it needed to stand up in the first place it will do again.
        let far = out.chains(u8::MAX);
        let load = out.loads(&far);
        for (i, p) in out.parts.iter_mut().enumerate() {
            // Beams of a floor give a little, walls and rafters do not.
            let more = u8::from(p.sort == Sort::Room);
            p.reach = far[i].unwrap_or(u8::MAX).saturating_add(more);
            p.bore = load[i];
        }
        out
    }

    /// The height of the wall plate under the roof.
    pub fn top(&self) -> f32 {
        self.floor + f32::from(self.bands) * self.half_rise - BETWEEN
    }

    pub fn part(&self, x: i8, z: i8, band: u8) -> Option<&Part> {
        self.index.get((x, z, band)).map(|i| &self.parts[i])
    }

    /// Whether anything of it is gone, burnt or on fire.
    pub fn touched(&self) -> bool {
        self.parts
            .iter()
            .any(|p| p.whole < 1. || p.heat > 0. || p.left < p.wood)
    }

    pub fn burning(&self) -> bool {
        self.parts.iter().any(Part::burns)
    }

    /// How much of it still stands, by weight.
    pub fn share(&self) -> f32 {
        let all: f32 = self.parts.iter().map(|p| p.mass).sum();
        let up: f32 = self
            .parts
            .iter()
            .filter(|p| p.stands())
            .map(|p| p.mass)
            .sum();
        up / all.max(1.)
    }

    fn band_at(&self, y: f32) -> u8 {
        let up = ((y - self.floor) / self.half_rise).max(0.) as u8;
        if y > self.top() + 0.12 {
            self.bands
        } else {
            up.min(self.bands - 1)
        }
    }

    /// The part a place of the house belongs to.
    pub fn nearest(&self, p: Vec3) -> usize {
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        let k = i32::from(self.band_at(p.y));
        let mut best = (f32::MAX, usize::MAX);
        for (i, h) in self.around(x, z, k, 1) {
            let d = h.distance_squared(p);
            if d < best.0 {
                best = (d, i);
            }
        }
        if best.1 != usize::MAX {
            return best.1;
        }
        // Eaves and steps lie outside of every cell.
        self.parts
            .iter()
            .enumerate()
            .min_by(|a, b| {
                let far = |q: &Part| q.heart.distance_squared(p);
                far(a.1).total_cmp(&far(b.1))
            })
            .map_or(0, |b| b.0)
    }

    fn around(&self, x: i32, z: i32, k: i32, n: i32) -> impl Iterator<Item = (usize, Vec3)> + '_ {
        (-n..=n)
            .flat_map(move |dx| (-n..=n).flat_map(move |dz| (-n..=n).map(move |dk| (dx, dz, dk))))
            .filter_map(move |(dx, dz, dk)| {
                let c = (
                    i8::try_from(x + dx).ok()?,
                    i8::try_from(z + dz).ok()?,
                    u8::try_from(k + dk).ok()?,
                );
                let i = self.index.get(c)?;
                Some((i, self.parts[i].heart))
            })
    }

    /// The hearts of all parts next to one, whose borders it has.
    pub fn beside(&self, i: usize) -> Vec<usize> {
        self.neighbours(i).collect()
    }

    /// Same order as beside, without a temporary vector for every flame.
    pub fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let p = &self.parts[i];
        let (x, z) = (i32::from(p.cell.0), i32::from(p.cell.1));
        self.around(x, z, i32::from(p.band), 1)
            .map(|n| n.0)
            .filter(move |n| *n != i)
    }

    fn sides(&self, i: usize) -> impl Iterator<Item = usize> + Clone + '_ {
        let p = self.parts[i];
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter_map(move |(dx, dz)| {
                self.index
                    .get((p.cell.0.checked_add(dx)?, p.cell.1.checked_add(dz)?, p.band))
            })
    }

    fn over(&self, i: usize, by: i8) -> Option<usize> {
        let p = &self.parts[i];
        let band = p.band.checked_add_signed(by)?;
        self.index.get((p.cell.0, p.cell.1, band))
    }

    /// How many metres sideways it is from each part to one that stands on
    /// something, or nothing where that is too far.
    fn chains(&self, most: u8) -> Vec<Option<u8>> {
        let mut far: Vec<Option<u8>> = vec![None; self.parts.len()];
        let mut next = VecDeque::new();
        for band in 0..=self.bands {
            for (i, p) in self.parts.iter().enumerate() {
                if p.band != band || !p.stands() {
                    continue;
                }
                let below = self.over(i, -1).map(|b| (b, self.parts[b]));
                let carried = band == 0
                    || below.is_some_and(|(b, q)| {
                        q.sort == Sort::Wall && q.stands() && far[b].is_some()
                    });
                if carried {
                    far[i] = Some(0);
                    next.push_back(i);
                }
            }
            while let Some(i) = next.pop_front() {
                let d = far[i].unwrap_or(0) + 1;
                for j in self.sides(i) {
                    let p = &self.parts[j];
                    let reach = if most == u8::MAX { most } else { p.reach };
                    if p.stands() && far[j].is_none() && d <= reach {
                        far[j] = Some(d);
                        next.push_back(j);
                    }
                }
            }
        }
        far
    }

    /// What each part bears besides itself, in kilograms.
    fn loads(&self, far: &[Option<u8>]) -> Vec<f32> {
        let mut load = vec![0.; self.parts.len()];
        let mut order: Vec<usize> = (0..self.parts.len())
            .filter(|&i| far[i].is_some())
            .collect();
        // From the top down, and what is farthest out first.
        order.sort_by_key(|&i| {
            (
                std::cmp::Reverse(self.parts[i].band),
                std::cmp::Reverse(far[i]),
            )
        });
        for i in order {
            let all = load[i] + self.parts[i].mass;
            let d = far[i].unwrap_or(0);
            if d == 0 {
                if let Some(b) = self.over(i, -1) {
                    load[b] += all;
                }
                continue;
            }
            let on = self.sides(i).filter(|&j| far[j] == Some(d - 1));
            let count = on.clone().count();
            for j in on {
                load[j] += all / count as f32;
            }
        }
        load
    }

    /// How much a part can carry now, next to what it was built for.
    fn strength(&self, p: &Part) -> f32 {
        // Beams burn from the outside in. Stone does not mind much.
        let burnt = match (self.stuff, p.sort) {
            (Stuff::Masonry | Stuff::Ashlar, Sort::Wall) => 1. - 0.25 * p.char(),
            _ => 1. - p.char(),
        };
        p.whole * burnt
    }

    /// Everything that no longer holds comes down, one after the other.
    fn settle(&mut self, falls: &mut Vec<Fall>) {
        for wave in 1..40_u8 {
            let far = self.chains(0);
            let load = self.loads(&far);
            let lean = self.leaning(&far);
            let gone: Vec<usize> = (0..self.parts.len())
                .filter(|&i| {
                    let p = &self.parts[i];
                    let bears = load[i] > 0. && {
                        let can = SAFETY * (p.bore + p.mass) * self.strength(p);
                        load[i] + p.mass > can.max(p.mass * 0.2)
                    };
                    p.stands() && (far[i].is_none() || bears || lean.contains(&i))
                })
                .collect();
            if gone.is_empty() {
                return;
            }
            for &i in &gone {
                self.parts[i].whole = 0.;
                falls.push(Fall {
                    part: i,
                    after: wave,
                    push: Vec3::ZERO,
                });
            }
            self.crash(&gone);
        }
    }

    /// Floors that so much falls on break as well. Each takes some of the
    /// force out of it.
    fn crash(&mut self, gone: &[usize]) {
        for &i in gone {
            let p = self.parts[i];
            let mut from = p.heart.y;
            let mut force = 0.;
            for band in (0..p.band).rev() {
                let Some(b) = self.index.get((p.cell.0, p.cell.1, band)) else {
                    break;
                };
                let y = self.floor + f32::from(band) * self.half_rise;
                force += p.mass * 9.81 * (from - y).max(0.);
                from = y;
                let q = &mut self.parts[b];
                // The floor on the ground gives way to nothing.
                if band == 0 || !q.stands() || band % 2 == 1 {
                    continue;
                }
                let takes = self.vault * if q.sort == Sort::Wall { 3. } else { 1. };
                let hold = q.whole * takes;
                q.whole = (q.whole - force / takes).max(0.02);
                if q.sort == Sort::Room && force >= hold {
                    // It goes in the next wave, as something without strength.
                    q.reach = 0;
                    q.whole = 0.02;
                }
                force -= hold;
                if force <= 0. {
                    break;
                }
            }
        }
    }

    /// Whole pieces whose weight lies beside what they stand on tip over.
    fn leaning(&self, far: &[Option<u8>]) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        let mut all = Vec::new();
        let mut seen = vec![false; self.parts.len()];
        for band in 1..=self.bands {
            seen.fill(false);
            for start in 0..self.parts.len() {
                let up = |i: usize| self.parts[i].band >= band && far[i].is_some();
                if seen[start] || !up(start) {
                    continue;
                }
                seen[start] = true;
                all.clear();
                all.push(start);
                let mut k = 0;
                while k < all.len() {
                    let i = all[k];
                    k += 1;
                    let near = self.sides(i).chain(self.over(i, 1)).chain(self.over(i, -1));
                    for j in near {
                        if !up(j) || seen[j] {
                            continue;
                        }
                        seen[j] = true;
                        all.push(j);
                    }
                }
                let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                let (mut mid, mut mass) = (Vec3::ZERO, 0.);
                for &i in &all {
                    let p = &self.parts[i];
                    let c = Vec3::new(f32::from(p.cell.0) + 0.5, 0., f32::from(p.cell.1) + 0.5);
                    mid += c * p.mass;
                    mass += p.mass;
                    if p.band == band && far[i] == Some(0) {
                        low = low.min(c);
                        high = high.max(c);
                    }
                }
                mid /= mass;
                let edge = 0.62;
                if mid.x < low.x - edge
                    || mid.x > high.x + edge
                    || mid.z < low.z - edge
                    || mid.z > high.z + edge
                {
                    out.extend(all.iter().copied());
                }
            }
        }
        out
    }

    /// A stone of `mass` kilograms flies into it at `at` with `speed`, both in
    /// the space of the house. What it goes through costs it its force.
    pub fn strike(&mut self, at: Vec3, speed: Vec3, mass: f32) -> Blow {
        let mut left = 0.5 * mass * speed.length_squared();
        let way = speed.normalize_or(Vec3::NEG_Y);
        let mut out = Blow {
            at,
            end: at,
            left,
            ..Blow::default()
        };
        let mut hit = false;
        let mut p = at;
        for _ in 0..120 {
            let c = (p.x.floor() as i32, p.z.floor() as i32);
            let cell = i8::try_from(c.0).ok().zip(i8::try_from(c.1).ok());
            let part = cell
                .filter(|_| p.y > self.floor - 0.3 && p.y < self.top() + 2.2)
                .and_then(|c| self.index.get((c.0, c.1, self.band_at(p.y))));
            if let Some(i) = part.filter(|&i| self.parts[i].stands()) {
                let q = self.parts[i];
                let costs = match q.sort {
                    Sort::Wall => self.stuff.tough(),
                    Sort::Roof => 4_000.,
                    Sort::Room => 700.,
                };
                if !hit && q.sort != Sort::Room {
                    hit = true;
                    out.at = p;
                }
                let hold = costs * q.whole;
                let pace = (2. * left / mass).sqrt();
                if left >= hold {
                    // Both go on together with what push there was.
                    let push = way * (pace * mass / (mass + q.mass)).min(14.);
                    self.parts[i].whole = 0.;
                    out.falls.push(Fall {
                        part: i,
                        after: 0,
                        push,
                    });
                    left -= hold;
                    // The blow is felt round about.
                    let near = (left / 60_000.).clamp(0.15, 0.9);
                    for j in self.beside(i) {
                        let d = self.parts[j].heart.distance(p);
                        let r = &mut self.parts[j];
                        if r.stands() && d < 2.2 {
                            // It pushes on and up; what is below is held
                            // down by its own weight.
                            let holds = if r.band < q.band { 0.4 } else { 1. };
                            let felt = 3.4 * holds * near * (1. - d / 2.2);
                            r.whole -= felt * 11_000. / costs.max(4_000.);
                            if r.whole <= 0.08 {
                                r.whole = 0.;
                                let away = (r.heart - p).normalize_or(way);
                                out.falls.push(Fall {
                                    part: j,
                                    after: 0,
                                    push: (push * 0.6 + away * 2.) * (1. - d / 2.5),
                                });
                            }
                        }
                    }
                } else {
                    self.parts[i].whole -= left / costs;
                    left = 0.;
                }
            }
            out.end = p;
            if left < 400. {
                left = 0.;
                break;
            }
            p += way * 0.25;
            if p.y < self.floor - 0.4 {
                break;
            }
        }
        out.left = left;
        self.settle(&mut out.falls);
        self.changed += 1;
        out
    }

    /// Heat reaches only the foundation cells in the flow. The existing fire
    /// solver handles spread up the walls, wind, rain and loss of support.
    pub fn lava(&mut self, seconds: f32, heat: impl Fn((i8, i8)) -> f32, falls: &mut Vec<Fall>) {
        if !seconds.is_finite() || seconds <= 0. {
            return;
        }
        let before = falls.len();
        let erosion = EATS * (Stuff::Timber.tough() / self.stuff.tough()).min(1.);
        for (i, p) in self.parts.iter_mut().enumerate() {
            if p.band != 0 || !p.stands() {
                continue;
            }
            let contact = heat(p.cell);
            if !contact.is_finite() || contact <= 0. {
                continue;
            }
            let dose = seconds * contact.min(1.);
            let burning = p.burns();
            if p.left > 0. {
                p.heat = (p.heat + dose / resists(p, self.stuff)).min(2.);
            }
            let old = (p.whole * 6.) as u8;
            p.whole = (p.whole - dose * erosion).max(0.);
            if old != (p.whole * 6.) as u8 || p.burns() != burning {
                self.changed += 1;
            }
            if !p.stands() {
                falls.push(Fall {
                    part: i,
                    after: 0,
                    push: Vec3::ZERO,
                });
            }
        }
        if falls.len() > before {
            self.settle(falls);
            self.changed += 1;
        }
    }

    /// A burning stone has struck it. The hole may be wide, so the fire goes
    /// to whatever still stands nearest to it and has something to burn.
    pub fn kindle(&mut self, at: Vec3) {
        let far = |p: &Part| p.heart.distance(at);
        let near = self
            .parts
            .iter()
            .filter(|p| p.stands() && p.left > 0.)
            .map(far)
            .min_by(f32::total_cmp);
        if let Some(near) = near.filter(|d| *d < 6.) {
            for _ in 0..6 {
                if self.light(at, near + 1.4, 4.) {
                    break;
                }
            }
        }
    }

    /// Fire is held to it at `at`. Says whether something caught.
    pub fn light(&mut self, at: Vec3, far: f32, heat: f32) -> bool {
        let mut any = false;
        for p in self.parts.iter_mut().filter(|p| p.stands()) {
            let d = p.heart.distance(at);
            if d < far && p.left > 0. {
                let was = p.heat;
                p.heat += heat * (1. - d / far) / resists(p, self.stuff);
                any |= was < 1. && p.heat >= 1.;
                p.heat = p.heat.min(2.);
            }
        }
        any
    }

    /// The fire goes on by `dt` seconds: it climbs, creeps sideways, more with
    /// the `wind`, and hardly goes down. Rain, `wet` from 0 to 1, holds it back.
    pub fn burn(&mut self, dt: f32, wind: Vec3, wet: f32) -> Vec<Fall> {
        let mut falls = Vec::new();
        if !self.burning() {
            return falls;
        }
        let mut warm = vec![0.; self.parts.len()];
        for i in 0..self.parts.len() {
            let flame = self.parts[i].flame();
            if flame <= 0. {
                continue;
            }
            let from = self.parts[i].heart;
            for j in self.neighbours(i) {
                let q = &self.parts[j];
                let d = q.heart - from;
                let up = d.normalize().y;
                let blown = (d.dot(wind) * 0.05).clamp(-0.6, 1.2);
                // Hot air rises.
                let by = (0.30 + 0.75 * up.max(0.) + 0.22 * up.min(0.)) * (1. + blown);
                warm[j] += flame * by / d.length_squared().max(0.6);
            }
        }
        for (i, p) in self.parts.iter_mut().enumerate() {
            if !p.stands() || p.wood <= 0. {
                continue;
            }
            let was = (p.char() * 6.) as u32;
            let lit = p.heat >= 1.;
            if lit {
                p.left = (p.left - EATS * p.flame() * p.wood.powf(0.62) * dt).max(0.);
                p.heat = (p.heat + dt * (0.16 - 0.30 * wet)).clamp(0.5, 2.);
            } else {
                let gain = warm[i] * 0.20 / resists(p, self.stuff) * (1. - 0.8 * wet);
                p.heat = (p.heat + dt * (gain - 0.004)).max(0.);
            }
            if (p.heat >= 1.) != lit || (p.char() * 6.) as u32 != was {
                self.changed += 1;
            }
            // Nothing is left of what was only wood.
            let light = p.sort != Sort::Wall || matches!(self.stuff, Stuff::Hide | Stuff::Timber);
            if light && p.left <= p.wood * 0.06 && p.wood > 0. {
                p.whole = 0.;
                falls.push(Fall {
                    part: i,
                    after: 0,
                    push: Vec3::ZERO,
                });
            }
        }
        if self.changed % 2 == 0 || !falls.is_empty() {
            self.settle(&mut falls);
        }
        if !falls.is_empty() {
            self.changed += 1;
        }
        falls
    }

    /// What the fire gives off, and from where.
    pub fn glow(&self) -> Option<(Vec3, f32)> {
        let (mut at, mut all) = (Vec3::ZERO, 0.);
        for p in &self.parts {
            let f = p.flame();
            at += p.heart * f;
            all += f;
        }
        (all > 0.).then(|| (at / all, all))
    }

    /// The highest floor under a place that something would land on, if the
    /// ground is not nearer.
    pub fn floor_under(&self, p: Vec3) -> Option<f32> {
        let cell = (
            i8::try_from(p.x.floor() as i32).ok()?,
            i8::try_from(p.z.floor() as i32).ok()?,
        );
        let top = self.band_at(p.y);
        (0..=top.min(self.bands - 1)).rev().find_map(|band| {
            let q = &self.parts[self.index.get((cell.0, cell.1, band))?];
            let y = self.floor + f32::from(band) * self.half_rise;
            (band % 2 == 0 && q.stands() && y <= p.y + 0.05).then_some(y)
        })
    }

    /// Whether a standing wall is between two neighbouring places.
    pub fn wall_between(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        let cell = |p: Vec3| (p.x.floor() as i32, p.z.floor() as i32);
        let (c, d) = (cell(a), cell(b));
        if c == d || b.y > self.top() + 0.1 || b.y < self.floor - 0.4 {
            return None;
        }
        let (edge, out) = if c.0 != d.0 {
            (
                WallEdge {
                    axis: WallAxis::Vertical,
                    x: i8::try_from(c.0.max(d.0)).ok()?,
                    z: i8::try_from(c.1).ok()?,
                },
                Vec3::X * (c.0 - d.0).signum() as f32,
            )
        } else {
            (
                WallEdge {
                    axis: WallAxis::Horizontal,
                    x: i8::try_from(c.0).ok()?,
                    z: i8::try_from(c.1.max(d.1)).ok()?,
                },
                Vec3::Z * (c.1 - d.1).signum() as f32,
            )
        };
        self.stands_at(edge, self.band_at(b.y)).then_some(out)
    }

    /// Whether a piece of wall is still up at the height of a band.
    pub fn stands_at(&self, edge: WallEdge, band: u8) -> bool {
        self.walls_at(band / 2).contains_key(&edge)
            && edge.neighbors().iter().any(|c| {
                self.part(c.0, c.1, band)
                    .is_some_and(|p| p.stands() && p.sort == Sort::Wall)
            })
    }

    fn walls_at(&self, k: u8) -> &BTreeMap<WallEdge, WallKind> {
        if k > 0
            && let Some(up) = self.upper.get(usize::from(k - 1))
        {
            return &up.walls;
        }
        &self.walls
    }

    /// Blocks of wall as they stood: the middle, half of each side, and
    /// whether it runs along x.
    pub fn blocks(&self) -> Vec<(Vec3, Vec3)> {
        let mut out = Vec::new();
        let t = self.thick * 0.5 - 0.035;
        for level in 0..=self.upper.len() as u8 {
            let bands = if self.upper.is_empty() {
                0..self.bands
            } else {
                level * 2..level * 2 + 2
            };
            for (e, kind) in self.walls_at(level) {
                for band in bands.clone() {
                    let y0 = self.floor + f32::from(band) * self.half_rise;
                    let y1 = (y0 + self.half_rise).min(self.top());
                    let low = band % 2 == 0;
                    // Beside doors and windows, under sills and over lintels.
                    let spans: &[(f32, f32)] = match (kind, low) {
                        (WallKind::Solid, _) => &[(0., 1.)],
                        (WallKind::Window, true) => &[(0., 1.)],
                        _ => &[(0., 0.12), (0.88, 1.)],
                    };
                    let y1 = if *kind == WallKind::Window && low {
                        y0 + 0.75
                    } else {
                        y1
                    };
                    for &(a, b) in spans {
                        let (m, h) = ((a + b) * 0.5, (b - a) * 0.5);
                        let (x, z) = (f32::from(e.x), f32::from(e.z));
                        let y = (y0 + y1) * 0.5;
                        let hy = (y1 - y0) * 0.5;
                        out.push(match e.axis {
                            WallAxis::Horizontal => (Vec3::new(x + m, y, z), Vec3::new(h, hy, t)),
                            WallAxis::Vertical => (Vec3::new(x, y, z + m), Vec3::new(t, hy, h)),
                        });
                    }
                }
            }
        }
        out
    }
}

/// How hard it is to set on fire.
fn resists(p: &Part, stuff: Stuff) -> f32 {
    match (p.sort, stuff) {
        (Sort::Roof, _) if p.mass < 60. => 0.40,
        (_, Stuff::Hide) => 0.45,
        (Sort::Roof, _) => 1.1,
        (Sort::Wall, Stuff::Masonry | Stuff::Ashlar) => 1.7,
        _ => 1.,
    }
}

/// Whether piles would burn under it.
pub fn on_piles(bp: &Blueprint) -> bool {
    style_for(bp.era, bp.culture).foundation == FoundationKind::Stilts
}

#[cfg(test)]
mod tests;
