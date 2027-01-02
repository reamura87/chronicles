//! Ground that people laid to walk on. Whoever goes somewhere takes the
//! street and leaves it only for the last steps to a door or a tree.
use super::{GroundPoint as Point, WalkArea};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// What a metre costs on laid ground, on trodden ground and in the grass,
/// and what a turn costs.
const LAID: u32 = 10;
const TRODDEN: u32 = 13;
const GRASS: u32 = 34;
const TURN: u32 = 14;
/// How far from where they stand a street is looked for, in metres.
const NEAR: i32 = 12;
/// How far beyond the two ends a way may lead, in metres.
const ROUND: i32 = 34;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tread {
    Grass,
    Trodden,
    Laid,
}

/// By the metre, `reach` metres from the middle to each side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lanes {
    reach: i32,
    cells: Vec<u8>,
    /// Player streets can be well outside the compact town raster.
    streets: std::collections::BTreeSet<(i32, i32)>,
}

fn middle((x, z): (i32, i32)) -> Point {
    Point {
        x: x * 10 + 5,
        z: z * 10 + 5,
    }
}

fn metre(p: Point) -> (i32, i32) {
    (p.x.div_euclid(10), p.z.div_euclid(10))
}

/// The same way without needless points on it.
fn tidy(start: Point, way: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(way.len());
    for p in way {
        let last = out.last().copied().unwrap_or(start);
        if p == last {
            continue;
        }
        if out.last().is_some() {
            let before = out.len().checked_sub(2).map_or(start, |k| out[k]);
            let along = |a: i32, b: i32, c: i32| (b - a).signum() == (c - b).signum();
            let x = before.z == last.z && last.z == p.z && along(before.x, last.x, p.x);
            let z = before.x == last.x && last.x == p.x && along(before.z, last.z, p.z);
            if x || z {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

impl Lanes {
    pub fn new(reach: i32, at: impl Fn(i32, i32) -> Tread) -> Self {
        let mut cells = Vec::with_capacity((4 * reach * reach) as usize);
        for z in -reach..reach {
            for x in -reach..reach {
                cells.push(at(x, z) as u8);
            }
        }
        Self {
            reach,
            cells,
            streets: Default::default(),
        }
    }

    pub fn with_streets(&self, laid: impl Iterator<Item = (i32, i32)>) -> Self {
        Self {
            reach: self.reach,
            cells: self.cells.clone(),
            streets: laid.collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.streets.is_empty() && self.cells.iter().all(|c| *c == Tread::Grass as u8)
    }

    pub fn at(&self, p: Point) -> Tread {
        self.cell(metre(p))
    }

    fn cell(&self, (x, z): (i32, i32)) -> Tread {
        if !self.streets.is_empty() && self.streets.contains(&(x, z)) {
            return Tread::Laid;
        }
        let r = self.reach;
        if x < -r || z < -r || x >= r || z >= r {
            return Tread::Grass;
        }
        match self.cells[((z + r) * 2 * r + x + r) as usize] {
            0 => Tread::Grass,
            1 => Tread::Trodden,
            _ => Tread::Laid,
        }
    }

    /// The way from `start` to `end` by the streets, or nothing where they
    /// are of no use: then [`WalkArea::route`] is asked. No two people take
    /// quite the same line, by `who`.
    pub fn route(
        &self,
        area: &WalkArea,
        start: Point,
        end: Point,
        who: u64,
    ) -> Option<Vec<Point>> {
        let direct = |a: Point, b: Point| (a.x.abs_diff(b.x) + a.z.abs_diff(b.z)) as i32;
        if (self.cells.is_empty() && self.streets.is_empty())
            || direct(start, end) < 80
            || !area.open(end)
        {
            return None;
        }
        let (out, a) = self.onto(area, start)?;
        let (into, b) = self.onto(area, end)?;
        let mut way = out;
        way.extend(self.along(area, a, b, who)?);
        // From the door to the street, walked the other way.
        way.extend(into.iter().rev().skip(1));
        way.push(end);
        let way = tidy(start, way);
        let mut long = 0;
        let mut at = start;
        for p in &way {
            long += direct(at, *p);
            at = *p;
        }
        (long <= 3 * direct(start, end) + 200).then_some(way)
    }

    /// From `p` to the nearest street there is a way to, or else into the
    /// open beside it.
    fn onto(&self, area: &WalkArea, p: Point) -> Option<(Vec<Point>, (i32, i32))> {
        let here = metre(p);
        let mut near: Vec<_> = (-NEAR..=NEAR)
            .flat_map(|x| (-NEAR..=NEAR).map(move |z| (here.0 + x, here.1 + z)))
            .filter(|c| self.cell(*c) == Tread::Laid && area.open(middle(*c)))
            .map(|c| {
                let m = middle(c);
                (m.x.abs_diff(p.x) + m.z.abs_diff(p.z), c)
            })
            .collect();
        near.sort_unstable();
        // Only a few, and none right beside another.
        let mut tried: Vec<(i32, i32)> = Vec::new();
        for (_, c) in near {
            let apart = |t: &(i32, i32)| (t.0 - c.0).abs().max((t.1 - c.1).abs()) >= 3;
            if !tried.iter().all(apart) {
                continue;
            }
            if let Some(way) = area.route(p, middle(c), 24) {
                return Some((way, c));
            }
            tried.push(c);
            if tried.len() == 3 {
                break;
            }
        }
        let beside = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (here.0 + x, here.1 + z)));
        beside
            .filter(|c| area.open(middle(*c)))
            .find_map(|c| Some((area.route(p, middle(c), 8)?, c)))
    }

    fn along(
        &self,
        area: &WalkArea,
        from: (i32, i32),
        to: (i32, i32),
        who: u64,
    ) -> Option<Vec<Point>> {
        let low = |a: i32, b: i32, edge: i32| (a.min(b) - ROUND).max(edge.div_euclid(10) + 1);
        let high = |a: i32, b: i32, edge: i32| (a.max(b) + ROUND).min(edge.div_euclid(10) - 1);
        let (x0, z0) = (
            low(from.0, to.0, area.bounds.min.x),
            low(from.1, to.1, area.bounds.min.z),
        );
        let (x1, z1) = (
            high(from.0, to.0, area.bounds.max.x),
            high(from.1, to.1, area.bounds.max.z),
        );
        let inside = |(x, z): (i32, i32)| x >= x0 && x <= x1 && z >= z0 && z <= z1;
        if !inside(from) || !inside(to) {
            return None;
        }
        let wide = (x1 - x0 + 1) as usize;
        let size = wide * (z1 - z0 + 1) as usize;
        let index = |(x, z): (i32, i32)| (z - z0) as usize * wide + (x - x0) as usize;
        // Whether the metre to the east (1) or to the south (2) is barred.
        let mut bars = vec![0_u8; size];
        let up = |v: i32| (v + 9).div_euclid(10);
        for r in &area.obstacles {
            let mut bar = |x: (i32, i32), z: (i32, i32), bit: u8| {
                for z in z.0.max(z0)..=z.1.min(z1) {
                    for x in x.0.max(x0)..=x.1.min(x1) {
                        bars[index((x, z))] |= bit;
                    }
                }
            };
            let (left, right) = (up(r.min.x - 5), (r.max.x - 5).div_euclid(10));
            let (top, foot) = (up(r.min.z - 5), (r.max.z - 5).div_euclid(10));
            bar((up(r.min.x - 15), right), (top, foot), 1);
            bar((left, right), (up(r.min.z - 15), foot), 2);
        }
        const STEPS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let ahead = |(x, z): (i32, i32)| LAID * (x.abs_diff(to.0) + z.abs_diff(to.1));
        let mut best = vec![u32::MAX; size * 4];
        let mut came = vec![4_u8; size * 4];
        let mut open = BinaryHeap::new();
        for d in 0..4 {
            best[index(from) * 4 + d] = 0;
            open.push(Reverse((ahead(from), 0, from, d)));
        }
        let mut last = None;
        while let Some(Reverse((_, spent, at, d))) = open.pop() {
            if spent > best[index(at) * 4 + d] {
                continue;
            }
            if at == to {
                last = Some(d);
                break;
            }
            for (e, (dx, dz)) in STEPS.into_iter().enumerate() {
                let next = (at.0 + dx, at.1 + dz);
                if (d + 2) % 4 == e || !inside(next) {
                    continue;
                }
                let edge = if e < 2 { at } else { next };
                if bars[index(edge)] & (1 << (e % 2)) != 0 {
                    continue;
                }
                let ground = match self.cell(next) {
                    Tread::Laid => LAID,
                    Tread::Trodden => TRODDEN,
                    Tread::Grass => GRASS,
                };
                let own = who ^ ((next.0 as u64) << 32) ^ u64::from(next.1 as u32);
                let whim = (own.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 61) as u32;
                let turn = if d == e { 0 } else { TURN };
                let cost = spent + ground + whim + turn;
                let k = index(next) * 4 + e;
                if cost < best[k] {
                    best[k] = cost;
                    came[k] = d as u8;
                    open.push(Reverse((cost + ahead(next), cost, next, e)));
                }
            }
        }
        let (mut at, mut d) = (to, last?);
        let mut way = vec![middle(to)];
        while at != from {
            let before = usize::from(came[index(at) * 4 + d]);
            at = (at.0 - STEPS[d].0, at.1 - STEPS[d].1);
            if before != d || at == from {
                way.push(middle(at));
            }
            d = before;
        }
        way.reverse();
        Some(way)
    }
}

#[cfg(test)]
mod tests {
    use super::super::WalkRect;
    use super::*;

    fn point(x: i32, z: i32) -> Point {
        Point { x, z }
    }

    /// A street that bends round a house with a yard full of grass.
    fn place() -> (Lanes, WalkArea) {
        let lanes = Lanes::new(40, |x, z| {
            let along = (0..4).contains(&z) && (-30..30).contains(&x);
            let down = (20..24).contains(&x) && (0..30).contains(&z);
            if along || down { Tread::Laid } else { Tread::Grass }
        });
        let area = WalkArea {
            bounds: WalkRect {
                min: point(-400, -400),
                max: point(400, 400),
            },
            obstacles: vec![WalkRect {
                min: point(-40, 60),
                max: point(90, 140),
            }],
        };
        (lanes, area)
    }

    #[test]
    fn people_keep_to_the_street_and_leave_it_at_the_end() {
        let (lanes, area) = place();
        let (from, to) = (point(-250, 63), point(183, 281));
        for who in 0..20 {
            let way = lanes.route(&area, from, to, who).unwrap();
            assert_eq!(way.last(), Some(&to));
            let (mut at, mut on, mut all) = (from, 0, 0);
            for p in way {
                assert!((at.x == p.x) != (at.z == p.z), "{at:?} {p:?}");
                assert!(area.clear_segment(at, p));
                while at != p {
                    at.x += (p.x - at.x).signum();
                    at.z += (p.z - at.z).signum();
                    all += 1;
                    on += usize::from(lanes.at(at) == Tread::Laid);
                }
            }
            assert!(on * 10 > all * 8, "{on} of {all} on the street");
        }
    }

    #[test]
    fn near_by_or_without_streets_they_go_straight() {
        let (lanes, area) = place();
        assert_eq!(lanes.route(&area, point(0, 0), point(30, 20), 1), None);
        let none = Lanes::default();
        assert_eq!(none.route(&area, point(0, 0), point(300, 20), 1), None);
        assert!(none.is_empty() && !lanes.is_empty());
    }
}
