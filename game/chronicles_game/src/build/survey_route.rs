//! Contour routing. Integer A* in a bounded patch of the world grid.
//! Search from the same end regardless of drag direction. A site is tested
//! for water, occupancy and grade at most once per version of the drawing.
use super::grid::{PAD, WIDTH};
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

const N: usize = (WIDTH * WIDTH) as usize;
const UNKNOWN: i32 = i32::MIN;
const BLOCKED: i32 = i32::MAX;
const METRE: i32 = 1000;
const MAX_GRADE: i32 = (terrain::WALK_RISE * METRE as f32) as i32;
type Open = Reverse<(i32, i32, i32, Cell)>;
type Ends = (Cell, Option<Cell>, Cell);

#[derive(Default)]
pub(super) struct Router {
    version: Option<(u64, Cell)>,
    last: Option<Ends>,
    surface: Vec<i32>,
    centres: Vec<i32>,
    costs: Vec<i32>,
    back: Vec<Cell>,
    open: BinaryHeap<Open>,
    line: Vec<Cell>,
}

fn index((a, b): Cell, (x, z): Cell) -> Option<usize> {
    let (i, j) = (x - a + PAD, z - b + PAD);
    ((0..WIDTH).contains(&i) && (0..WIDTH).contains(&j)).then_some((i * WIDTH + j) as usize)
}

impl Router {
    pub(super) fn reset(&mut self) {
        self.last = None;
        self.line.clear();
    }
    pub(super) fn failed(&self) -> bool {
        self.last.is_some() && self.line.is_empty()
    }
    pub(super) fn tiles(&self, n: i32, emit: &mut impl FnMut(Cell)) {
        let Some((_, anchor)) = self.version else {
            return;
        };
        // Overlapping width stamps should contribute one quad per metre,
        // including on the inside of a bend and at the steering point.
        let mut seen = [false; N];
        for &(x, z) in &self.line {
            for i in x..x + n {
                for j in z..z + n {
                    let idx = index(anchor, (i, j)).unwrap();
                    if !seen[idx] {
                        seen[idx] = true;
                        emit((i, j));
                    }
                }
            }
        }
    }
    fn grade(
        &mut self,
        anchor: Cell,
        p: Cell,
        n: i32,
        get: &mut impl FnMut(Cell) -> Option<i32>,
    ) -> Option<i32> {
        let k = index(anchor, p)?;
        if self.centres[k] == UNKNOWN {
            self.centres[k] = BLOCKED;
            let mut total = 0i64;
            for i in p.0..p.0 + n {
                for j in p.1..p.1 + n {
                    let a = index(anchor, (i, j))?;
                    if self.surface[a] == UNKNOWN {
                        self.surface[a] = get((i, j)).unwrap_or(BLOCKED);
                    }
                    if self.surface[a] == BLOCKED {
                        return None;
                    }
                    total += i64::from(self.surface[a]);
                }
            }
            self.centres[k] = (total / i64::from(n * n)) as i32;
        }
        (self.centres[k] != BLOCKED).then_some(self.centres[k])
    }
    fn segment(
        &mut self,
        anchor: Cell,
        n: i32,
        from: Cell,
        to: Cell,
        beyond: Option<Cell>,
        get: &mut impl FnMut(Cell) -> Option<i32>,
    ) -> bool {
        let (from, to) = if beyond.is_some() || from < to {
            (from, to)
        } else {
            (to, from)
        };
        if self.grade(anchor, from, n, get).is_none() || self.grade(anchor, to, n, get).is_none() {
            return false;
        }
        self.costs.fill(i32::MAX);
        self.open.clear();
        let (dx, dz) = (to.0 - from.0, to.1 - from.1);
        // Each half of the quadratic ends at the steering point. Its
        // endpoint tangent is parallel to the chord across the entire
        // bend. Integer cross products keep equal-cost choices repeatable.
        let cross = |(x, z): Cell| (x - from.0) * dz - (z - from.1) * dx;
        let bow = beyond.map_or(0, cross);
        let span = dx.abs() + dz.abs();
        let deviation = |q: Cell| {
            if bow == 0 {
                return cross(q).abs();
            }
            let t = ((q.0 - from.0).abs() + (q.1 - from.1).abs()).min(span);
            (2 * span * span * cross(q) + bow * t * (span - t)).abs()
        };
        let estimate = |(x, z): Cell| ((x - to.0).abs() + (z - to.1).abs()) * METRE;
        self.open.push(Reverse((estimate(from), 0, 0, from)));
        self.costs[index(anchor, from).unwrap()] = 0;
        while let Some(Reverse((_, _, cost, p))) = self.open.pop() {
            let id = index(anchor, p).unwrap();
            if self.costs[id] != cost {
                continue;
            }
            if p == to {
                let mut cell = p;
                self.line.push(cell);
                while cell != from {
                    cell = self.back[index(anchor, cell).unwrap()];
                    self.line.push(cell);
                }
                return true;
            }
            let (x, z) = p;
            let y = self.centres[id];
            for q in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                let Some(h) = self.grade(anchor, q, n, get) else {
                    continue;
                };
                let rise = (h - y).abs();
                if rise > MAX_GRADE {
                    continue;
                }
                // Distance plus vertical travel. Break equal-cost ties by
                // distance to the chord, avoiding arbitrary right angles.
                let next = cost + METRE + rise;
                let ix = index(anchor, q).unwrap();
                if next >= self.costs[ix] {
                    continue;
                }
                self.costs[ix] = next;
                self.back[ix] = p;
                let drift = deviation(q);
                self.open
                    .push(Reverse((next + estimate(q), drift, next, q)));
            }
        }
        false
    }
    fn trace(
        &mut self,
        version: (u64, Cell),
        n: i32,
        ends: Ends,
        mut sample: impl FnMut(Cell) -> Option<i32>,
    ) {
        if self.version != Some(version) {
            self.version = Some(version);
            self.reset();
            self.surface.resize(N, UNKNOWN);
            self.surface.fill(UNKNOWN);
            self.centres.resize(N, UNKNOWN);
            self.centres.fill(UNKNOWN);
            self.costs.resize(N, i32::MAX);
            self.back.resize(N, (0, 0));
        }
        if self.last == Some(ends) {
            return;
        }
        self.last = Some(ends);
        self.line.clear();
        let (from, via, to) = ends;
        let ok = if let Some(mid) = via {
            self.segment(version.1, n, from, mid, Some(to), &mut sample)
                && self.segment(version.1, n, to, mid, Some(from), &mut sample)
        } else {
            self.segment(version.1, n, from, to, None, &mut sample)
        };
        if !ok {
            self.line.clear();
        }
    }
}

impl Board {
    pub(super) fn follow(&mut self, v: &Village, c: &direct::Control, sim: &SimulationEngine) {
        let Some(to) = self.hover else {
            return;
        };
        let start = self.road_origin(self.from.unwrap_or(to));
        let end = self.road_origin(to);
        let via = self
            .via
            .filter(|_| self.from.is_some())
            .map(|p| self.road_origin(p));
        if self.route.version == Some((self.revision, self.anchor))
            && self.route.last == Some((start, via, end))
        {
            return;
        }
        let mut route = std::mem::take(&mut self.route);
        route.trace(
            (self.revision, self.anchor),
            self.snap(),
            (start, via, end),
            |p| {
                if !self.inside(p) {
                    return None;
                }
                let old = v.ledger.district.at(p);
                let new = self.sketch.paint.get(&p).copied().or(old);
                if matches!(
                    new,
                    Some(Land::Field | Land::Pen(_) | Land::ClosedGate | Land::Wall)
                ) {
                    return None;
                }
                if !new.is_some_and(Land::gate) && ground_ok(c, v, sim, p, Land::Road, old).is_err()
                {
                    return None;
                }
                let (x, z) = p;
                let mut lo = i32::MAX;
                let mut hi = i32::MIN;
                let mut sum = 0i64;
                for q in [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)] {
                    let h = c.vertex(q.0 - c.origin.x, q.1 - c.origin.y);
                    if !h.is_finite() {
                        return None;
                    }
                    let delta = self.sketch.elevation.get(&q).copied().unwrap_or(0);
                    let mm = (h * METRE as f32).round() as i32 + 250 * i32::from(delta);
                    lo = lo.min(mm);
                    hi = hi.max(mm);
                    sum += i64::from(mm);
                }
                (hi - lo <= MAX_GRADE).then_some((sum / 4) as i32)
            },
        );
        self.route = route;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skirts_a_walkable_ridge_and_reuses_samples_during_drag() {
        let mut path = Router::default();
        let mut calls = 0;
        let a = (0, 10);
        let b = (20, 10);
        let height = |(x, z): Cell| Some((5 - (x - 10).abs()).max(0) * 600 * i32::from(z == 10));
        path.trace((0, (0, 0)), 1, (a, None, b), |q| {
            calls += 1;
            height(q)
        });
        assert!(!path.failed());
        assert!(path.line.contains(&a) && path.line.contains(&b));
        assert!(path.line.iter().all(|p| height(*p) == Some(0)));
        let original = path.line.clone();
        assert!(calls <= N);
        path.trace((0, (0, 0)), 1, (a, None, b), |_| {
            panic!("resampled unchanged cursor")
        });
        path.trace((0, (0, 0)), 1, (b, None, a), height);
        assert_eq!(path.line, original);
    }
    #[test]
    fn steering_rounds_the_approach_and_only_emits_each_road_tile_once() {
        let mut path = Router::default();
        let ends = ((0, 0), Some((12, 6)), (24, 0));
        path.trace((0, (0, 0)), 5, ends, |_| Some(0));
        // Straight segments would approach the control at a sharp V.
        assert!(
            path.line.contains(&(6, 5)) || path.line.contains(&(6, 4)),
            "{:?}",
            path.line
        );
        let mut seen = std::collections::BTreeSet::new();
        path.tiles(5, &mut |p| assert!(seen.insert(p)));
        path.trace((0, (0, 0)), 5, (ends.2, ends.1, ends.0), |_| Some(0));
        path.tiles(5, &mut |p| assert!(seen.remove(&p)));
        assert!(seen.is_empty());
    }
    #[test]
    fn a_bend_is_honoured_and_a_narrow_pass_refuses_a_wide_road() {
        let mut path = Router::default();
        let ends = ((3, 6), Some((12, 16)), (23, 7));
        let passage = |(x, z): Cell| (x != 10 || z == 12).then_some(0);
        path.trace((0, (0, 0)), 1, ends, passage);
        assert!(path.line.contains(&(12, 16)) && path.line.contains(&(10, 12)));
        path.trace((1, (0, 0)), 2, ends, passage);
        assert!(path.failed());
        let mut count = 0;
        path.tiles(2, &mut |_| count += 1);
        assert_eq!(count, 0);
    }
}
